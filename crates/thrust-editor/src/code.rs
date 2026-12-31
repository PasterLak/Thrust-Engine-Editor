mod agent;
mod programs;

use crate::builder::{Brake, Problem, compile, quiet};
use crate::desk::Desk;
use crate::journal::{Draft, Journal};
use crate::launch;
use crate::question::{Answer, Question};
use crate::watch::watch_code;
use crate::words::{Language, find};
use crate::work::Act;
pub use agent::Agent;
use programs::*;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};
use thrust_agent::Client;
use thrust_core::{Error, Result};
use thrust_wire::text;

const MOST_LINES: usize = 2000;
const LONGEST_LINE: usize = 400;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Program {
    pub package: String,
    pub name: String,
    pub example: bool,
    pub features: Vec<String>,
    pub source: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    Check,
    Build,
    Run,
    Test,
}

struct Order {
    task: Task,
    program: Program,
    release: bool,
}

enum News {
    Programs(Result<Vec<Program>>),
    Began(Task),
    Compiled(String),
    Ended(Task, bool, Vec<Problem>, Option<PathBuf>),
    Line(String),
}

pub struct Settings {
    pub program: usize,
    pub arguments: String,
    pub release: bool,
    pub follow: bool,
}

pub struct Code {
    pub root: PathBuf,
    pub name: String,
    pub editor: String,
    pub language: Language,
    pub programs: Vec<Program>,
    pub settings: Settings,
    pub problems: Vec<Problem>,
    pub lines: VecDeque<String>,
    pub task: Option<Task>,
    pub compiling: String,
    pub since: f64,
    pub failed: bool,
    pub tests: Option<(u32, u32)>,
    pub closing: bool,
    pub desk: Desk,
    pub question: Option<Question>,
    abandoned: bool,
    journal: Journal,
    pub agent: Option<Agent>,
    pub looking: bool,
    game: Option<Child>,
    endpoint: Option<PathBuf>,
    looked: Instant,
    orders: Sender<Order>,
    news: Receiver<News>,
    speaker: Sender<News>,
    changes: Receiver<()>,
    wanted: String,
    now: f64,
}

pub fn is_code(root: &Path) -> bool {
    root.join("Cargo.toml").is_file()
}

pub fn words(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quoted, mut some) = (Vec::new(), String::new(), false, false);
    for letter in line.chars() {
        match letter {
            '"' => {
                quoted = !quoted;
                some = true;
            }
            ' ' if !quoted => {
                if some {
                    words.push(std::mem::take(&mut word));
                }
                some = false;
            }
            _ => {
                word.push(letter);
                some = true;
            }
        }
    }
    if some {
        words.push(word);
    }
    words
}

fn speak(pipe: impl Read + Send + 'static, news: Sender<News>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(pipe);
        let mut bytes = Vec::new();
        while reader.read_until(b'\n', &mut bytes).is_ok_and(|read| read > 0) {
            let line: String = String::from_utf8_lossy(&bytes)
                .trim_end()
                .chars()
                .take(LONGEST_LINE)
                .collect();
            bytes.clear();
            if news.send(News::Line(line)).is_err() {
                break;
            }
        }
    });
}

fn cargo(root: &Path, order: &Order) -> Command {
    let mut command = Command::new("cargo");
    let word = match order.task {
        Task::Check => "check",
        Task::Test => "test",
        Task::Build | Task::Run => "build",
    };
    command.current_dir(root).arg(word).arg("--color=never");
    if order.release {
        command.arg("--release");
    }
    if order.task == Task::Test {
        command.arg("--workspace");
    } else {
        let kind = if order.program.example {
            "--example"
        } else {
            "--bin"
        };
        command.args([
            "--message-format=json",
            "-p",
            &order.program.package,
            kind,
            &order.program.name,
        ]);
        if !order.program.features.is_empty() {
            command.args(["--features", &order.program.features.join(",")]);
        }
    }
    command
}

fn test(mut command: Command, news: &Sender<News>) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match quiet(&mut command).spawn() {
        Ok(child) => child,
        Err(error) => {
            let _ = news.send(News::Line(error.to_string()));
            return false;
        }
    };
    if let Some(pipe) = child.stderr.take() {
        speak(pipe, news.clone());
    }
    if let Some(pipe) = child.stdout.take() {
        speak(pipe, news.clone());
    }
    child.wait().is_ok_and(|status| status.success())
}

fn work(root: &Path, orders: &Receiver<Order>, news: &Sender<News>) {
    let _ = news.send(News::Programs(programs(root)));
    while let Ok(order) = orders.recv() {
        let _ = news.send(News::Began(order.task));
        let mut command = cargo(root, &order);
        let ended = if order.task == Task::Test {
            News::Ended(Task::Test, test(command, news), Vec::new(), None)
        } else {
            let (good, problems, built) = compile(&mut command, root, &Brake::default(), None, |name| {
                let _ = news.send(News::Compiled(name));
            });
            News::Ended(order.task, good, problems, built.into_iter().next_back())
        };
        if news.send(ended).is_err() {
            break;
        }
    }
}

impl Code {
    pub fn open(root: &Path, language: Language, saved: Option<&Value>, now: f64) -> Result<Self> {
        let (orders, waiting) = channel();
        let (speaker, news) = channel();
        let (place, tell) = (root.to_owned(), speaker.clone());
        thread::Builder::new()
            .name("cargo".into())
            .spawn(move || work(&place, &waiting, &tell))
            .map_err(Error::wrap("editor.thread", "cargo"))?;
        let flag = |name: &str| saved.and_then(|saved| saved.get(name)?.as_bool());
        let word = |name: &str| {
            saved
                .map(|saved| text(saved, name).to_owned())
                .unwrap_or_default()
        };
        let name = root.file_name().map(|name| name.to_string_lossy().into_owned());
        Ok(Self {
            changes: watch_code(root)?,
            root: root.to_owned(),
            name: name.unwrap_or_default(),
            editor: String::new(),
            language,
            programs: Vec::new(),
            settings: Settings {
                program: 0,
                arguments: word("arguments"),
                release: flag("release").unwrap_or(true),
                follow: flag("follow").unwrap_or(false),
            },
            problems: Vec::new(),
            lines: VecDeque::new(),
            task: None,
            compiling: String::new(),
            since: now,
            failed: false,
            tests: None,
            closing: false,
            desk: Desk::new(root, false, 13.0),
            question: None,
            abandoned: false,
            journal: Journal::new(root),
            agent: None,
            looking: true,
            game: None,
            endpoint: None,
            looked: Instant::now(),
            orders,
            news,
            speaker,
            wanted: word("program"),
            now,
        })
    }

    pub fn t(&self, key: &'static str) -> &'static str {
        find(self.language, key).unwrap_or(key)
    }

    pub fn wear(&mut self, prefs: &crate::home::Prefs, language: Language) {
        self.editor.clone_from(&prefs.code);
        self.desk.size = prefs.letters;
        self.desk.hints = prefs.hints;
        self.language = language;
    }

    pub fn saved(&self) -> Value {
        let program = self.program().map(|program| program.name.as_str());
        json!({
            "program": program, "arguments": self.settings.arguments,
            "release": self.settings.release, "follow": self.settings.follow,
        })
    }

    pub fn program(&self) -> Option<&Program> {
        self.programs.get(self.settings.program)
    }

    pub fn is_running(&self) -> bool {
        self.game.is_some()
    }

    pub fn open_file(&mut self, path: &Path, line: u32) {
        if !self.editor.is_empty() {
            launch::code(&self.root, path, line, &self.editor);
        } else if let Err(error) = self.desk.open(path, line) {
            self.lines.push_back(error.to_string());
        }
    }

    pub fn open_first(&mut self) {
        if !self.editor.is_empty() {
            return launch::code(&self.root, &self.root, 0, &self.editor);
        }
        let own = self.program().and_then(|program| program.source.clone());
        if let Some(path) = own {
            self.open_file(&path, 1);
        }
    }

    pub fn save_code(&mut self) {
        if let Err(error) = self.desk.save() {
            self.lines.push_back(error.to_string());
        }
    }

    pub fn may_close(&mut self) -> bool {
        if self.abandoned {
            return true;
        }
        self.save_code();
        if self.ask_page() {
            return false;
        }
        let left = self.desk.unsaved().next().is_some();
        if left {
            let words = ["unsaved.code.title", "unsaved.code.text"];
            self.question = Some(Question::of_closing(self.language, words));
        }
        !left
    }

    fn ask_page(&mut self) -> bool {
        if self.question.is_none()
            && let Some(path) = self.desk.clashed()
        {
            self.question = Some(Question::of_page(self.language, path));
            return true;
        }
        self.desk.clashed().is_some()
    }

    fn draft(&self) -> Draft {
        Draft {
            scene: None,
            pages: self.desk.drafts(),
        }
    }

    fn poll_journal(&mut self) -> bool {
        if let Some(trouble) = self.journal.poll() {
            self.line(format!("{}: {trouble}", self.t("journal.failed")));
        }
        if let Some(kept) = self.journal.found() {
            let asks = self.question.is_none();
            if asks {
                self.question = Some(Question::of_journal(self.language, kept));
            }
            return asks;
        }
        if self.journal.is_due(self.now, self.desk.mark(0)) {
            self.journal.write(self.draft());
        }
        false
    }

    pub fn finish(&mut self) {
        self.save_code();
        let left = !self.abandoned && self.desk.unsaved().next().is_some();
        let draft = left.then(|| self.draft());
        self.journal.finish(draft);
    }

    pub fn answered(&mut self, act: Act) {
        match act {
            Act::Answer(Answer::Recover(false)) => self.journal.forget(),
            Act::Answer(Answer::Recover(true)) => {
                let Some(kept) = self.journal.take() else {
                    return;
                };
                let line = if self.desk.bring_back(kept.pages, self.now) {
                    self.t("journal.restored").to_owned()
                } else {
                    self.journal.put_aside();
                    let folder = crate::journal::folder().join("old");
                    format!("{} {}", self.t("journal.kept"), folder.display())
                };
                self.lines.push_back(line);
            }
            Act::Close => self.closing = true,
            Act::Answer(Answer::Leave) => (self.abandoned, self.closing) = (true, true),
            Act::Answer(Answer::Page(pick, path)) => {
                let line = match self.desk.settle(&path, pick, self.now) {
                    Ok(Some(copy)) => format!("{}: {}", self.t("clash.code.copied"), copy.display()),
                    Ok(None) => return,
                    Err(error) => error.to_string(),
                };
                self.lines.push_back(line);
            }
            _ => {}
        }
    }

    pub fn order(&mut self, task: Task) {
        self.save_code();
        let Some(program) = self.program().cloned() else {
            return;
        };
        if task == Task::Build || task == Task::Run {
            self.stop();
        }
        if task == Task::Test {
            self.tests = None;
        }
        self.task = Some(task);
        let release = self.settings.release;
        let _ = self.orders.send(Order {
            task,
            program,
            release,
        });
    }

    pub fn stop(&mut self) {
        self.agent = None;
        if let Some(mut game) = self.game.take() {
            let _ = game.kill();
            let _ = game.wait();
        }
        if let Some(endpoint) = self.endpoint.take() {
            let _ = std::fs::remove_file(endpoint);
        }
    }

    fn line(&mut self, line: String) {
        if let Some(rest) = line.strip_prefix("test result: ") {
            let count = |word: &str| {
                let place = rest.find(word)?;
                rest[..place].split_whitespace().next_back()?.parse::<u32>().ok()
            };
            let (good, bad) = self.tests.unwrap_or_default();
            self.tests = Some((
                good + count(" passed").unwrap_or(0),
                bad + count(" failed").unwrap_or(0),
            ));
        }
        self.lines.push_back(line);
        if self.lines.len() > MOST_LINES {
            self.lines.pop_front();
        }
    }

    fn launch(&mut self, program: &Path) {
        self.stop();
        let folder = std::env::temp_dir().join("thrust-editor");
        let endpoint = folder.join(format!("{}-{}.json", std::process::id(), self.now.to_bits()));
        let mut command = Command::new(program);
        command
            .current_dir(&self.root)
            .args(words(&self.settings.arguments))
            .env("CARGO_MANIFEST_DIR", &self.root)
            .env("THRUST_AGENT", &endpoint)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        match quiet(&mut command).spawn() {
            Ok(mut child) => {
                if let Some(pipe) = child.stdout.take() {
                    speak(pipe, self.speaker.clone());
                }
                if let Some(pipe) = child.stderr.take() {
                    speak(pipe, self.speaker.clone());
                }
                self.game = Some(child);
                self.endpoint = Some(endpoint);
            }
            Err(error) => self.line(format!("{}: {error}", program.display())),
        }
    }

    fn hear(&mut self, news: News) {
        match news {
            News::Programs(Ok(programs)) => {
                self.looking = false;
                self.programs = programs;
                let place = self
                    .programs
                    .iter()
                    .position(|program| program.name == self.wanted);
                self.settings.program = place.unwrap_or(0);
            }
            News::Programs(Err(error)) => {
                self.looking = false;
                self.line(error.message);
            }
            News::Began(task) => {
                self.task = Some(task);
                self.since = self.now;
                self.compiling.clear();
            }
            News::Compiled(name) => self.compiling = name,
            News::Line(line) => self.line(line),
            News::Ended(task, good, problems, program) => {
                self.task = None;
                self.failed = !good;
                if task != Task::Test {
                    self.problems = problems;
                }
                match (task, good, program) {
                    (Task::Check, true, _) => self.order(Task::Run),
                    (Task::Run, true, Some(program)) => self.launch(&program),
                    _ => {}
                }
            }
        }
    }

    pub fn poll(&mut self, now: f64) -> bool {
        self.now = now;
        self.desk.refresh_at(now);
        let mut busy = self.task.is_some() || self.looking || self.ask_page() | self.poll_journal();
        match self.desk.think(now) {
            Ok(thinks) => busy |= thinks,
            Err(error) => self.line(error.to_string()),
        }
        while let Ok(news) = self.news.try_recv() {
            busy = true;
            self.hear(news);
        }
        if self.changes.try_iter().count() > 0 && self.settings.follow && self.is_running() {
            self.order(Task::Check);
            busy = true;
        }
        if let Some(game) = &mut self.game
            && let Ok(Some(status)) = game.try_wait()
        {
            self.game = None;
            self.agent = None;
            self.line(format!("[{status}]"));
            busy = true;
        }
        if let Some(agent) = &mut self.agent {
            busy |= agent.poll();
        }
        if self.is_running() && self.looked.elapsed() > Duration::from_millis(500) {
            self.looked = Instant::now();
            match (&self.agent, &self.endpoint) {
                (None, Some(endpoint)) if endpoint.is_file() => {
                    self.agent = Some(Agent::attach(endpoint.clone()));
                    busy = true;
                }
                (Some(agent), _) if !agent.paused => agent.ask(json!({ "do": "time", "action": "status" })),
                _ => {}
            }
        }
        busy
    }

    pub fn describe(&self) -> Value {
        json!({
            "code": self.name, "root": self.root, "running": self.is_running(), "failed": self.failed,
            "busy": self.task.is_some() || self.looking, "tests": self.tests,
            "programs": self.programs.iter().map(|program| &program.name).collect::<Vec<_>>(),
            "problems": self.problems.iter().map(|problem| &problem.text).collect::<Vec<_>>(),
            "desk": self.desk.describe(), "lines": self.lines, "agent": self.agent.as_ref().map(|agent| &agent.state),
        })
    }
}

impl Drop for Code {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_come_before_examples_and_libraries_are_left_out() {
        let target = |name: &str, kind: &str| json!({ "name": name, "kind": [kind] });
        let data = json!({ "packages": [
            { "name": "kit", "targets": [target("kit", "lib"), target("show", "example")] },
            { "name": "game", "targets": [target("game", "bin"), target("build-script-build", "custom-build")] },
        ]});
        let names: Vec<_> = read_programs(&data)
            .into_iter()
            .map(|program| program.name)
            .collect();
        assert_eq!(names, ["game", "show"]);
    }

    #[test]
    fn arguments_keep_quoted_spaces() {
        assert_eq!(
            words(r#"--level 3  --saves "C:/My Saves" """#),
            ["--level", "3", "--saves", "C:/My Saves", ""]
        );
        assert!(words("   ").is_empty());
    }
}

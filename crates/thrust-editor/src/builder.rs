mod badge;
mod bundle;
mod goods;
mod quick;

use crate::kit::Kit;
use crate::sdk;
use crate::tongue::Tongue;
use quick::{Known, Swap};
use serde_json::Value;
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use thrust_core::{Error, Result};

#[derive(Clone, PartialEq, Debug)]
pub struct Problem {
    pub severe: bool,
    pub text: String,
    pub detail: String,
    pub file: Option<PathBuf>,
    pub line: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Live,
    Export(&'static str),
}

impl std::fmt::Display for Job {
    fn fmt(&self, to: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Live => to.write_str("Live"),
            Self::Export(system) => write!(to, "Export {system}"),
        }
    }
}

pub enum News {
    Swapped,
    Began(Job),
    Compiled(String),
    Ended(Job, bool, Vec<Problem>, f32),
    Exported(Result<PathBuf>),
}

pub struct Builder {
    orders: Sender<Job>,
    pub news: Receiver<News>,
}

struct Shop {
    root: PathBuf,
    slug: String,
    name: String,
    news: Sender<News>,
    known: RefCell<Option<Known>>,
}

#[cfg(windows)]
pub fn quiet(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    crate::outfit::dress(command).creation_flags(NO_WINDOW)
}

#[cfg(not(windows))]
pub fn quiet(command: &mut Command) -> &mut Command {
    crate::outfit::dress(command)
}

pub fn problem(message: &Value, root: &Path) -> Option<Problem> {
    let message = message.get("message")?;
    let level = message.get("level")?.as_str()?;
    let severe = level.starts_with("error");
    if !severe && level != "warning" {
        return None;
    }
    let text = message.get("message")?.as_str()?.to_owned();
    if text.starts_with("aborting due to")
        || text.contains("warning emitted")
        || text.contains("warnings emitted")
    {
        return None;
    }
    let spans = message.get("spans").and_then(Value::as_array);
    let main = spans.and_then(|spans| {
        let primary = |span: &&Value| span.get("is_primary").and_then(Value::as_bool) == Some(true);
        spans.iter().find(primary)
    });
    if let Some(found) = system_problem(&text, main, root) {
        return Some(found);
    }
    let label = main
        .and_then(|span| span.get("label")?.as_str())
        .unwrap_or_default();
    let file = main.and_then(|span| span.get("file_name")?.as_str());
    let line = main
        .and_then(|span| span.get("line_start")?.as_u64())
        .unwrap_or(0);
    Some(Problem {
        severe,
        text,
        detail: label.to_owned(),
        file: file.map(|file| straight(&root.join(file))),
        line: line as u32,
    })
}

fn system_problem(text: &str, main: Option<&Value>, root: &Path) -> Option<Problem> {
    if !text.contains("IntoSystem<") {
        return None;
    }
    let line = main?.pointer("/text/0/text")?.as_str()?;
    let (_, rest) = line.split_once(".add(")?;
    let (module, name) = rest.split_once(')')?.0.split_once("::")?;
    let file = root.join("scripts").join(format!("{module}.rs"));
    let source = std::fs::read_to_string(&file).unwrap_or_default();
    let head = format!("fn {name}(");
    let line = source.lines().position(|line| line.contains(&head))?;
    Some(Problem {
        severe: true,
        text: format!(
            "`{name}` cannot run each step: at most 8 parameters, each of them Res, ResMut, Query, Commands or Local"
        ),
        detail: String::new(),
        file: Some(file),
        line: line as u32 + 1,
    })
}

fn sharp_problem(line: &str) -> Option<Problem> {
    let (place, text) = line.trim_start().split_once(": error ")?;
    let (path, spot) = place.strip_suffix(')')?.rsplit_once('(')?;
    let (code, text) = text.split_once(": ")?;
    let number = spot.split(',').next()?.parse().ok()?;
    let own = path.ends_with(".lua")
        || code == "THRUST"
        || path.ends_with(".cs") && !path.ends_with("Glue.cs") && !path.ends_with("Thrust.cs");
    Some(Problem {
        severe: true,
        text: text.to_owned(),
        detail: if code == "THRUST" {
            String::new()
        } else {
            code.to_owned()
        },
        file: own.then(|| PathBuf::from(path)),
        line: number,
    })
}

fn straight(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for piece in path.components() {
        match piece {
            Component::ParentDir => {
                result.pop();
            }
            Component::CurDir => {}
            piece => result.push(piece),
        }
    }
    result
}

fn plain(text: String) -> Problem {
    Problem {
        severe: true,
        text,
        detail: String::new(),
        file: None,
        line: 0,
    }
}

pub fn compile(
    command: &mut Command,
    root: &Path,
    mut tell: impl FnMut(String),
) -> (bool, Vec<Problem>, Vec<PathBuf>) {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match quiet(command).spawn() {
        Ok(child) => child,
        Err(error) => return (false, vec![plain(format!("cargo: {error}"))], Vec::new()),
    };
    let errors = child.stderr.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        })
    });
    let (mut problems, mut programs) = (Vec::new(), Vec::new());
    for line in child
        .stdout
        .take()
        .into_iter()
        .flat_map(|pipe| BufReader::new(pipe).lines())
    {
        let Some(message) = line
            .ok()
            .and_then(|line| serde_json::from_str::<Value>(&line).ok())
        else {
            continue;
        };
        match message.get("reason").and_then(Value::as_str) {
            Some("compiler-message") => {
                if let Some(found) = problem(&message, root)
                    && !problems.contains(&found)
                {
                    problems.push(found);
                }
            }
            Some("compiler-artifact") => {
                programs.extend(
                    message
                        .get("executable")
                        .and_then(Value::as_str)
                        .map(PathBuf::from),
                );
                let name = message
                    .get("target")
                    .and_then(|target| target.get("name")?.as_str());
                let fresh = message.get("fresh").and_then(Value::as_bool) == Some(true);
                if let Some(name) = name.filter(|_| !fresh) {
                    tell(name.to_owned());
                }
            }
            _ => {}
        }
    }
    let good = child.wait().is_ok_and(|status| status.success());
    let text = errors.and_then(|thread| thread.join().ok()).unwrap_or_default();
    if !good {
        problems.extend(text.lines().filter_map(sharp_problem));
    }
    if !good && !problems.iter().any(|problem| problem.severe) {
        let lines: Vec<_> = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("Compiling"))
            .collect();
        let from = lines.len().saturating_sub(6);
        problems.push(plain(lines[from..].join(" ")));
    }
    problems.sort_by_key(|problem| !problem.severe);
    (good, problems, programs)
}

fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub fn has_sharp(root: &Path) -> bool {
    let files = std::fs::read_dir(root.join("scripts"))
        .into_iter()
        .flatten()
        .flatten();
    files
        .into_iter()
        .any(|file| Tongue::of(&file.path()) == Tongue::Sharp)
}

impl Shop {
    fn build(&self, job: Job) -> bool {
        let (start, began) = (std::time::Instant::now(), std::time::SystemTime::now());
        let _ = self.news.send(News::Began(job));
        if job == Job::Live && sdk::is_loose(&self.root) {
            let mut problems = quick::loose(&self.root);
            if problems.is_empty()
                && !sdk::has_stage()
                && let Err(error) = self.stage_for_loose()
            {
                problems.push(plain(error.message));
            }
            let (good, seconds) = (problems.is_empty(), start.elapsed().as_secs_f32());
            let _ = self.news.send(News::Ended(job, good, problems, seconds));
            if good && self.known.replace(Known::read(&self.root)).is_some() {
                let _ = self.news.send(News::Swapped);
            }
            return good;
        }
        let own = (job == Job::Live).then(|| Known::read(&self.root)).flatten();
        let swap = own.as_ref().map(|own| own.swap(self.known.borrow().as_ref()));
        let ended = match swap {
            Some(Swap::Done(problems)) => Some((true, problems)),
            Some(Swap::Mistake(problem)) => Some((false, vec![problem])),
            _ => None,
        };
        if let Some((good, problems)) = ended {
            let seconds = start.elapsed().as_secs_f32();
            if let Some(mut own) = own.filter(|_| good) {
                own.problems.clone_from(&problems);
                self.known.replace(Some(own));
            }
            let _ = self.news.send(News::Ended(job, good, problems, seconds));
            if good {
                let _ = self.news.send(News::Swapped);
            }
            return good;
        }
        let mut tell = |name| {
            let _ = self.news.send(News::Compiled(name));
        };
        let command = match job {
            Job::Live => self
                .outfit(&mut tell)
                .and_then(|()| sdk::make_ready(&mut tell))
                .and_then(|()| sdk::claim(&sdk::target(), &self.root, &self.slug))
                .map(|()| sdk::cargo(&self.root, &[])),
            Job::Export(system) => self
                .outfit(&mut tell)
                .and_then(|()| self.export_command(system, &mut tell)),
        };
        let (good, problems) = match command {
            Ok(mut command) => {
                let (good, problems, _) = compile(&mut command, &self.root, tell);
                (good, problems)
            }
            Err(error) => (false, vec![plain(error.message)]),
        };
        if good && job == Job::Live {
            sdk::note_built(&self.root, began);
            let mut own = own;
            if let Some(own) = &mut own {
                own.problems.clone_from(&problems);
            }
            self.known.replace(own);
        }
        let seconds = start.elapsed().as_secs_f32();
        let _ = self.news.send(News::Ended(job, good, problems, seconds));
        good
    }

    fn kit(system: &'static str) -> Result<Kit> {
        Kit::of(system).ok_or_else(|| Error::new("editor.export", system))
    }

    fn export_command(&self, system: &'static str, tell: &mut dyn FnMut(String)) -> Result<Command> {
        let kit = Self::kit(system)?;
        kit.install(&self.root, has_sharp(&self.root), tell)?;
        let wish = goods::Wish::read(&self.settings());
        let failed = Error::wrap::<std::io::Error>("editor.icon", &wish.icon);
        let place = self.root.join("dist").join("icon.res");
        let icon = if system == "windows" && kit.is_own() {
            goods::icon(&self.root, &wish, &place).map_err(failed)?
        } else {
            None
        };
        sdk::claim(&kit.builds(), &self.root, &self.slug)?;
        Ok(kit.command(&self.root, &format!("{}_stage", self.slug), icon.as_deref()))
    }

    fn settings(&self) -> Value {
        crate::home::read(&self.root.join("thrust.json")).unwrap_or_default()
    }

    fn package(&self, system: &'static str) -> Result<PathBuf> {
        let kit = Self::kit(system)?;
        let place = self.root.join("dist").join(system);
        let wrap = || Error::wrap::<std::io::Error>("editor.export", place.display());
        let end = kit.ending();
        let data = place.join("data");
        std::fs::create_dir_all(&data).map_err(wrap())?;
        let program = kit.program(&format!("{}_stage", self.slug));
        let own = place.join(format!("{}{end}", self.name));
        std::fs::copy(&program, &own).map_err(wrap())?;
        std::fs::copy(self.root.join("thrust.json"), data.join("thrust.json")).map_err(wrap())?;
        goods::deliver(&self.root, &data, &self.settings()).map_err(wrap())?;
        for folder in ["scenes", "materials", "shaders"] {
            let (from, to) = (self.root.join(folder), data.join(folder));
            if to.is_dir() {
                std::fs::remove_dir_all(&to).map_err(wrap())?;
            }
            if from.is_dir() {
                copy_folder(&from, &to).map_err(wrap())?;
            }
        }
        if has_sharp(&self.root) {
            crate::sharp::pack(&place.join("dotnet"), kit.runtime().as_deref()).map_err(wrap())?;
        }
        if cfg!(windows) && !kit.is_own() {
            let bundle = place.with_file_name(format!("{} {system}.tar", self.name));
            bundle::pack(&place, &self.name, &own, &bundle).map_err(wrap())?;
        }
        Ok(place)
    }

    fn work(&self, orders: &Receiver<Job>) {
        while let Ok(first) = orders.recv() {
            let mut jobs = vec![first];
            for job in orders.try_iter() {
                if !jobs.contains(&job) {
                    jobs.push(job);
                }
            }
            for job in jobs {
                if self.build(job)
                    && let Job::Export(system) = job
                {
                    let _ = self.news.send(News::Exported(self.package(system)));
                }
            }
        }
    }
}

pub fn export(root: &Path, system: &'static str) -> Result<PathBuf> {
    let project = crate::project::Project::open(root)?;
    let (news, told) = channel();
    let shop = Shop {
        root: project.root.clone(),
        slug: project.slug.clone(),
        name: project.name.clone(),
        news,
        known: RefCell::new(None),
    };
    let teller = thread::spawn(move || {
        let mut troubles = Vec::new();
        for news in told {
            match news {
                News::Compiled(name) => println!("{name}"),
                News::Ended(_, _, problems, _) => troubles = problems,
                _ => {}
            }
        }
        troubles
    });
    let good = shop.build(Job::Export(system));
    let place = good.then(|| shop.package(system));
    drop(shop);
    let troubles = teller.join().unwrap_or_default();
    for problem in &troubles {
        let file = problem.file.as_ref().map(|file| file.display().to_string());
        println!("{}:{}: {}", file.unwrap_or_default(), problem.line, problem.text);
    }
    place.unwrap_or_else(|| Err(Error::new("editor.export", "the game does not build")))
}

impl Builder {
    pub fn new(root: &Path, slug: &str, name: &str) -> Result<Self> {
        let (orders, waiting) = channel();
        let (sender, news) = channel();
        let shop = Shop {
            root: root.to_owned(),
            slug: slug.to_owned(),
            name: name.to_owned(),
            news: sender,
            known: RefCell::new(None),
        };
        thread::Builder::new()
            .name("build".into())
            .spawn(move || shop.work(&waiting))
            .map_err(Error::wrap("editor.thread", "build"))?;
        Ok(Self { orders, news })
    }

    pub fn order(&self, job: Job) {
        let _ = self.orders.send(job);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_system_with_too_many_parameters_is_named() {
        let root = std::env::temp_dir().join(format!("thrust-system-{}", std::process::id()));
        std::fs::create_dir_all(root.join("scripts")).unwrap();
        std::fs::write(root.join("scripts/pilot.rs"), "\npub fn fly(\n").unwrap();
        let message = json!({ "message": {
            "level": "error", "message": "the trait bound `fn(A) {fly}: IntoSystem<_>` is not satisfied",
            "spans": [{ "is_primary": true, "file_name": "out/scripts.rs", "line_start": 19,
                "text": [{ "text": "    builder.add(pilot::fly);" }] }],
        }});
        let found = problem(&message, &root).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert!(found.line == 2 && found.file.unwrap().ends_with("pilot.rs") && found.text.contains("`fly`"));
    }

    #[test]
    fn compiler_messages_keep_their_place() {
        let message = json!({ "message": {
            "level": "error", "message": "mismatched types",
            "spans": [
                { "is_primary": false, "file_name": "a.rs", "line_start": 1, "label": null },
                { "is_primary": true, "file_name": "scripts/b.rs", "line_start": 7, "label": "expected f32" },
            ],
        }});
        let found = problem(&message, Path::new("root")).unwrap();
        assert_eq!((found.severe, found.line), (true, 7));
        assert_eq!(found.detail, "expected f32");
        assert_eq!(found.file.unwrap(), Path::new("root").join("scripts/b.rs"));
        let note = json!({ "message": { "level": "note", "message": "x", "spans": [] } });
        assert!(problem(&note, Path::new("")).is_none());
    }
    #[test]
    fn mistakes_in_sharp_scripts_are_problems() {
        let line = "  P:\\a (b)\\scripts\\Spin.cs(12,9): error CS0103: The name 'x' does not exist: here";
        let found = sharp_problem(line).unwrap();
        assert_eq!((found.line, found.detail.as_str()), (12, "CS0103"));
        assert_eq!(found.file.unwrap(), Path::new("P:\\a (b)\\scripts\\Spin.cs"));
        assert_eq!(found.text, "The name 'x' does not exist: here");
    }

    #[test]
    fn paths_of_problems_have_no_detours() {
        let path = straight(Path::new("a/code/game/../../scripts/./lift.rs"));
        assert_eq!(path, Path::new("a/scripts/lift.rs"));
    }
}

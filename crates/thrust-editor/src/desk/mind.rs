use crate::builder::quiet;
use crate::home::write;
use crate::sdk;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

const BEGIN: Duration = Duration::from_secs(30);
const LOOK: Duration = Duration::from_secs(1);
const PROGRAM: &str = "rust-analyzer";
const EDITORS: [&str; 4] = [".vscode", ".vscode-insiders", ".vscode-oss", ".cursor"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Starting,
    Installing,
    Ready,
    Missing,
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    Words,
    About,
    Origin,
    Call,
}

impl Ask {
    fn method(self) -> &'static str {
        match self {
            Self::Words => "textDocument/completion",
            Self::About => "textDocument/hover",
            Self::Origin => "textDocument/definition",
            Self::Call => "textDocument/signatureHelp",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Spot {
    pub path: PathBuf,
    pub edition: u64,
    pub place: usize,
}

enum Order {
    Say(Value),
    Quit,
}

enum News {
    State(State),
    Answer(u64, Value),
}

pub struct Mind {
    pub state: State,
    orders: Sender<Order>,
    news: Receiver<News>,
    known: HashMap<PathBuf, (u64, i64)>,
    waiting: HashMap<u64, (Ask, Spot)>,
    next: u64,
}

pub fn address(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let mut out = String::from(if path.starts_with('/') {
        "file://"
    } else {
        "file:///"
    });
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn path_of(address: &str) -> Option<PathBuf> {
    let rest = address.strip_prefix("file://")?;
    let mut bytes = Vec::new();
    let mut left = rest.bytes();
    while let Some(byte) = left.next() {
        if byte == b'%' {
            let pair = [left.next()?, left.next()?];
            let pair = std::str::from_utf8(&pair).ok()?;
            bytes.push(u8::from_str_radix(pair, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    let mut letters = path.chars();
    let drive = (letters.next(), letters.next(), letters.next());
    if let (Some('/'), Some(drive), Some(':')) = drive {
        let path = format!("{}{}", drive.to_ascii_uppercase(), &path[2..]);
        return Some(PathBuf::from(path.replace('/', std::path::MAIN_SEPARATOR_STR)));
    }
    Some(PathBuf::from(path))
}

fn hear(pipe: &mut impl BufRead) -> Option<Value> {
    let mut length = 0;
    loop {
        let mut line = String::new();
        if pipe.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    pipe.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

fn tell(pipe: &mut impl Write, mut message: Value) -> std::io::Result<()> {
    message["jsonrpc"] = json!("2.0");
    let body = message.to_string();
    write!(pipe, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    pipe.flush()
}

fn works(program: &Path) -> bool {
    let mut command = Command::new(program);
    command.arg("--version").stdin(Stdio::null());
    quiet(&mut command)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn find() -> Option<PathBuf> {
    let usual = PathBuf::from(PROGRAM);
    if works(&usual) {
        return Some(usual);
    }
    let home = std::env::home_dir()?;
    let mut found = Vec::new();
    for editor in EDITORS {
        let Ok(folders) = std::fs::read_dir(home.join(editor).join("extensions")) else {
            continue;
        };
        for folder in folders.flatten() {
            let name = folder.file_name().to_string_lossy().into_owned();
            let program = format!("server/{PROGRAM}{}", std::env::consts::EXE_SUFFIX);
            let program = folder.path().join(program);
            if name.starts_with("rust-lang.rust-analyzer") && program.is_file() {
                let time = program.metadata().and_then(|about| about.modified()).ok();
                found.push((time, program));
            }
        }
    }
    found.sort();
    found
        .into_iter()
        .rev()
        .map(|(_, path)| path)
        .find(|path| works(path))
}

fn install() -> bool {
    let mut command = Command::new("rustup");
    command
        .args(["component", "add", PROGRAM, "rust-src"])
        .stdin(Stdio::null());
    quiet(&mut command)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn modules(root: &Path) -> String {
    let files = thrust_play_build::folder::scripts(&root.join("scripts"));
    files
        .iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.strip_suffix(".rs")?;
            let place = thrust_play_build::folder::shown(path.strip_prefix(root).ok()?);
            Some(format!("#[path = \"{place}\"]\npub mod {name};\n"))
        })
        .collect()
}

fn helper(root: &Path) -> std::io::Result<PathBuf> {
    let folder = root.join(".thrust/hints");
    let play = sdk::crates().join("thrust-play");
    let play = play.to_string_lossy().replace('\\', "/");
    let text = format!(
        "[workspace]\n\n[package]\nname = \"hints\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n\
         [lib]\npath = \"../../scripts.rs\"\n\n[dependencies]\nthrust-play = {{ path = \"{play}\" }}\n"
    );
    std::fs::create_dir_all(&folder)?;
    let manifest = folder.join("Cargo.toml");
    if std::fs::read_to_string(&manifest).ok().as_deref() != Some(&text) {
        write(&manifest, text.as_bytes()).map_err(|error| std::io::Error::other(error.message))?;
    }
    let (own, theirs) = (folder.join("Cargo.lock"), root.join("Cargo.lock"));
    if !own.exists() && theirs.is_file() {
        std::fs::copy(theirs, own)?;
    }
    Ok(manifest)
}

fn beginning(root: &Path, manifest: Option<&Path>) -> Value {
    let threads = thread::available_parallelism().map_or(2, |count| (count.get() / 2).clamp(1, 4));
    let mut options = json!({
        "checkOnSave": false, "cachePriming": { "enable": false }, "files": { "watcher": "server" },
        "procMacro": { "enable": false }, "numThreads": threads,
        "completion": { "autoimport": { "enable": false }, "postfix": { "enable": false } },
        "cargo": { "allTargets": false, "extraArgs": ["--offline"], "buildScripts": { "enable": false } },
    });
    if let Some(manifest) = manifest {
        options["linkedProjects"] = json!([manifest]);
    }
    let folder = json!({ "uri": address(root), "name": "project" });
    json!({ "id": 0, "method": "initialize", "params": {
        "processId": std::process::id(), "rootUri": address(root), "workspaceFolders": [folder],
        "initializationOptions": options,
        "capabilities": {
            "general": { "positionEncodings": ["utf-8"] },
            "textDocument": {
                "completion": { "completionItem": { "snippetSupport": false } },
                "hover": { "contentFormat": ["plaintext"] },
            },
            "experimental": { "serverStatusNotification": true },
        },
    } })
}

fn opened(path: &Path, version: i64, text: &str) -> Value {
    let document = json!({ "uri": address(path), "languageId": "rust", "version": version, "text": text });
    json!({ "method": "textDocument/didOpen", "params": { "textDocument": document } })
}

fn changed(path: &Path, version: i64, text: &str) -> Value {
    json!({ "method": "textDocument/didChange", "params": {
        "textDocument": { "uri": address(path), "version": version },
        "contentChanges": [{ "text": text }],
    } })
}

fn listen(pipe: impl Read, begun: &Sender<()>, back: &Sender<Order>, news: &Sender<News>) {
    let mut pipe = BufReader::new(pipe);
    while let Some(mut message) = hear(&mut pipe) {
        let id = message.get("id").cloned();
        let method = message.get("method").and_then(Value::as_str);
        let sent = match (method, id) {
            (Some(_), Some(id)) => back.send(Order::Say(json!({ "id": id, "result": null }))).is_ok(),
            (Some("experimental/serverStatus"), None) => {
                let ready = message.pointer("/params/quiescent").and_then(Value::as_bool);
                ready != Some(true) || news.send(News::State(State::Ready)).is_ok()
            }
            (None, Some(id)) => match id.as_u64() {
                Some(0) => begun.send(()).is_ok(),
                Some(id) => news.send(News::Answer(id, message["result"].take())).is_ok(),
                None => true,
            },
            _ => true,
        };
        if !sent {
            break;
        }
    }
    let _ = back.send(Order::Quit);
}

fn serve(
    root: &Path,
    pipe: &mut ChildStdin,
    begun: &Receiver<()>,
    orders: &Receiver<Order>,
) -> std::io::Result<()> {
    let scripts = root.join("thrust.json").is_file();
    let manifest = if scripts { Some(helper(root)?) } else { None };
    tell(pipe, beginning(root, manifest.as_deref()))?;
    if begun.recv_timeout(BEGIN).is_err() {
        return Ok(());
    }
    tell(pipe, json!({ "method": "initialized", "params": {} }))?;
    let (list, mut version, mut looked) = (root.join("scripts.rs"), 1, Instant::now());
    let mut known = String::new();
    if scripts {
        known = modules(root);
        tell(pipe, opened(&list, version, &known))?;
    }
    loop {
        match orders.recv_timeout(LOOK) {
            Ok(Order::Say(message)) => tell(pipe, message)?,
            Ok(Order::Quit) | Err(RecvTimeoutError::Disconnected) => {
                tell(pipe, json!({ "id": u64::MAX, "method": "shutdown" }))?;
                return tell(pipe, json!({ "method": "exit" }));
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        if scripts && looked.elapsed() >= LOOK {
            looked = Instant::now();
            let now = modules(root);
            if now != known {
                version += 1;
                tell(pipe, changed(&list, version, &now))?;
                known = now;
            }
        }
    }
}

fn end(mut child: Child) {
    for _ in 0..20 {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn run(root: &Path, wanted: bool, back: Sender<Order>, orders: &Receiver<Order>, news: &Sender<News>) {
    if wanted {
        let _ = news.send(News::State(State::Installing));
        install();
        let _ = news.send(News::State(State::Starting));
    }
    let Some(program) = find() else {
        let _ = news.send(News::State(State::Missing));
        return;
    };
    let mut command = Command::new(program);
    command
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let child = quiet(command.stderr(Stdio::null())).spawn();
    if let Ok(mut child) = child {
        if let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) {
            let (tell, begun) = channel();
            let speaker = news.clone();
            thread::spawn(move || listen(stdout, &tell, &back, &speaker));
            if let Err(error) = serve(root, &mut stdin, &begun, orders) {
                eprintln!("{PROGRAM}: {error}");
            }
        }
        end(child);
    }
    let _ = news.send(News::State(State::Lost));
}

impl Mind {
    pub fn start(root: &Path, install: bool) -> Self {
        let ((orders, waiting), (speaker, news)) = (channel(), channel());
        let (root, back) = (root.to_owned(), orders.clone());
        thread::spawn(move || run(&root, install, back, &waiting, &speaker));
        Self {
            state: State::Starting,
            orders,
            news,
            known: HashMap::new(),
            waiting: HashMap::new(),
            next: 0,
        }
    }

    fn say(&self, message: Value) {
        let _ = self.orders.send(Order::Say(message));
    }

    pub fn learn(&mut self, path: &Path, edition: u64, text: &str) {
        match self.known.get_mut(path) {
            Some((known, _)) if *known == edition => {}
            Some((known, version)) => {
                (*known, *version) = (edition, *version + 1);
                let message = changed(path, *version, text);
                self.say(message);
            }
            None => {
                self.known.insert(path.to_owned(), (edition, 1));
                self.say(opened(path, 1, text));
            }
        }
    }

    pub fn forget(&mut self, open: impl Fn(&Path) -> bool) {
        let gone: Vec<_> = self.known.keys().filter(|path| !open(path)).cloned().collect();
        for path in gone {
            self.known.remove(&path);
            let document = json!({ "uri": address(&path) });
            self.say(json!({ "method": "textDocument/didClose", "params": { "textDocument": document } }));
        }
    }

    pub fn ask(&mut self, ask: Ask, spot: Spot, [line, column]: [usize; 2]) {
        self.next += 1;
        self.say(json!({ "id": self.next, "method": ask.method(), "params": {
            "textDocument": { "uri": address(&spot.path) },
            "position": { "line": line, "character": column },
        } }));
        self.waiting.retain(|_, (known, _)| *known != ask);
        self.waiting.insert(self.next, (ask, spot));
    }

    pub fn is_busy(&self) -> bool {
        !self.waiting.is_empty() || matches!(self.state, State::Starting | State::Installing)
    }

    pub fn poll(&mut self) -> Vec<(Ask, Spot, Value)> {
        let mut answers = Vec::new();
        for news in self.news.try_iter() {
            match news {
                News::State(state) => {
                    self.state = state;
                    if state == State::Lost {
                        self.waiting.clear();
                    }
                }
                News::Answer(number, value) => {
                    if let Some((ask, spot)) = self.waiting.remove(&number) {
                        answers.push((ask, spot, value));
                    }
                }
            }
        }
        answers
    }
}

impl Drop for Mind {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::Quit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_go_there_and_back() {
        let path = if cfg!(windows) {
            "C:\\My Игра\\a+b.rs"
        } else {
            "/my Игра/a+b.rs"
        };
        let address = address(Path::new(path));
        assert!(address.is_ascii() && !address.contains(' '));
        assert_eq!(path_of(&address).unwrap(), Path::new(path));
        assert!(path_of("https://a").is_none() && path_of("file:///a%4").is_none());
    }

    #[test]
    fn messages_go_there_and_back() {
        let mut pipe = Vec::new();
        tell(&mut pipe, json!({ "id": 1, "text": "é\r\n" })).unwrap();
        tell(&mut pipe, json!({ "id": 2 })).unwrap();
        let mut pipe = pipe.as_slice();
        assert_eq!(hear(&mut pipe).unwrap()["text"], "é\r\n");
        assert_eq!(hear(&mut pipe).unwrap()["id"], 2);
        assert!(hear(&mut pipe).is_none());
    }
}

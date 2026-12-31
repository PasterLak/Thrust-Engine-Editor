use crate::builder::quiet;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn silent() -> bool {
    std::env::var_os("THRUST_EDITOR_SILENT").is_some()
}

fn start(command: &mut Command) {
    if silent() {
        return;
    }
    let command = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Ok(mut child) = quiet(command).spawn() {
        std::thread::spawn(move || child.wait());
    }
}

#[cfg(target_os = "macos")]
const TOOLS_FOUND: &str = "THRUST_EDITOR_TOOLS";

pub fn folder(path: &Path) {
    let program = match std::env::consts::OS {
        "windows" => "explorer",
        "macos" => "open",
        _ => "xdg-open",
    };
    start(Command::new(program).arg(path));
}

pub fn show(path: &Path) {
    if path.is_dir() {
        return folder(path);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let place = path.to_string_lossy().replace('/', "\\");
        start(Command::new("explorer").raw_arg(format!("/select,\"{place}\"")));
    }
    #[cfg(target_os = "macos")]
    start(Command::new("open").arg("-R").arg(path));
    #[cfg(not(any(windows, target_os = "macos")))]
    folder(path.parent().unwrap_or(path));
}

#[cfg(target_os = "macos")]
pub fn find_tools() {
    use std::os::unix::process::CommandExt;
    let own = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<_> = std::env::split_paths(&own).collect();
    let count = folders.len();
    let home = std::env::var_os("HOME").map(|home| Path::new(&home).join(".cargo/bin"));
    let usual = [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/usr/local/share/dotnet",
        "/Applications/Visual Studio Code.app/Contents/Resources/app/bin",
    ];
    for folder in home.into_iter().chain(usual.map(Into::into)) {
        if folder.is_dir() && !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    if folders.len() == count || std::env::var_os(TOOLS_FOUND).is_some() {
        return;
    }
    let (Ok(path), Ok(program)) = (std::env::join_paths(folders), std::env::current_exe()) else {
        return;
    };
    let mut command = Command::new(program);
    command.args(std::env::args_os().skip(1));
    let error = command.env("PATH", path).env(TOOLS_FOUND, "1").exec();
    eprintln!("{error}");
}

fn is_known(program: &str) -> bool {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).any(|folder| {
        ["", ".cmd", ".exe"]
            .iter()
            .any(|end| folder.join(format!("{program}{end}")).is_file())
    })
}

pub fn code(root: &Path, path: &Path, line: u32, program: &str) {
    if !program.is_empty() && program != "code" {
        start(Command::new(program).arg(path));
        return;
    }
    if !is_known("code") {
        folder(path);
        return;
    }
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", "code"]);
        command
    } else {
        Command::new("code")
    };
    command.arg(root);
    if path != root {
        command
            .arg("-g")
            .arg(format!("{}:{}", path.display(), line.max(1)));
    }
    start(&mut command);
}

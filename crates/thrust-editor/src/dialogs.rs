use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, PoisonError};
use std::thread;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    Icon,
    Games,
}

pub struct Asked {
    pub goal: Goal,
    pub answer: Receiver<Option<PathBuf>>,
}

static TESTED: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn answer(path: PathBuf) {
    *TESTED.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
}

pub fn ask(goal: Goal, title: &str, near: PathBuf) -> Asked {
    let (tell, answer) = channel();
    let title = title.to_owned();
    thread::spawn(move || {
        let path = if crate::launch::silent() {
            TESTED.lock().unwrap_or_else(PoisonError::into_inner).take()
        } else {
            choose(goal, &title, near)
        };
        let _ = tell.send(path);
    });
    Asked { goal, answer }
}

#[cfg(windows)]
fn choose(goal: Goal, title: &str, near: PathBuf) -> Option<PathBuf> {
    let dialog = rfd::FileDialog::new().set_title(title);
    let dialog = match near.ancestors().find(|folder| folder.is_dir()) {
        Some(near) => dialog.set_directory(near.to_string_lossy().replace('/', "\\")),
        None => dialog,
    };
    match goal {
        Goal::Icon => dialog.add_filter("PNG, JPG", &["png", "jpg", "jpeg"]).pick_file(),
        Goal::Games => dialog.pick_folder(),
    }
}

#[cfg(not(windows))]
fn told(command: &mut std::process::Command) -> Option<PathBuf> {
    let done = command.output().ok().filter(|done| done.status.success())?;
    let text = String::from_utf8(done.stdout).ok()?;
    let path = text.trim_end_matches(['\n', '\r']);
    (!path.is_empty()).then(|| PathBuf::from(path))
}

#[cfg(target_os = "macos")]
fn choose(goal: Goal, title: &str, _near: PathBuf) -> Option<PathBuf> {
    let kind = match goal {
        Goal::Icon => "choose file of type {\"public.png\", \"public.jpeg\"}",
        Goal::Games => "choose folder",
    };
    let title = title.replace(['"', '\\'], " ");
    let script = format!("POSIX path of ({kind} with prompt \"{title}\")");
    told(std::process::Command::new("osascript").args(["-e", &script]))
}

#[cfg(not(any(windows, target_os = "macos")))]
fn choose(goal: Goal, title: &str, near: PathBuf) -> Option<PathBuf> {
    let start = format!("{}/", near.display());
    let has = |name: &str| {
        let paths = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&paths).any(|folder| folder.join(name).is_file())
    };
    let mut command;
    if has("zenity") {
        command = std::process::Command::new("zenity");
        command.args(["--file-selection", "--title", title, "--filename", &start]);
        match goal {
            Goal::Icon => command.arg("--file-filter=*.png *.jpg *.jpeg"),
            Goal::Games => command.arg("--directory"),
        };
    } else {
        command = std::process::Command::new("kdialog");
        command.args(["--title", title]);
        match goal {
            Goal::Icon => command.args(["--getopenfilename", &start, "*.png *.jpg *.jpeg"]),
            Goal::Games => command.args(["--getexistingdirectory", &start]),
        };
    }
    told(&mut command)
}

use crate::builder::{Problem, compile};
use crate::home::{read, write};
use crate::project::{Project, slug_of, templates};
use serde_json::json;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use thrust_core::{Error, Fnv, Result};

const OWN: [&str; 4] = ["thrust-play", "thrust-play-build", "thrust-stage", "thrust-wire"];
const WARM: &str = "Warm Up";
const SKIPPED: [&str; 3] = ["target", "examples", "benches"];

pub enum Step {
    Compiled(String),
    Done(Result<f32>),
}

pub fn editor_root() -> PathBuf {
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    own.ancestors().nth(2).unwrap_or(own).to_owned()
}

fn sdk() -> PathBuf {
    editor_root().join("sdk")
}

pub fn crates() -> PathBuf {
    sdk().join("ThrustEditor/crates")
}

pub fn target() -> PathBuf {
    sdk().join("build")
}

pub fn stages() -> PathBuf {
    sdk().join("stages")
}

pub fn stage_program() -> PathBuf {
    let name = format!("{}_stage{}", slug_of(WARM), std::env::consts::EXE_SUFFIX);
    target().join("debug").join(name)
}

pub fn library(slug: &str) -> PathBuf {
    let (start, end) = (std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX);
    target().join("debug").join(format!("{start}{slug}{end}"))
}

fn changed(path: &Path) -> Option<std::time::SystemTime> {
    path.metadata().ok()?.modified().ok()
}

fn built_file(root: &Path) -> PathBuf {
    root.join(".thrust/built.json")
}

fn known_stamp() -> Option<String> {
    let known = read(&stamp_file()).ok()?;
    known.get("stamp")?.as_str().map(ToOwned::to_owned)
}

pub fn note_built(root: &Path, began: std::time::SystemTime) {
    let began = began.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let note = json!({ "stamp": known_stamp(), "began": began.as_secs_f64() });
    if let Err(error) = write(&built_file(root), note.to_string().as_bytes()) {
        eprintln!("{error}");
    }
}

pub fn is_built(root: &Path, slug: &str) -> bool {
    let Ok(note) = read(&built_file(root)) else {
        return false;
    };
    let stamp = note.get("stamp").and_then(serde_json::Value::as_str);
    if stamp.is_none() || stamp != known_stamp().as_deref() || !library(slug).is_file() {
        return false;
    }
    let mut sources = vec![root.join("Cargo.toml"), root.join("scripts")];
    for folder in ["scripts", "code"] {
        if files(&root.join(folder), &mut sources).is_err() {
            return false;
        }
    }
    let began = note
        .get("began")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0);
    let older = |time: std::time::SystemTime| {
        let time = time.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        time.as_secs_f64() < began
    };
    sources.iter().all(|path| changed(path).is_some_and(older))
}

pub fn cache() -> PathBuf {
    sdk().join("cache")
}

fn failed(error: std::io::Error) -> Error {
    Error::new("editor.sdk", error.to_string())
}

fn files(folder: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            found.push(entry.path());
        } else if !SKIPPED.iter().any(|name| *name == entry.file_name()) {
            files(&entry.path(), found)?;
        }
    }
    Ok(())
}

fn mirror(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut wanted = Vec::new();
    files(from, &mut wanted)?;
    let mut names = BTreeSet::new();
    for path in wanted {
        let Ok(name) = path.strip_prefix(from) else {
            continue;
        };
        let place = to.join(name);
        let bytes = std::fs::read(&path)?;
        if std::fs::read(&place).ok().as_deref() != Some(bytes.as_slice()) {
            if let Some(folder) = place.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(&place, bytes)?;
        }
        names.insert(name.to_owned());
    }
    let mut present = Vec::new();
    files(to, &mut present)?;
    for path in present {
        if path.strip_prefix(to).is_ok_and(|name| !names.contains(name)) {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

fn copy_changed(from: &Path, to: &Path) -> std::io::Result<()> {
    let bytes = std::fs::read(from)?;
    if std::fs::read(to).ok().as_deref() == Some(bytes.as_slice()) {
        return Ok(());
    }
    std::fs::write(to, bytes)
}

fn sync() -> std::io::Result<()> {
    let editor = editor_root();
    let engine = editor.with_file_name("ThrustEngine");
    mirror(&engine.join("crates"), &sdk().join("ThrustEngine/crates"))?;
    copy_changed(&engine.join("Cargo.toml"), &sdk().join("ThrustEngine/Cargo.toml"))?;
    for name in OWN {
        mirror(&editor.join("crates").join(name), &crates().join(name))?;
    }
    copy_changed(&editor.join("Cargo.toml"), &sdk().join("ThrustEditor/Cargo.toml"))
}

pub fn ensure() -> Result<()> {
    if crates().join("thrust-stage/Cargo.toml").is_file() {
        return Ok(());
    }
    sync().map_err(failed)
}

fn stamp() -> std::io::Result<String> {
    let mut hash = Fnv::default();
    let mut found = Vec::new();
    for name in OWN {
        files(&editor_root().join("crates").join(name), &mut found)?;
    }
    files(&templates().join("base"), &mut found)?;
    found.push(editor_root().join("Cargo.lock"));
    found.sort();
    for path in found {
        hash = hash.write(&std::fs::read(path)?);
    }
    Ok(format!("{:016x}", hash.finish()))
}

fn stamp_file() -> PathBuf {
    sdk().join("ready.json")
}

pub fn is_ready() -> bool {
    let known = known_stamp();
    known.is_some() && known == stamp().ok()
}

pub fn cargo(root: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new("cargo");
    command
        .current_dir(root)
        .args(["build", "--message-format=json", "--color=never"])
        .args(arguments)
        .env("CARGO_TARGET_DIR", target());
    command
}

fn trouble(problems: &[Problem]) -> Error {
    let text = problems.first().map(|problem| problem.text.clone());
    Error::new("editor.sdk", text.unwrap_or_else(|| "cargo failed".into()))
}

fn build(tell: &mut dyn FnMut(String)) -> Result<()> {
    sync().map_err(failed)?;
    let root = sdk().join(WARM);
    if root.exists() {
        std::fs::remove_dir_all(&root).map_err(failed)?;
    }
    let project = Project::create(&sdk(), WARM, "empty")?;
    let host = format!("{}_stage", project.slug);
    for arguments in [Vec::new(), export_arguments(&host)] {
        let (good, problems, _) = compile(&mut cargo(&root, &arguments), &root, &mut *tell);
        if !good {
            return Err(trouble(&problems));
        }
    }
    let ready = json!({ "stamp": stamp().map_err(failed)? });
    write(&stamp_file(), format!("{ready}\n").as_bytes())
}

pub fn export_arguments(host: &str) -> Vec<&str> {
    let mut arguments = vec!["--release", "--no-default-features", "--features", "shipping"];
    arguments.extend(["-p", host]);
    arguments
}

pub fn prepare(mut tell: impl FnMut(String)) -> Result<f32> {
    let start = std::time::Instant::now();
    build(&mut tell).map(|()| start.elapsed().as_secs_f32())
}

pub fn prepare_aside() -> Receiver<Step> {
    let (tell, news): (Sender<Step>, _) = channel();
    thread::spawn(move || {
        let outcome = prepare(|name| {
            let _ = tell.send(Step::Compiled(name));
        });
        let _ = tell.send(Step::Done(outcome));
    });
    news
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mirror_copies_changes_and_leaves_equal_files_alone() {
        let root = std::env::temp_dir().join(format!("thrust-sdk-{}", std::process::id()));
        let (from, to) = (root.join("from"), root.join("to"));
        std::fs::create_dir_all(from.join("src")).unwrap();
        std::fs::create_dir_all(from.join("target")).unwrap();
        std::fs::write(from.join("src/a.rs"), "one").unwrap();
        std::fs::write(from.join("target/big"), "skip").unwrap();
        mirror(&from, &to).unwrap();
        let time = || to.join("src/a.rs").metadata().unwrap().modified().unwrap();
        let first = time();
        std::fs::write(to.join("old.rs"), "gone").unwrap();
        mirror(&from, &to).unwrap();
        assert_eq!(first, time());
        assert!(!to.join("old.rs").exists() && !to.join("target").exists());
        std::fs::write(from.join("src/a.rs"), "two").unwrap();
        mirror(&from, &to).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("src/a.rs")).unwrap(), "two");
        std::fs::remove_dir_all(root).unwrap();
    }
}

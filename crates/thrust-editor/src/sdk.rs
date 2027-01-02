use crate::builder::{Brake, News, Problem, compile};
use crate::home::{read, write};
use crate::project::{Project, slug_of, templates};
use serde_json::json;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use thrust_core::{Error, Fnv, Result};

const OWN: [&str; 4] = ["thrust-play", "thrust-play-build", "thrust-stage", "thrust-wire"];
const UPSCALERS: &str = "third_party/sdk/dlss/lib";
const DLSS: &str = "third_party/sdk/dlss/bin/nvngx_dlss.dll";
const WARM: &str = "Warm Up";
const MOST_LOOSE: usize = 64;
const LEFTOVER: Duration = Duration::from_secs(300);
const PAUSE: Duration = Duration::from_millis(200);
const SKIPPED: [&str; 3] = ["target", "examples", "benches"];

static ASIDE: Mutex<Option<String>> = Mutex::new(None);

pub fn aside() -> Option<String> {
    ASIDE.try_lock().ok()?.clone()
}

fn note_aside(what: Option<String>) {
    *ASIDE.lock().unwrap_or_else(PoisonError::into_inner) = what;
}

pub enum Step {
    Compiled(String),
    Done(Result<f32>),
}

fn root_around(program: &Path) -> Option<PathBuf> {
    let is_root = |folder: &PathBuf| {
        folder.join("templates/base").is_dir() && folder.join("crates/thrust-stage/Cargo.toml").is_file()
    };
    let around = program.ancestors().skip(1);
    around
        .flat_map(|folder| [folder.to_owned(), folder.join("ThrustEditor")])
        .find(is_root)
}

fn whole(editor: &Path) -> Result<()> {
    let engine = editor.with_file_name("ThrustEngine");
    let wanted = [
        (editor.join("templates/base"), "ThrustEditor"),
        (editor.join("crates/thrust-stage"), "ThrustEditor"),
        (engine.join("crates"), "ThrustEngine"),
    ];
    match wanted.iter().find(|(path, _)| !path.is_dir()) {
        Some((_, name)) => Err(Error::new(
            "editor.files",
            format!("no folder {name} near the program, extract the whole zip"),
        )),
        None => Ok(()),
    }
}

pub fn editor_root() -> PathBuf {
    static KNOWN: OnceLock<PathBuf> = OnceLock::new();
    let find = || {
        let program = std::env::current_exe().ok();
        let around = program.as_deref().and_then(root_around);
        let own = Path::new(env!("CARGO_MANIFEST_DIR"));
        around.unwrap_or_else(|| own.ancestors().nth(2).unwrap_or(own).to_owned())
    };
    KNOWN.get_or_init(find).clone()
}

fn is_open(folder: &Path) -> bool {
    let probe = folder.join(format!(".probe-{}", std::process::id()));
    let open = std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&probe, ""));
    let _ = std::fs::remove_file(&probe);
    open.is_ok()
}

fn sdk() -> PathBuf {
    static KNOWN: OnceLock<PathBuf> = OnceLock::new();
    let find = || {
        let near = editor_root().join("sdk");
        if is_open(&near) {
            return near;
        }
        let own = crate::home::folder().join("sdk");
        if is_open(&own) { own } else { near }
    };
    KNOWN.get_or_init(find).clone()
}

pub fn crates() -> PathBuf {
    sdk().join("ThrustEditor/crates")
}

pub fn target() -> PathBuf {
    sdk().join("build")
}

pub fn outfit() -> PathBuf {
    sdk().join("tools")
}

pub fn exports() -> PathBuf {
    sdk().join("export")
}

pub fn shader_tools() -> Option<PathBuf> {
    let tools = editor_root().with_file_name("ThrustEngine/third_party/sdk/vulkan");
    tools.is_dir().then_some(tools)
}

pub fn stages() -> PathBuf {
    sdk().join("stages")
}

pub fn stage_copy() -> Result<PathBuf> {
    let own = stages();
    std::fs::create_dir_all(&own).map_err(failed)?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let name = format!(
        "stage-{}-{:x}{}",
        std::process::id(),
        stamp.unwrap_or_default().as_nanos(),
        std::env::consts::EXE_SUFFIX
    );
    let program = own.join(name);
    let source = if is_ready() {
        stage_program()
    } else {
        ready_stage()
    };
    fresh_copy(&source, &program).map_err(failed)?;
    Ok(program)
}

fn fresh_copy(source: &Path, place: &Path) -> std::io::Result<()> {
    std::fs::copy(source, place)?;
    let file = std::fs::File::options().write(true).open(place)?;
    file.set_modified(std::time::SystemTime::now())
}

pub fn lasting_copy(source: &Path) -> std::io::Result<PathBuf> {
    let about = source.metadata()?;
    let time = about.modified()?.duration_since(std::time::UNIX_EPOCH);
    let print = Fnv::default()
        .write(source.to_string_lossy().as_bytes())
        .write(&about.len().to_le_bytes())
        .write(&time.unwrap_or_default().as_nanos().to_le_bytes())
        .finish();
    let place = stages().join(format!("engine-{print:016x}{}", std::env::consts::EXE_SUFFIX));
    if !place.is_file() {
        std::fs::create_dir_all(stages())?;
        let draft = place.with_extension(format!("draft-{}", std::process::id()));
        fresh_copy(source, &draft)?;
        std::fs::rename(&draft, &place).or_else(|error| {
            let _ = std::fs::remove_file(&draft);
            if place.is_file() { Ok(()) } else { Err(error) }
        })?;
    }
    Ok(place)
}

pub fn stage_program() -> PathBuf {
    let name = format!("{}_stage{}", slug_of(WARM), std::env::consts::EXE_SUFFIX);
    target().join("debug").join(name)
}

pub fn ready_stage() -> PathBuf {
    let name = format!("thrust-ready-stage{}", std::env::consts::EXE_SUFFIX);
    editor_root().join("ready").join(name)
}

pub fn ready_game(ending: &str) -> PathBuf {
    let name = format!("thrust-ready-game{ending}");
    editor_root().join("ready").join(name)
}

fn seal_file() -> PathBuf {
    editor_root().join("ready/seal.json")
}

fn is_sealed() -> bool {
    !seal_file().is_file() || fits(&seal_file())
}

pub fn seal() -> Result<()> {
    let mut seal = note()?;
    seal["own"] = print_of(&own_sources().map_err(failed)?).map_err(failed)?.into();
    write(&seal_file(), seal.to_string().as_bytes())
}

fn speaks_the_same() -> bool {
    let own = own_sources().and_then(|files| print_of(&files)).ok();
    let seal = read(&seal_file()).ok();
    let sealed = seal.as_ref().and_then(|seal| seal.get("own")?.as_str());
    sealed.is_some() && sealed == own.as_deref()
}

pub fn has_ready_stage() -> bool {
    ready_stage().is_file() && (is_sealed() || speaks_the_same())
}

pub fn has_ready_game(ending: &str) -> bool {
    ready_game(ending).is_file() && is_sealed()
}

pub fn has_stage() -> bool {
    has_ready_stage() || is_ready()
}

pub fn is_loose(root: &Path) -> bool {
    let files = thrust_play_build::folder::all(root);
    files.len() <= MOST_LOOSE && files.iter().all(|path| thrust_play_build::loose::runs(path))
}

pub fn library_of(root: &Path, slug: &str) -> PathBuf {
    if is_loose(root) {
        PathBuf::new()
    } else {
        library(slug)
    }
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

fn owner_file(target: &Path, slug: &str) -> PathBuf {
    target.join("owners").join(slug)
}

fn address(root: &Path) -> Vec<u8> {
    let whole = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
    whole.to_string_lossy().replace('\\', "/").into_bytes()
}

fn is_owner(target: &Path, root: &Path, slug: &str) -> bool {
    let known = std::fs::read(owner_file(target, slug)).ok();
    known.is_some_and(|known| known == address(root))
}

fn forget_builds(folder: &Path, slug: &str, deep: u32) -> std::io::Result<()> {
    let own = [slug.to_owned(), format!("{slug}_stage")];
    for entry in std::fs::read_dir(folder)?.flatten() {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if !path.is_dir() {
            continue;
        }
        if name == "build" {
            for build in own
                .iter()
                .filter_map(|own| std::fs::read_dir(path.join(own)).ok())
            {
                for build in build.flatten() {
                    let print = build.path().join("fingerprint");
                    if print.is_dir() {
                        std::fs::remove_dir_all(print)?;
                    }
                }
            }
        } else if name == ".fingerprint" {
            for print in std::fs::read_dir(&path)?.flatten() {
                let name = print.file_name().to_string_lossy().into_owned();
                let package = name.rsplit_once('-').map_or("", |(package, _)| package);
                if own.iter().any(|own| own == package) {
                    std::fs::remove_dir_all(print.path())?;
                }
            }
        } else if deep > 0 {
            forget_builds(&path, slug, deep - 1)?;
        }
    }
    Ok(())
}

pub fn claim(target: &Path, root: &Path, slug: &str) -> Result<()> {
    if is_owner(target, root, slug) {
        return Ok(());
    }
    if target.is_dir() {
        forget_builds(target, slug, 2).map_err(failed)?;
    }
    let _ = std::fs::remove_file(built_file(root));
    write(&owner_file(target, slug), &address(root))
}

pub fn is_built(root: &Path, slug: &str) -> bool {
    if !is_owner(&target(), root, slug) {
        return false;
    }
    let Ok(note) = read(&built_file(root)) else {
        return false;
    };
    let stamp = note.get("stamp").and_then(serde_json::Value::as_str);
    if stamp.is_none() || stamp != known_stamp().as_deref() || !library(slug).is_file() {
        return false;
    }
    let mut sources = vec![root.join("Cargo.toml")];
    sources.extend(thrust_play_build::folder::watched(root));
    sources.extend(thrust_play_build::folder::all(root));
    if files(&root.join("code"), &mut sources).is_err() {
        return false;
    }
    let began = note
        .get("began")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0);
    let older = |time: std::time::SystemTime| {
        let time = time.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        time.as_secs_f64() < began
    };
    let packs = thrust_play_build::blocks::packs::folder(root);
    if packs.is_dir() {
        sources.push(packs);
        sources.extend(thrust_play_build::blocks::packs::files(root));
    }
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

fn copy_resized(from: &Path, to: &Path) -> std::io::Result<()> {
    let Ok(own) = from.metadata() else {
        return Ok(());
    };
    if to.metadata().is_ok_and(|known| known.len() == own.len()) {
        return Ok(());
    }
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::copy(from, to).map(|_| ())
}

fn upscalers() -> PathBuf {
    sdk().join("ThrustEngine").join(UPSCALERS)
}

pub fn has_upscalers() -> bool {
    upscalers().is_dir()
}

fn sync() -> std::io::Result<()> {
    let editor = editor_root();
    let engine = editor.with_file_name("ThrustEngine");
    mirror(&engine.join("crates"), &sdk().join("ThrustEngine/crates"))?;
    copy_changed(&engine.join("Cargo.toml"), &sdk().join("ThrustEngine/Cargo.toml"))?;
    if engine.join(UPSCALERS).is_dir() {
        mirror(&engine.join(UPSCALERS), &upscalers())?;
        let library = Path::new(DLSS);
        copy_resized(&engine.join(library), &sdk().join("ThrustEngine").join(library))?;
    }
    for name in OWN {
        mirror(&editor.join("crates").join(name), &crates().join(name))?;
    }
    copy_changed(&editor.join("Cargo.toml"), &sdk().join("ThrustEditor/Cargo.toml"))
}

pub fn ensure() -> Result<()> {
    if crates().join("thrust-stage/Cargo.toml").is_file() {
        return Ok(());
    }
    whole(&editor_root())?;
    sync().map_err(failed)
}

pub fn renew() -> Result<()> {
    let _turn = crate::turn::take(&sdk());
    if whole(&editor_root()).is_err() {
        return Ok(());
    }
    sync().map_err(failed)
}

fn own_sources() -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for name in OWN {
        files(&editor_root().join("crates").join(name), &mut found)?;
    }
    files(&templates().join("base"), &mut found)?;
    found.push(editor_root().join("Cargo.lock"));
    found.sort();
    Ok(found)
}

fn sources() -> std::io::Result<Vec<PathBuf>> {
    let mut found = own_sources()?;
    let engine = editor_root().with_file_name("ThrustEngine");
    files(&engine.join("crates"), &mut found)?;
    found.push(engine.join("Cargo.toml"));
    found.sort();
    Ok(found)
}

fn stamp() -> std::io::Result<String> {
    print_of(&sources()?)
}

fn print_of(files: &[PathBuf]) -> std::io::Result<String> {
    let mut hash = Fnv::default();
    for path in files {
        hash = hash.write(&std::fs::read(path)?);
    }
    Ok(format!("{:016x}", hash.finish()))
}

fn glance() -> std::io::Result<String> {
    let mut hash = Fnv::default();
    for path in sources()? {
        let about = path.metadata()?;
        let time = about.modified()?.duration_since(std::time::UNIX_EPOCH);
        hash = hash.write(path.to_string_lossy().as_bytes());
        hash = hash.write(&about.len().to_le_bytes());
        hash = hash.write(&time.unwrap_or_default().as_nanos().to_le_bytes());
    }
    Ok(format!("{:016x}", hash.finish()))
}

fn note() -> Result<serde_json::Value> {
    let glance = glance().map_err(failed)?;
    Ok(json!({ "stamp": stamp().map_err(failed)?, "glance": glance }))
}

fn fits(file: &Path) -> bool {
    let Ok(mut known) = read(file) else {
        return false;
    };
    let seen = glance().ok();
    let is =
        |name: &str, own: Option<&str>| own.is_some() && known.get(name).and_then(|own| own.as_str()) == own;
    if is("glance", seen.as_deref()) {
        return true;
    }
    let same = is("stamp", stamp().ok().as_deref());
    if let (true, Some(seen)) = (same, seen) {
        known["glance"] = seen.into();
        if let Err(error) = write(file, known.to_string().as_bytes()) {
            eprintln!("{error}");
        }
    }
    same
}

fn stamp_file() -> PathBuf {
    sdk().join("ready.json")
}

pub fn is_ready() -> bool {
    fits(&stamp_file())
}

pub fn cargo(root: &Path) -> Command {
    let sharp = cfg!(windows) && has_upscalers();
    let wanted: &[&str] = if sharp {
        &["--features", "thrust-stage/sharp"]
    } else {
        &[]
    };
    run(root, "build", wanted)
}

pub fn run(root: &Path, order: &str, arguments: &[&str]) -> Command {
    let mut command = Command::new("cargo");
    command
        .current_dir(root)
        .args([order, "--message-format=json", "--color=never"])
        .args(arguments)
        .env("CARGO_TARGET_DIR", target());
    command
}

fn trouble(problems: &[Problem]) -> Error {
    let text = problems.first().map(|problem| problem.text.clone());
    Error::new("editor.sdk", text.unwrap_or_else(|| "cargo failed".into()))
}

fn clear(folder: &Path, patience: Duration) -> std::io::Result<()> {
    let start = Instant::now();
    while folder.exists() {
        match std::fs::remove_dir_all(folder) {
            Err(error) if start.elapsed() > patience => return Err(error),
            Err(_) => thread::sleep(PAUSE),
            Ok(()) => {}
        }
    }
    Ok(())
}

fn build(tell: &mut dyn FnMut(String), lines: Option<Sender<News>>) -> Result<()> {
    whole(&editor_root())?;
    crate::outfit::prepare(tell)?;
    sync().map_err(failed)?;
    let root = sdk().join(WARM);
    clear(&root, LEFTOVER).map_err(failed)?;
    Project::create(&sdk(), WARM, "empty")?;
    let (good, problems, _) = compile(&mut cargo(&root), &root, &Brake::default(), lines, &mut *tell);
    if !good {
        return Err(trouble(&problems));
    }
    write(&stamp_file(), note()?.to_string().as_bytes())
}

pub fn prepare(mut tell: impl FnMut(String)) -> Result<f32> {
    let start = std::time::Instant::now();
    let _turn = crate::turn::take(&sdk());
    build(&mut tell, None).map(|()| start.elapsed().as_secs_f32())
}

pub fn make_ready(tell: &mut dyn FnMut(String), lines: Sender<News>) -> Result<()> {
    let _turn = crate::turn::take(&sdk());
    if is_ready() {
        Ok(())
    } else {
        build(tell, Some(lines))
    }
}

pub fn prepare_aside() -> Receiver<Step> {
    let (tell, news): (Sender<Step>, _) = channel();
    thread::spawn(move || {
        if has_stage() {
            let _ = tell.send(Step::Done(Ok(0.0)));
            if !is_ready() && crate::outfit::has_rust() {
                note_aside(Some(String::new()));
                if let Err(error) = prepare(|name| note_aside(Some(name))) {
                    eprintln!("{error}");
                }
                note_aside(None);
            }
            return;
        }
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
    fn a_copied_program_does_not_look_old() {
        let place = |name: &str| std::env::temp_dir().join(format!("thrust-{name}-{}", std::process::id()));
        let (old, new) = (place("old"), place("new"));
        std::fs::write(&old, "program").unwrap();
        let file = std::fs::File::options().write(true).open(&old).unwrap();
        file.set_modified(std::time::UNIX_EPOCH).unwrap();
        drop(file);
        fresh_copy(&old, &new).unwrap();
        let made = new.metadata().unwrap().modified().unwrap();
        assert!(made.elapsed().unwrap_or_default() < Duration::from_secs(60));
        for path in [old, new] {
            std::fs::remove_file(path).unwrap();
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_build_left_by_a_closed_editor_is_waited_for() {
        let folder = std::env::temp_dir().join(format!("thrust-left-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut left = Command::new("ping");
        left.args(["-n", "3", "127.0.0.1"])
            .current_dir(&folder)
            .stdout(std::process::Stdio::null());
        let mut left = left.spawn().unwrap();
        thread::sleep(Duration::from_millis(500));
        assert!(clear(&folder, Duration::ZERO).is_err());
        clear(&folder, Duration::from_secs(20)).unwrap();
        assert!(!folder.exists());
        left.wait().unwrap();
    }

    #[test]
    fn a_copy_of_a_project_does_not_take_the_program_of_the_first_one() {
        let target = std::env::temp_dir().join(format!("thrust-claim-{}", std::process::id()));
        let prints = [
            "debug/build/hero/1/fingerprint",
            "debug/build/hero_stage/2/fingerprint",
            "debug/.fingerprint/hero-3",
            "linux/release/build/hero/4/fingerprint",
            "debug/build/heroine/5/fingerprint",
            "debug/.fingerprint/heroine-6",
        ];
        let make = || {
            for print in prints {
                std::fs::create_dir_all(target.join(print)).unwrap();
            }
        };
        let left = || prints.map(|print| target.join(print).is_dir());
        make();
        claim(&target, Path::new("one"), "hero").unwrap();
        assert_eq!(left(), [false, false, false, false, true, true]);
        make();
        claim(&target, Path::new("one"), "hero").unwrap();
        assert_eq!(left(), [true; 6]);
        assert!(is_owner(&target, Path::new("one"), "hero"));
        assert!(!is_owner(&target, Path::new("two"), "hero"));
        claim(&target, Path::new("two"), "hero").unwrap();
        assert_eq!(left(), [false, false, false, false, true, true]);
        std::fs::remove_dir_all(target).unwrap();
    }

    #[test]
    fn the_editor_finds_its_folder_around_the_program() {
        let root = std::env::temp_dir().join(format!("thrust-root-{}", std::process::id()));
        std::fs::create_dir_all(root.join("templates/base")).unwrap();
        std::fs::create_dir_all(root.join("crates/thrust-stage")).unwrap();
        std::fs::write(root.join("crates/thrust-stage/Cargo.toml"), "").unwrap();
        assert_eq!(root_around(&root.join("editor.exe")), Some(root.clone()));
        assert_eq!(
            root_around(&root.join("target/release/editor")),
            Some(root.clone())
        );
        assert_eq!(root_around(&root), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_program_beside_the_folders_finds_them_and_names_the_missing_one() {
        let place = std::env::temp_dir().join(format!("thrust-pack-{}", std::process::id()));
        let editor = place.join("ThrustEditor");
        std::fs::create_dir_all(editor.join("templates/base")).unwrap();
        std::fs::create_dir_all(editor.join("crates/thrust-stage")).unwrap();
        std::fs::write(editor.join("crates/thrust-stage/Cargo.toml"), "").unwrap();
        assert_eq!(root_around(&place.join("editor.exe")), Some(editor.clone()));
        assert!(whole(&editor).unwrap_err().message.contains("ThrustEngine"));
        std::fs::create_dir_all(place.join("ThrustEngine/crates")).unwrap();
        assert!(whole(&editor).is_ok());
        assert!(whole(&place).unwrap_err().message.contains("ThrustEditor"));
        std::fs::remove_dir_all(place).unwrap();
    }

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

    #[cfg(unix)]
    #[test]
    fn a_closed_folder_is_noticed() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("thrust-closed-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        assert!(is_open(&root.join("sdk")));
        assert_eq!(std::fs::read_dir(root.join("sdk")).unwrap().count(), 0);
        std::fs::set_permissions(&root, PermissionsExt::from_mode(0o555)).unwrap();
        assert!(!is_open(&root.join("other")));
        std::fs::set_permissions(&root, PermissionsExt::from_mode(0o755)).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }
}

use crate::home::write;
use crate::kit::{fetch, run, unpacked};
use crate::sdk;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock, PoisonError};
use thrust_core::{Error, Result};
use thrust_play_build::dotnet::{self, Dotnet};

const OLDEST: u32 = 90;
const RUST: &str = "1.97.1";
const HOST: &str = "x86_64-pc-windows-gnullvm";
const RUSTUP: [&str; 2] = [
    "https://static.rust-lang.org/rustup/archive/1.29.4/x86_64-pc-windows-gnu/rustup-init.exe",
    "3363f8d4543cb7fc4fccd01acfd3cab48d17d6c2243e4fd8e8cc82db71ad5def",
];
const COMPILER: [&str; 2] = [
    "https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-ucrt-x86_64.zip",
    "3a8a99a53ba23f48e8f9c41214e3170a97aeb1b0b7d9dd2eb4e2c514669a2797",
];
const FOREIGN: [&str; 4] = ["*/aarch64-*", "*/arm64ec-*", "*/armv7-*", "*/i686-*"];
const SHARP: [&str; 2] = [
    "https://builds.dotnet.microsoft.com/dotnet/Sdk/10.0.405/dotnet-sdk-10.0.405-win-x64.zip",
    "0f6f74b00a3a610520f722ae54ef00fdd5039df797eae23f42ed705a0d7d156759ca4aedbf888f5039d60d75e9a547e330e03e3f73a567a06c519fb09237c282",
];

static TURN: Mutex<()> = Mutex::new(());

fn failed(text: impl std::fmt::Display) -> Error {
    Error::new("editor.outfit", text)
}

fn place(name: &str) -> PathBuf {
    sdk::outfit().join(name)
}

fn note(name: &str) -> PathBuf {
    place(&format!("{name}.json"))
}

fn has(name: &str) -> bool {
    cfg!(windows) && note(name).is_file()
}

fn is_fitting() -> bool {
    cfg!(all(windows, target_arch = "x86_64"))
}

fn is_recent(about: &str) -> bool {
    let release = about.lines().find_map(|line| line.strip_prefix("release: 1."));
    let minor = release.and_then(|rest| rest.split('.').next()?.parse::<u32>().ok());
    minor.is_some_and(|minor| minor >= OLDEST)
}

fn has_linker(about: &str) -> bool {
    if about
        .lines()
        .any(|line| line.starts_with("host: ") && line.ends_with("-msvc"))
    {
        let Some(folder) = std::env::var_os("ProgramFiles(x86)") else {
            return false;
        };
        let finder = Path::new(&folder).join("Microsoft Visual Studio/Installer/vswhere.exe");
        let tools = "Microsoft.VisualStudio.Component.VC.Tools.x86.x64";
        let mut command = Command::new(finder);
        command.args(["-prerelease", "-products", "*", "-requires", tools]);
        let found = run(command.args(["-property", "installationPath"]));
        return found.is_ok_and(|found| !found.trim().is_empty());
    }
    ["gcc", "x86_64-w64-mingw32-clang"]
        .iter()
        .any(|name| run(Command::new(name).arg("--version")).is_ok())
}

fn is_equipped() -> bool {
    static KNOWN: OnceLock<bool> = OnceLock::new();
    *KNOWN.get_or_init(|| {
        let about = run(Command::new("rustc").arg("-vV"));
        let cargo = run(Command::new("cargo").arg("--version"));
        cargo.is_ok() && about.is_ok_and(|about| is_recent(&about) && has_linker(&about))
    })
}

fn emptied(name: &str) -> Result<PathBuf> {
    let folder = place(name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(failed)?;
    }
    std::fs::create_dir_all(&folder).map_err(failed)?;
    Ok(folder)
}

fn bring([address, digest]: [&str; 2], kind: &str, name: &str, strip: bool) -> Result<()> {
    let (folder, archive) = (emptied(name)?, place("parcel.zip"));
    let load = fetch(address, (kind, digest), &archive);
    let outcome = load.and_then(|()| unpacked(&archive, &folder, &FOREIGN, strip));
    let _ = std::fs::remove_file(&archive);
    outcome
}

fn done(name: &str, digest: &str) -> Result<()> {
    write(
        &note(name),
        format!("{}\n", json!({ "digest": digest })).as_bytes(),
    )
}

fn bring_rust() -> Result<()> {
    let (rustup, cargo) = (emptied("rustup")?, emptied("cargo")?);
    let program = place("rustup-init.exe");
    fetch(RUSTUP[0], ("sha256", RUSTUP[1]), &program)?;
    let mut command = Command::new(&program);
    command
        .args(["-y", "--no-modify-path", "--profile", "minimal"])
        .args(["--default-host", HOST, "--default-toolchain", RUST])
        .env("RUSTUP_INIT_SKIP_PATH_CHECK", "yes")
        .env("RUSTUP_HOME", rustup)
        .env("CARGO_HOME", cargo);
    let outcome = run(&mut command).map(|_| ());
    let _ = std::fs::remove_file(&program);
    outcome
}

pub fn has_rust() -> bool {
    has("rust") || is_equipped()
}

pub fn prepare(tell: &mut dyn FnMut(String)) -> Result<()> {
    if !is_fitting() || has("rust") {
        return Ok(());
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    if has("rust") || is_equipped() {
        return Ok(());
    }
    tell("C++, 190 MB".to_owned());
    bring(COMPILER, "sha256", "compiler", true)?;
    tell(format!("Rust {RUST}"));
    bring_rust()?;
    done("rust", COMPILER[1])
}

pub fn prepare_sharp(tell: &mut dyn FnMut(String)) -> Result<()> {
    if !is_fitting() || dotnet().is_some() {
        return Ok(());
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    if dotnet().is_some() {
        return Ok(());
    }
    tell(".NET, 304 MB".to_owned());
    bring(SHARP, "sha512", "dotnet", false)?;
    done("dotnet", SHARP[1])
}

pub fn dotnet() -> Option<Dotnet> {
    dotnet::find().or_else(|| has("dotnet").then(|| dotnet::at(place("dotnet")))?)
}

pub fn dress(command: &mut Command) -> &mut Command {
    if has("rust") {
        let own = [place("cargo").join("bin"), place("compiler").join("bin")];
        let usual = std::env::var_os("PATH").unwrap_or_default();
        let all = own.into_iter().chain(std::env::split_paths(&usual));
        if let Ok(path) = std::env::join_paths(all) {
            command.env("PATH", path);
        }
        command
            .env("RUSTUP_HOME", place("rustup"))
            .env("CARGO_HOME", place("cargo"));
    }
    if has("dotnet") && dotnet::find().is_none() {
        command.env("DOTNET_ROOT", place("dotnet"));
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_rust_is_not_enough() {
        assert!(is_recent("rustc 1.97.1\nhost: x\nrelease: 1.97.1\n"));
        assert!(is_recent("release: 1.90.0-beta.2"));
        assert!(!is_recent("release: 1.89.0"));
        assert!(!is_recent(""));
    }
}

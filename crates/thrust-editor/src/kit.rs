use crate::builder::quiet;
use crate::home::{read, write};
use crate::sdk;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use thrust_core::{Error, Result};
use thrust_play_build::dotnet;

struct Parcel {
    address: &'static str,
    digest: &'static str,
    megabytes: u32,
    unused: &'static [&'static str],
}

pub struct Kit {
    system: &'static str,
    triple: Option<&'static str>,
    parcel: Option<Parcel>,
}

const MINGW: Parcel = Parcel {
    address: "https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-ucrt-ubuntu-22.04-x86_64.tar.xz",
    digest: "7f4e94c4c3a22644d55d161c15c3c0cb4aae2373a83af87e460bb8c0af7058be",
    megabytes: 84,
    unused: &["*/aarch64-*", "*/arm64ec-*", "*/armv7-*", "*/i686-*"],
};

const RUNTIMES: &str = "https://builds.dotnet.microsoft.com/dotnet/release-metadata";
const RUNTIME_MEGABYTES: u32 = 37;

fn failed(text: impl std::fmt::Display) -> Error {
    Error::new("editor.kit", text)
}

fn run(command: &mut Command) -> Result<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = quiet(command)
        .output()
        .map_err(|error| failed(format!("{name}: {error}")))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let text = String::from_utf8_lossy(&output.stderr);
    Err(failed(format!(
        "{name}: {}",
        text.lines().last().unwrap_or_default()
    )))
}

fn load(address: &str) -> Command {
    let mut command = Command::new("curl");
    command
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--proto", "=https", address]);
    command
}

fn fetch(address: &str, (tool, digest): (&str, &str), to: &Path) -> Result<()> {
    run(load(address).arg("--output").arg(to))?;
    let sum = run(Command::new(tool).arg(to))?;
    if sum.split_whitespace().next() == Some(digest) {
        return Ok(());
    }
    Err(failed("the download is damaged"))
}

fn runtime_version() -> Option<String> {
    let runtime = dotnet::find()?.runtime()?;
    Some(runtime.file_name()?.to_str()?.to_owned())
}

fn runtime_file<'a>(releases: &'a Value, version: &str) -> Option<(&'a str, &'a str)> {
    let releases = releases.get("releases")?.as_array()?;
    let runtimes = releases.iter().filter_map(|release| release.get("runtime"));
    let own = |runtime: &&Value| runtime.get("version").and_then(Value::as_str) == Some(version);
    let files = runtimes
        .filter(own)
        .filter_map(|runtime| runtime.get("files")?.as_array());
    let word = |file: &'a Value, name: &str| file.get(name).and_then(Value::as_str);
    let file = files
        .flatten()
        .find(|file| word(file, "name") == Some("dotnet-runtime-win-x64.zip"))?;
    Some((word(file, "url")?, word(file, "hash")?))
}

fn hidden(root: &Path) -> Vec<String> {
    let place = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let home = place("USERPROFILE").or_else(|| place("HOME"));
    let editor = sdk::crates();
    let editor = editor.parent().and_then(Path::parent).map(Path::to_owned);
    let known = [
        (home, "home"),
        (place("RUSTUP_HOME"), "rust"),
        (place("CARGO_HOME"), "crates"),
        (editor, "engine"),
        (Some(root.to_owned()), "game"),
    ];
    let known = known.into_iter().filter_map(|(path, name)| Some((path?, name)));
    let known = known.filter(|(path, _)| path.components().count() > 1);
    known
        .map(|(path, name)| format!("--remap-path-prefix={}={name}", path.display()))
        .collect()
}

impl Kit {
    pub fn of(system: &'static str) -> Option<Self> {
        Self::between(std::env::consts::OS, std::env::consts::ARCH, system)
    }

    fn between(own: &str, processor: &str, system: &'static str) -> Option<Self> {
        let (triple, parcel) = match (own, processor, system) {
            ("linux", "x86_64", "windows") => (Some("x86_64-pc-windows-gnullvm"), Some(MINGW)),
            _ if own == system => (None, None),
            _ => return None,
        };
        Some(Self {
            system,
            triple,
            parcel,
        })
    }

    pub fn is_own(&self) -> bool {
        self.triple.is_none()
    }

    fn place(&self) -> PathBuf {
        sdk::exports().join(self.system)
    }

    fn tools(&self) -> PathBuf {
        self.place().join("tools")
    }

    fn note(&self) -> PathBuf {
        self.place().join("kit.json")
    }

    pub fn runtime(&self) -> Option<PathBuf> {
        let version = runtime_version().filter(|_| !self.is_own())?;
        Some(self.place().join("dotnet").join(version))
    }

    pub fn download(&self, sharp: bool) -> Option<u32> {
        let missing = sharp && self.runtime().is_some_and(|runtime| !runtime.is_dir());
        let runtime = missing.then_some(RUNTIME_MEGABYTES);
        match (self.tools_download(), runtime) {
            (None, None) => None,
            (tools, runtime) => Some(tools.unwrap_or(0) + runtime.unwrap_or(0)),
        }
    }

    fn install_runtime(&self) -> Result<()> {
        let version = runtime_version().ok_or_else(|| failed("the .NET SDK is not found"))?;
        let Some(place) = self.runtime().filter(|place| !place.is_dir()) else {
            return Ok(());
        };
        let channel = version.rsplit_once('.').map_or("", |(channel, _)| channel);
        let list = run(&mut load(&format!("{RUNTIMES}/{channel}/releases.json")))?;
        let list: Value = serde_json::from_str(&list).map_err(failed)?;
        let (address, digest) = runtime_file(&list, &version)
            .ok_or_else(|| failed(format!("no .NET {version} for {}", self.system)))?;
        let (fresh, archive) = (self.place().join("fresh"), self.place().join("runtime.zip"));
        if fresh.exists() {
            std::fs::remove_dir_all(&fresh).map_err(failed)?;
        }
        std::fs::create_dir_all(&fresh).map_err(failed)?;
        std::fs::create_dir_all(self.place().join("dotnet")).map_err(failed)?;
        let outcome = fetch(address, ("sha512sum", digest), &archive).and_then(|()| {
            run(Command::new("unzip")
                .arg("-q")
                .arg(&archive)
                .arg("-d")
                .arg(&fresh))
        });
        let _ = std::fs::remove_file(&archive);
        outcome?;
        std::fs::rename(&fresh, &place).map_err(failed)
    }

    fn tools_download(&self) -> Option<u32> {
        let parcel = self.parcel.as_ref()?;
        let known = read(&self.note()).ok();
        let known = known.as_ref().and_then(|note| note.get("digest")?.as_str());
        (known != Some(parcel.digest)).then_some(parcel.megabytes)
    }

    pub fn install(&self, sharp: bool, tell: &mut dyn FnMut(String)) -> Result<()> {
        if sharp && !self.is_own() {
            tell(".NET".to_owned());
            self.install_runtime()?;
        }
        if self.tools_download().is_none() {
            return Ok(());
        }
        if let Some(triple) = self.triple {
            tell(triple.to_owned());
            run(Command::new("rustup").args(["target", "add", triple]))?;
        }
        if let Some(parcel) = &self.parcel {
            tell(format!("{} MB", parcel.megabytes));
            self.unpack(parcel)?;
            let note = json!({ "digest": parcel.digest });
            write(&self.note(), format!("{note}\n").as_bytes())?;
        }
        Ok(())
    }

    fn unpack(&self, parcel: &Parcel) -> Result<()> {
        let (tools, archive) = (self.tools(), self.place().join("parcel"));
        if tools.exists() {
            std::fs::remove_dir_all(&tools).map_err(failed)?;
        }
        std::fs::create_dir_all(&tools).map_err(failed)?;
        let load = fetch(parcel.address, ("sha256sum", parcel.digest), &archive);
        let outcome = load.and_then(|()| {
            run(Command::new("tar")
                .args(parcel.unused.iter().map(|name| format!("--exclude={name}")))
                .args(["--strip-components=1", "-xJf"])
                .arg(&archive)
                .arg("-C")
                .arg(&tools))
        });
        let _ = std::fs::remove_file(&archive);
        outcome.map(|_| ())
    }

    pub fn command(&self, root: &Path, host: &str) -> Command {
        let mut arguments = vec!["--release", "--no-default-features", "--features", "shipping"];
        arguments.extend(["-p", host]);
        if let Some(triple) = self.triple {
            arguments.extend(["--target", triple]);
        }
        let mut command = sdk::cargo(root, &arguments);
        command.env("CARGO_TARGET_DIR", self.place().join("build"));
        let mut flags = hidden(root);
        if let Some(triple) = self.triple {
            let name = triple.replace('-', "_");
            let tool = |tool: &str| {
                self.tools()
                    .join("bin")
                    .join(format!("x86_64-w64-mingw32-{tool}"))
            };
            let cargo = format!("CARGO_TARGET_{}", name.to_uppercase());
            flags.push("-Ctarget-feature=+crt-static".into());
            flags.push("-Clink-arg=-Wno-unused-command-line-argument".into());
            command
                .env(format!("{cargo}_LINKER"), tool("clang"))
                .env(format!("CC_{name}"), tool("clang"))
                .env(format!("CXX_{name}"), tool("clang++"))
                .env(format!("AR_{name}"), tool("ar"))
                .env(format!("CXXSTDLIB_STATIC_{name}"), "1");
        }
        command.env("CARGO_ENCODED_RUSTFLAGS", flags.join("\u{1f}"));
        command
    }

    pub fn ending(&self) -> &'static str {
        if self.system == "windows" { ".exe" } else { "" }
    }

    pub fn program(&self, host: &str) -> PathBuf {
        let build = self.place().join("build");
        let folder = self.triple.map_or(build.clone(), |triple| build.join(triple));
        folder.join("release").join(format!("{host}{}", self.ending()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_exports_for_itself_without_a_download() {
        for own in ["windows", "linux", "macos"] {
            let kit = Kit::between(own, "x86_64", own).unwrap();
            assert!(kit.is_own());
            assert_eq!(kit.download(true), None);
            assert_eq!(kit.runtime(), None);
        }
    }

    #[test]
    fn the_runtime_has_the_version_of_the_sdk() {
        let file = |name: &str, url: &str| json!({ "name": name, "url": url, "hash": "abc" });
        let releases = json!({ "releases": [
            { "runtime": { "version": "10.0.10", "files": [file("dotnet-runtime-win-x64.zip", "new")] } },
            { "runtime": null },
            { "runtime": { "version": "10.0.9", "files": [
                file("dotnet-apphost-pack-win-x64.zip", "pack"),
                file("dotnet-runtime-win-x64.zip", "own"),
            ] } },
        ] });
        assert_eq!(runtime_file(&releases, "10.0.9"), Some(("own", "abc")));
        assert_eq!(runtime_file(&releases, "9.0.1"), None);
    }

    #[test]
    fn exports_hide_the_folders_of_the_pc() {
        let root = std::env::temp_dir().join("My Game");
        let command = Kit::between("linux", "x86_64", "windows")
            .unwrap()
            .command(&root, "game_stage");
        let flags = command
            .get_envs()
            .find(|(name, _)| *name == "CARGO_ENCODED_RUSTFLAGS");
        let flags = flags.and_then(|(_, value)| value?.to_str()).unwrap();
        let flags: Vec<_> = flags.split('\u{1f}').collect();
        assert!(flags.contains(&format!("--remap-path-prefix={}=game", root.display()).as_str()));
        assert!(flags.contains(&"-Ctarget-feature=+crt-static"));
    }

    #[test]
    fn linux_exports_for_windows_with_a_checked_download() {
        let kit = Kit::between("linux", "x86_64", "windows").unwrap();
        assert!(!kit.is_own());
        assert_eq!(kit.parcel.as_ref().unwrap().digest.len(), 64);
        let program = kit.program("game_stage");
        assert!(program.ends_with("windows/build/x86_64-pc-windows-gnullvm/release/game_stage.exe"));
        assert!(Kit::between("linux", "aarch64", "windows").is_none());
        assert!(Kit::between("windows", "x86_64", "linux").is_none());
        assert!(Kit::between("linux", "x86_64", "vr").is_none());
    }
}

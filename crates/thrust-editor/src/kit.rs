use crate::builder::quiet;
use crate::home::{read, write};
use crate::outfit;
use crate::sdk;
use crate::shim;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use thrust_core::{Error, Result};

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

const ZIG: Parcel = Parcel {
    address: "https://ziglang.org/download/0.17.1/zig-x86_64-windows-0.17.1.zip",
    digest: "b03f477a1943673e02aca0f570e8030dffd536ce1f45cbc4d3326ec31159562e",
    megabytes: 101,
    unused: &["*/doc/*", "*/lib/libc/include/*-windows-*", "*/lib/libc/mingw/*"],
};

const RUNTIMES: &str = "https://builds.dotnet.microsoft.com/dotnet/release-metadata";
const RUNTIME_MEGABYTES: u32 = 37;

fn failed(text: impl std::fmt::Display) -> Error {
    Error::new("editor.kit", text)
}

pub fn run(command: &mut Command) -> Result<String> {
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

fn system_tool(name: &str) -> PathBuf {
    let folder = std::env::var_os("SystemRoot").map(PathBuf::from);
    folder.map_or_else(|| name.into(), |folder| folder.join("System32").join(name))
}

fn has_sum(file: &Path, kind: &str, digest: &str) -> Result<bool> {
    let sum = if cfg!(windows) {
        let mut tool = Command::new(system_tool("certutil.exe"));
        run(tool.arg("-hashfile").arg(file).arg(kind.to_uppercase()))?
    } else {
        run(Command::new(format!("{kind}sum")).arg(file))?
    };
    Ok(sum
        .split_whitespace()
        .any(|word| word.eq_ignore_ascii_case(digest)))
}

pub fn unpacked(archive: &Path, to: &Path, unused: &[&str], strip: bool) -> Result<()> {
    let zipped = std::fs::File::open(archive).and_then(|mut file| {
        let mut start = [0; 2];
        std::io::Read::read_exact(&mut file, &mut start)?;
        Ok(start == *b"PK")
    });
    if zipped.map_err(failed)? && !cfg!(windows) {
        return run(Command::new("unzip").arg("-q").arg(archive).arg("-d").arg(to)).map(|_| ());
    }
    let tool = if cfg!(windows) {
        system_tool("tar.exe")
    } else {
        "tar".into()
    };
    let mut command = Command::new(tool);
    command.args(unused.iter().map(|name| format!("--exclude={name}")));
    command.args(strip.then_some("--strip-components=1"));
    run(command.arg("-xf").arg(archive).arg("-C").arg(to)).map(|_| ())
}

pub fn fetch(address: &str, (kind, digest): (&str, &str), to: &Path) -> Result<()> {
    run(load(address).arg("--output").arg(to))?;
    if has_sum(to, kind, digest)? {
        return Ok(());
    }
    Err(failed("the download is damaged"))
}

fn runtime_version() -> Option<String> {
    let runtime = outfit::dotnet()?.runtime()?;
    Some(runtime.file_name()?.to_str()?.to_owned())
}

fn runtime_file<'a>(releases: &'a Value, version: &str, system: &str) -> Option<(&'a str, &'a str)> {
    let releases = releases.get("releases")?.as_array()?;
    let runtimes = releases.iter().filter_map(|release| release.get("runtime"));
    let own = |runtime: &&Value| runtime.get("version").and_then(Value::as_str) == Some(version);
    let files = runtimes
        .filter(own)
        .filter_map(|runtime| runtime.get("files")?.as_array());
    let word = |file: &'a Value, name: &str| file.get(name).and_then(Value::as_str);
    let name = match system {
        "windows" => "dotnet-runtime-win-x64.zip",
        _ => "dotnet-runtime-linux-x64.tar.gz",
    };
    let file = files.flatten().find(|file| word(file, "name") == Some(name))?;
    Some((word(file, "url")?, word(file, "hash")?))
}

fn sound_names(root: &Path) -> Result<Vec<String>> {
    let mut command = Command::new("cargo");
    command
        .args(["metadata", "--format-version", "1"])
        .current_dir(root);
    let data: Value = serde_json::from_str(&run(&mut command)?).map_err(failed)?;
    let packages = data.get("packages").and_then(Value::as_array);
    let mut packages = packages.into_iter().flatten();
    let own = packages.find(|own| own.get("name").and_then(Value::as_str) == Some("alsa-sys"));
    let own = own.and_then(|own| own.get("manifest_path")?.as_str());
    let own = own.ok_or_else(|| failed("alsa-sys is not among the packages"))?;
    let text = std::fs::read_to_string(Path::new(own).with_file_name("src").join("generated.rs"));
    let text = text.map_err(failed)?;
    let calls = text.split("pub fn ").skip(1);
    let calls = calls.filter_map(|rest| rest.split_once('(').map(|(name, _)| name.trim().to_owned()));
    let mut names: Vec<_> = calls.filter(|name| name.starts_with("snd_")).collect();
    names.sort();
    names.dedup();
    Ok(names)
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
            ("windows", "x86_64", "linux") => (Some("x86_64-unknown-linux-gnu"), Some(ZIG)),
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

    pub fn builds(&self) -> PathBuf {
        self.place().join("build")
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
        let (address, digest) = runtime_file(&list, &version, self.system)
            .ok_or_else(|| failed(format!("no .NET {version} for {}", self.system)))?;
        let (fresh, archive) = (self.place().join("fresh"), self.place().join("runtime.zip"));
        if fresh.exists() {
            std::fs::remove_dir_all(&fresh).map_err(failed)?;
        }
        std::fs::create_dir_all(&fresh).map_err(failed)?;
        std::fs::create_dir_all(self.place().join("dotnet")).map_err(failed)?;
        let load = fetch(address, ("sha512", digest), &archive);
        let outcome = load.and_then(|()| unpacked(&archive, &fresh, &[], false));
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

    fn dress(&self, root: &Path) -> Result<()> {
        let (bin, libraries) = (self.tools().join("bin"), self.tools().join("own"));
        for folder in [&bin, &libraries] {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        let own = std::env::current_exe().map_err(failed)?;
        for tool in shim::TOOLS {
            std::fs::copy(&own, bin.join(format!("{tool}.exe"))).map_err(failed)?;
        }
        if libraries.join("libasound.so").is_file() {
            return Ok(());
        }
        let names = sound_names(root)?;
        let source = libraries.join("asound.c");
        let text: String = names
            .iter()
            .map(|name| format!("void {name}(void) {{}}\n"))
            .collect();
        write(&source, text.as_bytes())?;
        let mut command = Command::new(bin.join("thrust-cc.exe"));
        self.warm(&mut command);
        command
            .args(["-w", "-fno-builtin", "-shared", "-Wl,-soname,libasound.so.2"])
            .arg(&source)
            .arg("-o")
            .arg(libraries.join("libasound.so"));
        run(&mut command).map(|_| ())
    }

    fn warm(&self, command: &mut Command) {
        for name in ["ZIG_GLOBAL_CACHE_DIR", "ZIG_LOCAL_CACHE_DIR"] {
            command.env(name, self.place().join("cache"));
        }
    }

    pub fn install(&self, root: &Path, sharp: bool, tell: &mut dyn FnMut(String)) -> Result<()> {
        if sharp && !self.is_own() {
            tell(".NET".to_owned());
            self.install_runtime()?;
        }
        let ready = self.tools_download().is_none();
        if ready && self.system == "linux" && !self.is_own() {
            return self.dress(root);
        }
        if ready {
            return Ok(());
        }
        if let Some(triple) = self.triple {
            tell(triple.to_owned());
            run(Command::new("rustup").args(["target", "add", triple]))?;
        }
        if let Some(parcel) = &self.parcel {
            tell(format!("{} MB", parcel.megabytes));
            self.unpack(parcel)?;
            if self.system == "linux" {
                self.dress(root)?;
            }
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
        let load = fetch(parcel.address, ("sha256", parcel.digest), &archive);
        let outcome = load.and_then(|()| unpacked(&archive, &tools, parcel.unused, true));
        let _ = std::fs::remove_file(&archive);
        outcome
    }

    pub fn command(&self, root: &Path, host: &str, icon: Option<&Path>, vr: bool) -> Command {
        let features = if vr {
            "shipping,thrust-stage/vr"
        } else {
            "shipping"
        };
        let mut arguments = vec!["--release", "--no-default-features", "--features", features];
        arguments.extend(["-p", host]);
        if let Some(triple) = self.triple {
            arguments.extend(["--target", triple]);
        }
        let icon = icon.map(|icon| format!("-Clink-arg={}", icon.display()));
        if let Some(icon) = &icon {
            arguments.extend(["--", icon]);
        }
        let mut command = sdk::run(root, if icon.is_some() { "rustc" } else { "build" }, &arguments);
        command.env("CARGO_TARGET_DIR", self.builds());
        let mut flags = hidden(root);
        if self.system == "linux" && !self.is_own() {
            let tool = |tool: &str| self.tools().join("bin").join(format!("{tool}.exe"));
            let name = "x86_64_unknown_linux_gnu";
            let library = self.tools().join("own");
            let sound = "target.x86_64-unknown-linux-gnu.alsa";
            flags.push("-Clinker-features=-lld".into());
            self.warm(&mut command);
            command
                .arg("--config")
                .arg(format!("{sound}.rustc-link-lib=[\"asound\"]"))
                .arg("--config")
                .arg(format!(
                    "{sound}.rustc-link-search=[{:?}]",
                    library.display().to_string()
                ))
                .env(
                    "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER",
                    tool("thrust-link"),
                )
                .env(format!("CC_{name}"), tool("thrust-cc"))
                .env(format!("CXX_{name}"), tool("thrust-cxx"))
                .env(format!("AR_{name}"), tool("thrust-ar"))
                .env(format!("CXXSTDLIB_{name}"), "c++");
        } else if let Some(triple) = self.triple {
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
        let build = self.builds();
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
                file("dotnet-runtime-linux-x64.tar.gz", "linux"),
            ] } },
        ] });
        assert_eq!(runtime_file(&releases, "10.0.9", "windows"), Some(("own", "abc")));
        assert_eq!(runtime_file(&releases, "10.0.9", "linux"), Some(("linux", "abc")));
        assert_eq!(runtime_file(&releases, "9.0.1", "windows"), None);
    }

    #[test]
    fn exports_hide_the_folders_of_the_pc() {
        let root = std::env::temp_dir().join("My Game");
        let command =
            Kit::between("linux", "x86_64", "windows")
                .unwrap()
                .command(&root, "game_stage", None, false);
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
        let kit = Kit::between("windows", "x86_64", "linux").unwrap();
        let program = kit.program("game_stage");
        assert!(program.ends_with("linux/build/x86_64-unknown-linux-gnu/release/game_stage"));
        assert!(Kit::between("linux", "x86_64", "vr").is_none());
    }
}

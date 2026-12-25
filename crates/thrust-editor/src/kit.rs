use crate::builder::quiet;
use crate::home::{read, write};
use crate::sdk;
use serde_json::json;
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

    pub fn download(&self) -> Option<u32> {
        let parcel = self.parcel.as_ref()?;
        let known = read(&self.note()).ok();
        let known = known.as_ref().and_then(|note| note.get("digest")?.as_str());
        (known != Some(parcel.digest)).then_some(parcel.megabytes)
    }

    pub fn install(&self, tell: &mut dyn FnMut(String)) -> Result<()> {
        if self.download().is_none() {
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
        let load = run(Command::new("curl")
            .args(["--fail", "--silent", "--show-error", "--location"])
            .args(["--proto", "=https", "--output"])
            .arg(&archive)
            .arg(parcel.address));
        let outcome = load.and_then(|_| {
            let sum = run(Command::new("sha256sum").arg(&archive))?;
            if sum.split_whitespace().next() != Some(parcel.digest) {
                return Err(failed("the download is damaged"));
            }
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
        if let Some(triple) = self.triple {
            let name = triple.replace('-', "_");
            let tool = |tool: &str| {
                self.tools()
                    .join("bin")
                    .join(format!("x86_64-w64-mingw32-{tool}"))
            };
            let cargo = format!("CARGO_TARGET_{}", name.to_uppercase());
            command
                .env(format!("{cargo}_LINKER"), tool("clang"))
                .env(
                    format!("{cargo}_RUSTFLAGS"),
                    "-Ctarget-feature=+crt-static -Clink-arg=-Wno-unused-command-line-argument",
                )
                .env(format!("CC_{name}"), tool("clang"))
                .env(format!("CXX_{name}"), tool("clang++"))
                .env(format!("AR_{name}"), tool("ar"))
                .env(format!("CXXSTDLIB_STATIC_{name}"), "1");
        }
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
            assert_eq!(kit.download(), None);
        }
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

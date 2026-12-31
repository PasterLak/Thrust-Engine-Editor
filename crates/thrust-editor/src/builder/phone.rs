use super::{News, Shop, goods, place, quiet};
use crate::sdk;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use thrust_core::{Error, Fnv, Result};
use thrust_wire::text;

const LIST: &str = "files.txt";
const PACK: &str = "assets.pack";
const ICON: u32 = 256;
const TOLD: usize = 6;

struct Tools {
    bash: PathBuf,
    script: PathBuf,
}

fn failed(text: impl std::fmt::Display) -> Error {
    Error::new("editor.android", text)
}

fn bash() -> Option<PathBuf> {
    if !cfg!(windows) {
        return Some("bash".into());
    }
    let mut git = Command::new("git");
    let told = quiet(git.arg("--exec-path")).output().ok();
    let told = told.map(|told| PathBuf::from(String::from_utf8_lossy(&told.stdout).trim()));
    let near = told.and_then(|core| core.ancestors().nth(3).map(Path::to_owned));
    let usual = std::env::var_os("ProgramFiles").map(|folder| Path::new(&folder).join("Git"));
    let programs = [near, usual].into_iter().flatten();
    programs
        .map(|git| git.join("bin/bash.exe"))
        .find(|bash| bash.is_file())
}

fn has_kit() -> bool {
    let folder = |name: &str, rest: &str| std::env::var_os(name).map(|home| Path::new(&home).join(rest));
    let places = [
        folder("ANDROID_HOME", ""),
        folder("LOCALAPPDATA", "Android/Sdk"),
        folder("HOME", "Android/Sdk"),
        folder("HOME", "Library/Android/sdk"),
    ];
    let mut places = places.into_iter().flatten();
    places.any(|place| {
        ["build-tools", "platforms", "ndk"]
            .iter()
            .all(|part| place.join(part).is_dir())
    })
}

fn tools() -> Option<&'static Tools> {
    static KNOWN: OnceLock<Option<Tools>> = OnceLock::new();
    let find = || {
        let script = sdk::editor_root().with_file_name("ThrustEngine/tools/android.sh");
        let bash = bash().filter(|_| has_kit() && script.is_file())?;
        Some(Tools { bash, script })
    };
    KNOWN.get_or_init(find).as_ref()
}

pub fn is_possible() -> bool {
    tools().is_some()
}

fn identity(slug: &str) -> String {
    let letters = slug.to_lowercase();
    let letters = letters.chars().map(|sign| match sign {
        'a'..='z' | '0'..='9' => sign,
        _ => '_',
    });
    format!("dev.thrust.g_{}", letters.collect::<String>())
}

fn screen(settings: &Value) -> &'static str {
    match text(settings, "screen") {
        "landscape" => "landscape",
        "portrait" => "portrait",
        _ => "free",
    }
}

fn list(data: &Path, folder: &Path, lines: &mut Vec<String>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            list(data, &path, lines)?;
            continue;
        }
        let name = path
            .strip_prefix(data)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if name != PACK && name != LIST {
            let mark = Fnv::default().write(&std::fs::read(&path)?).finish();
            lines.push(format!("{mark:016x} {name}\n"));
        }
    }
    Ok(())
}

fn note_files(data: &Path) -> std::io::Result<()> {
    let mut lines = Vec::new();
    list(data, data, &mut lines)?;
    lines.sort_by(|one, two| one[16..].cmp(&two[16..]));
    std::fs::write(data.join(LIST), lines.concat())
}

fn troubles(told: &std::process::Output) -> String {
    let all = [&told.stdout, &told.stderr].map(|part| String::from_utf8_lossy(part).into_owned());
    let all = all.concat();
    let lines: Vec<_> = all.lines().filter(|line| !line.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(TOLD)..].join("\n")
}

impl Shop {
    fn sign(&self, wish: &goods::Wish, to: &Path) -> Option<PathBuf> {
        if wish.icon.is_empty() {
            return None;
        }
        let from = thrust_play::places::Places::of(&self.root).path("assets", &wish.icon);
        let place = to.join("icon.png");
        let saved = image::open(&from).and_then(|picture| {
            let picture = picture.resize_exact(ICON, ICON, image::imageops::FilterType::Lanczos3);
            picture.to_rgba8().save(&place)
        });
        if let Err(error) = &saved {
            let line = format!("warning: {}: {error}", from.display());
            let _ = self.news.send(News::Line(false, line));
        }
        saved.is_ok().then_some(place)
    }

    pub(super) fn phone(&self) -> Result<PathBuf> {
        let tools = tools().ok_or_else(|| failed("the Android SDK with its NDK, or Git, was not found"))?;
        if !sdk::is_loose(&self.root) {
            return Err(failed(
                "scripts in Rust or C# do not run on phones yet, only blocks and .thrust",
            ));
        }
        let player = sdk::ready_game(std::env::consts::EXE_SUFFIX);
        if !player.is_file() {
            return Err(failed(format!("{} is missing", player.display())));
        }
        let work = place::work(&self.root).join("phone");
        let data = work.join("data");
        let wrap = || Error::wrap::<std::io::Error>("editor.android", work.display().to_string());
        if data.is_dir() {
            std::fs::remove_dir_all(&data).map_err(wrap())?;
        }
        let place = place::base(&self.root, &self.name).join("android");
        std::fs::create_dir_all(&place).map_err(wrap())?;
        std::fs::create_dir_all(&data).map_err(wrap())?;
        self.gather(&data, true)?;
        let packer = work.join(format!("pack{}", std::env::consts::EXE_SUFFIX));
        std::fs::copy(&player, &packer).map_err(wrap())?;
        let _ = self
            .news
            .send(News::Line(false, String::from("preparing the files of the game")));
        let told = goods::pack(&packer, &self.root, &data, &["--phone"]);
        std::fs::remove_file(&packer).map_err(wrap())?;
        for line in told?.lines() {
            let _ = self.news.send(News::Line(false, format!("warning: {line}")));
        }
        note_files(&data).map_err(wrap())?;
        let settings = self.settings();
        let own = settings.get("export").cloned().unwrap_or(Value::Null);
        let package = place.join(format!("{}.apk", crate::project::game_file(&self.name)));
        let named = text(&own, "identity");
        let identity = if named.is_empty() {
            identity(&self.slug)
        } else {
            named.to_owned()
        };
        let version = text(&own, "version");
        let abi = std::env::var("ANDROID_ABI").unwrap_or_else(|_| "arm64".into());
        let real = |path: &Path| path.display().to_string().replace('\\', "/");
        let mut command = Command::new(&tools.bash);
        command
            .arg(real(&tools.script))
            .args(["build", "thrust-phone", "thrust_phone"])
            .args(["--project", &real(&sdk::editor_root())])
            .args(["--assets", &real(&data), "--output", &real(&package)])
            .args(["--abi", &abi, "--title", &self.name, "--identity", &identity])
            .args(["--screen", screen(&settings)])
            .args(["--version", if version.is_empty() { "1.0.0" } else { version }])
            .env("CARGO_TARGET_DIR", sdk::exports().join("android/build"));
        if let Some(icon) = self.sign(&goods::Wish::read(&settings), &work) {
            command.args(["--icon", &real(&icon)]);
        }
        let _ = self.news.send(News::Line(
            false,
            String::from("building the package for Android"),
        ));
        let told = quiet(&mut command).output().map_err(wrap())?;
        if told.status.success() {
            Ok(place)
        } else {
            Err(failed(troubles(&told)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_names_every_file_but_the_pack_and_changes_with_them() {
        let data = std::env::temp_dir().join(format!("thrust-list-{}", std::process::id()));
        std::fs::create_dir_all(data.join("assets/deep")).unwrap();
        for name in ["thrust.json", "assets/deep/a b.png", PACK] {
            std::fs::write(data.join(name), name).unwrap();
        }
        let read = || {
            note_files(&data).unwrap();
            std::fs::read_to_string(data.join(LIST)).unwrap()
        };
        let first = read();
        let names: Vec<_> = first.lines().map(|line| &line[17..]).collect();
        assert_eq!(names, ["assets/deep/a b.png", "thrust.json"]);
        assert_eq!(read(), first);
        std::fs::write(data.join("thrust.json"), "new").unwrap();
        assert_ne!(read(), first);
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn every_game_has_a_name_android_accepts() {
        assert_eq!(identity("hole_divers"), "dev.thrust.g_hole_divers");
        assert_eq!(identity("7 Игр"), "dev.thrust.g_7____");
    }
}

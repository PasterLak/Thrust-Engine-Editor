use crate::code::is_code;
use crate::home;
use crate::project::Project;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::SystemTime;

const TONGUES: [(&str, &str); 5] = [
    (".thrust", "ThrustScript"),
    (".rs", "Rust"),
    (".cs", "C#"),
    (".lua", "Lua"),
    (".blocks", "Blocks"),
];
pub const COVER: &str = ".thrust/cover.jpg";

pub fn keep_cover(root: &Path, [wide, high]: [u32; 2], rgba: Vec<u8>) {
    let place = root.join(COVER);
    thread::spawn(move || {
        let Some(picture) = image::RgbaImage::from_raw(wide, high, rgba) else {
            return;
        };
        let small = image::DynamicImage::from(picture)
            .resize_to_fill(480, 270, image::imageops::FilterType::Triangle)
            .into_rgb8();
        let mut bytes = std::io::Cursor::new(Vec::new());
        if small.write_to(&mut bytes, image::ImageFormat::Jpeg).is_ok() {
            let _ = home::write(&place, bytes.get_ref());
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Space,
    Flat,
    Headset,
    Code,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Self::Space => "kind.space",
            Self::Flat => "kind.flat",
            Self::Headset => "kind.headset",
            Self::Code => "kind.code",
        }
    }
}

pub struct Found {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    pub days: Option<u64>,
    pub tongues: Vec<&'static str>,
    pub cover: Option<PathBuf>,
}

fn changed(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

fn newest(root: &Path) -> Option<SystemTime> {
    let inside = ["scenes", "scripts", "materials"].into_iter().flat_map(|folder| {
        let files = std::fs::read_dir(root.join(folder));
        files.into_iter().flatten().flatten().map(|file| file.path())
    });
    let own = [root.join("thrust.json"), root.join("Cargo.toml")];
    own.into_iter()
        .chain(inside)
        .filter_map(|path| changed(&path))
        .max()
}

fn tongues(root: &Path) -> Vec<&'static str> {
    let files = thrust_play_build::folder::scripts(&root.join("scripts"));
    let names: Vec<_> = files
        .iter()
        .filter_map(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    let used = TONGUES
        .iter()
        .filter(|(end, _)| names.iter().any(|name| name.contains(end)));
    used.map(|(_, name)| *name).collect()
}

fn kind_of(root: &Path, settings: &Value) -> Kind {
    if settings.get("vr").and_then(Value::as_bool) == Some(true) {
        return Kind::Headset;
    }
    let scenes = std::fs::read_dir(root.join("scenes"));
    let scenes = scenes.into_iter().flatten().flatten().map(|file| file.path());
    let flat = |path: PathBuf| {
        let scene = home::read(&path).ok()?;
        let space = scene.get("world").and_then(|world| world.get("Space"));
        let flat = space.and_then(|space| space.get("flat")?.as_bool());
        Some(flat == Some(true))
    };
    let kinds: Vec<_> = scenes.filter_map(flat).collect();
    if !kinds.is_empty() && kinds.iter().all(|flat| *flat) {
        Kind::Flat
    } else {
        Kind::Space
    }
}

fn read(path: PathBuf) -> Option<Found> {
    let file = path.file_name().map(|name| name.to_string_lossy().into_owned());
    let file = file.unwrap_or_default();
    let days = newest(&path)
        .and_then(|time| SystemTime::now().duration_since(time).ok())
        .map(|age| age.as_secs() / 86_400);
    if !Project::is_here(&path) {
        return is_code(&path).then(|| Found {
            name: file,
            kind: Kind::Code,
            days,
            tongues: vec!["Rust"],
            cover: None,
            path,
        });
    }
    let settings = home::read(&path.join("thrust.json")).unwrap_or(Value::Null);
    let name = settings.get("name").and_then(Value::as_str);
    let cover = path.join(COVER);
    Some(Found {
        name: name.map_or(file, ToOwned::to_owned),
        kind: kind_of(&path, &settings),
        days,
        tongues: tongues(&path),
        cover: cover.is_file().then_some(cover),
        path,
    })
}

pub fn look(folder: PathBuf, recent: Vec<PathBuf>, hidden: Vec<PathBuf>) -> Receiver<Vec<Found>> {
    let (deliver, found) = channel();
    thread::spawn(move || {
        let known = recent.len();
        let mut paths = recent;
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        let rest = paths.split_off(known);
        let mut rest: Vec<_> = rest.into_iter().filter_map(read).collect();
        rest.sort_by_key(|found| found.days);
        let all = paths.into_iter().filter_map(read).chain(rest);
        let shown = all.filter(|found| !hidden.contains(&found.path));
        let _ = deliver.send(shown.collect());
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_tell_their_kind_and_languages() {
        let root = std::env::temp_dir().join(format!("thrust-shelf-{}", std::process::id()));
        let own = root.join("One");
        let put = |file: &str, text: &str| home::write(&own.join(file), text.as_bytes()).unwrap();
        put(
            "thrust.json",
            r#"{ "name": "First", "scene": "scenes/a.scene.json" }"#,
        );
        put(
            "scenes/a.scene.json",
            r#"{ "world": { "Space": { "flat": true } } }"#,
        );
        put("scripts/jump.lua", "");
        std::fs::create_dir_all(root.join("Other")).unwrap();
        let find = |hidden| look(root.clone(), Vec::new(), hidden).recv().unwrap();
        let found = find(Vec::new());
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].kind), ("First", Kind::Flat));
        assert_eq!((found[0].days, &found[0].tongues), (Some(0), &vec!["Lua"]));
        put("scenes/b.scene.json", r#"{ "world": {} }"#);
        assert_eq!(find(Vec::new())[0].kind, Kind::Space);
        put("thrust.json", r#"{ "vr": true }"#);
        assert_eq!(find(Vec::new())[0].kind, Kind::Headset);
        assert!(find(vec![own.clone()]).is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }
}

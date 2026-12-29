use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

pub const HOMES: [&str; 9] = [
    "assets",
    "checks",
    "materials",
    "minds",
    "prefabs",
    "rules",
    "scenes",
    "scripts",
    "shaders",
];
pub const SETTING: &str = "places";
const SETTINGS: &str = "thrust.json";
const SCENE_END: &str = ".scene.json";
const CLOSED: [&str; 7] = ["cache", "code", "dist", "dotnet", "renders", "saves", "target"];
const SILENT: [&str; 7] = [
    "AGENTS.md",
    "CLAUDE.md",
    "Cargo.lock",
    "Cargo.toml",
    "README.md",
    "packed.txt",
    SETTINGS,
];
const DEEPEST: usize = 12;
const LARGEST: u64 = 1 << 22;

type Stamp = (SystemTime, u64);
type Told = Mutex<HashMap<PathBuf, (Stamp, &'static str)>>;

static TOLD: LazyLock<Told> = LazyLock::new(Mutex::default);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub kind: &'static str,
    pub stamp: Stamp,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Census {
    pub files: Vec<Found>,
    pub folders: Vec<String>,
}

impl Census {
    pub fn of(&self, kind: &str) -> impl Iterator<Item = &Found> {
        self.files.iter().filter(move |file| file.kind == kind)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    pub root: PathBuf,
    homes: [String; HOMES.len()],
}

pub fn neat(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        let inner = matches!(out.components().next_back(), Some(Component::Normal(_)));
        match part {
            Component::CurDir => {}
            Component::ParentDir if inner => drop(out.pop()),
            part => out.push(part),
        }
    }
    out
}

fn plain(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn steps(path: &str) -> Vec<&str> {
    path.split('/').filter(|step| !step.is_empty()).collect()
}

fn between(from: &str, to: &str) -> String {
    let (from, to) = (steps(from), steps(to));
    let same = from
        .iter()
        .zip(&to)
        .take_while(|(one, other)| one == other)
        .count();
    let up = std::iter::repeat_n("..", from.len() - same);
    up.chain(to[same..].iter().copied()).collect::<Vec<_>>().join("/")
}

pub fn is_within(path: &str, folder: &str) -> bool {
    folder.is_empty()
        || path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

pub fn is_closed(name: &str) -> bool {
    name.starts_with('.') || CLOSED.iter().any(|own| own.eq_ignore_ascii_case(name))
}

fn told_by_content(file: &Path, stamp: Stamp) -> &'static str {
    let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((known, kind)) = told.get(file)
        && *known == stamp
    {
        return kind;
    }
    let kind = content(file, stamp.1);
    told.insert(file.to_owned(), (stamp, kind));
    kind
}

fn content(file: &Path, size: u64) -> &'static str {
    let text = if size > LARGEST {
        String::new()
    } else {
        std::fs::read_to_string(file).unwrap_or_default()
    };
    let near = text.contains("\"things\"") || text.contains("\"roughness\"");
    let Some(Value::Object(value)) = near.then(|| serde_json::from_str(&text).ok()).flatten() else {
        return "assets";
    };
    let has = |name: &str| value.contains_key(name);
    let things = value.get("things").and_then(Value::as_array);
    let whole = |thing: &Value| {
        let named = ["parts", "copy", "link"]
            .iter()
            .any(|name| thing.get(name).is_some());
        named && thing.get("id").is_some()
    };
    if things.is_some_and(|things| !things.is_empty() && things.iter().all(whole)) {
        "prefabs"
    } else if ["roughness", "metal", "color"].into_iter().all(has) {
        "materials"
    } else {
        "assets"
    }
}

fn is_script(end: &str) -> bool {
    ["rs", "cs", "blocks", "lua", "thrust"].contains(&end)
}

pub fn root_of(path: &Path) -> Option<&Path> {
    let mut above = path.ancestors().skip(1);
    above.find(|folder| folder.join(SETTINGS).is_file())
}

impl Places {
    pub fn of(root: &Path) -> Self {
        let text = std::fs::read_to_string(root.join(SETTINGS)).unwrap_or_default();
        let settings = serde_json::from_str(&text).unwrap_or_default();
        Self::with(root, &settings)
    }

    pub fn with(root: &Path, settings: &Value) -> Self {
        let own = |kind: &str| {
            let place = settings.get(SETTING)?.get(kind)?.as_str()?;
            let bad = |step: &str| matches!(step, "" | "." | "..") || step.contains([':', '\\']);
            (!place.split('/').any(bad)).then(|| place.to_owned())
        };
        Self {
            root: root.to_owned(),
            homes: HOMES.map(|kind| own(kind).unwrap_or_else(|| kind.to_owned())),
        }
    }

    pub fn setting(&self) -> Value {
        let moved = HOMES.iter().zip(&self.homes).filter(|(kind, home)| *kind != home);
        let moved: Map<_, _> = moved
            .map(|(kind, home)| ((*kind).to_owned(), json!(home)))
            .collect();
        Value::Object(moved)
    }

    pub fn short(&self, kind: &str) -> &str {
        let place = HOMES.iter().position(|own| *own == kind);
        place.map_or("", |place| self.homes[place].as_str())
    }

    pub fn home(&self, kind: &str) -> PathBuf {
        self.root.join(self.short(kind))
    }

    pub fn kind_of_home(&self, folder: &str) -> Option<&'static str> {
        let place = self.homes.iter().position(|home| home == folder)?;
        Some(HOMES[place])
    }

    pub fn room(&self, folder: &str) -> Option<&'static str> {
        let homes = self.homes.iter().zip(HOMES);
        let around = homes.filter(|(home, _)| is_within(folder, home));
        around.max_by_key(|(home, _)| home.len()).map(|(_, kind)| kind)
    }

    pub fn shifted(&self, old: &str, new: &str) -> Self {
        let homes = self.homes.clone().map(|home| {
            let rest = home.strip_prefix(old).filter(|_| is_within(&home, old));
            rest.map(|rest| format!("{new}{rest}")).unwrap_or(home)
        });
        Self {
            root: self.root.clone(),
            homes,
        }
    }

    pub fn within(&self, path: &Path) -> Option<String> {
        path.strip_prefix(&self.root).ok().map(plain)
    }

    pub fn id_at(&self, kind: &str, short: &str) -> String {
        between(self.short(kind), short)
    }

    pub fn id(&self, kind: &str, path: &Path) -> String {
        match self.within(path) {
            Some(short) => self.id_at(kind, &short),
            None => plain(Path::new(path.file_name().unwrap_or_default())),
        }
    }

    pub fn path(&self, kind: &str, id: &str) -> PathBuf {
        neat(&self.home(kind).join(id))
    }

    pub fn scene(&self, name: &str) -> PathBuf {
        self.path("scenes", &format!("{name}{SCENE_END}"))
    }

    pub fn light(&self, scene: &str) -> PathBuf {
        self.path("scenes", &format!("{scene}.light"))
    }

    pub fn scene_name(&self, path: &Path) -> String {
        let id = self.id("scenes", path);
        id.strip_suffix(SCENE_END).unwrap_or(&id).to_owned()
    }

    pub fn kind(&self, short: &str, file: &Path, stamp: Stamp) -> &'static str {
        let room = self.room(short);
        let name = short.rsplit('/').next().unwrap_or(short);
        let end = name.rsplit_once('.').map_or("", |(_, end)| end);
        match end {
            "json" if name.ends_with(SCENE_END) => "scenes",
            "json" if matches!(room, Some("prefabs" | "materials")) => room.unwrap_or_default(),
            "json" => told_by_content(file, stamp),
            "light" if room == Some("scenes") || file.with_extension("scene.json").is_file() => "",
            "mind" => "minds",
            "glsl" => "shaders",
            "rules" if room == Some("checks") => "checks",
            "rules" => "rules",
            end if is_script(end) => "scripts",
            _ => "assets",
        }
    }

    fn look(&self, folder: &Path, depth: usize, found: &mut Census) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || (depth == 0 && (is_closed(&name) || SILENT.contains(&&*name))) {
                continue;
            }
            let path = entry.path();
            let Ok(data) = entry.metadata() else { continue };
            let is_folder = data.is_dir() || (data.is_symlink() && path.is_dir());
            let Some(short) = self.within(&path) else { continue };
            if is_folder {
                let foreign = path.join("Cargo.toml").is_file() || path.join(SETTINGS).is_file();
                if !foreign {
                    found.folders.push(short);
                    if depth < DEEPEST {
                        self.look(&path, depth + 1, found);
                    }
                }
                continue;
            }
            let stamp = (data.modified().unwrap_or(UNIX_EPOCH), data.len());
            let kind = self.kind(&short, &path, stamp);
            found.files.push(Found { path, kind, stamp });
        }
    }

    pub fn census(&self) -> Census {
        let mut found = Census::default();
        self.look(&self.root, 0, &mut found);
        found.files.sort_by(|one, other| one.path.cmp(&other.path));
        found.folders.sort();
        found
    }

    pub fn files(&self, kind: &str) -> Vec<PathBuf> {
        self.census().of(kind).map(|file| file.path.clone()).collect()
    }
}

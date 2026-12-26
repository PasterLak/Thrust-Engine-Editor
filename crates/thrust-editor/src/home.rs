use crate::dock::Dock;
use crate::words::Language;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use thrust_core::{Error, Result};

const MOST_RECENT: usize = 12;

#[derive(Clone, PartialEq, Debug)]
pub struct Prefs {
    pub fly: f32,
    pub snap: bool,
    pub steps: [f32; 3],
    pub grid: bool,
    pub scale: f32,
    pub theme: String,
    pub accent: String,
    pub autosave: bool,
    pub code: String,
    pub letters: f32,
    pub blender: bool,
    pub hints: bool,
    pub runtime: String,
}

impl Prefs {
    fn read(saved: &Value) -> Self {
        let number = |name: &str, usual: f32| {
            let found = saved.get(name).and_then(Value::as_f64);
            found.map_or(usual, |value| value as f32)
        };
        let on = |name: &str, usual: bool| saved.get(name).and_then(Value::as_bool).unwrap_or(usual);
        let word = |name: &str, usual: &str| {
            let found = saved.get(name).and_then(Value::as_str);
            found.unwrap_or(usual).to_owned()
        };
        Self {
            fly: number("fly", 7.0),
            snap: on("snap", false),
            steps: thrust_wire::numbers::<3>(saved.get("steps")).unwrap_or([0.5, 15.0, 0.25]),
            grid: on("grid", true),
            scale: number("scale", 1.0).clamp(0.5, 3.0),
            theme: word("theme", "dark"),
            accent: word("accent", "orange"),
            autosave: on("autosave", true),
            code: thrust_wire::text(saved, "code").to_owned(),
            runtime: thrust_wire::text(saved, "runtime").to_owned(),
            letters: number("letters", 13.0).clamp(9.0, 28.0),
            blender: on("blender", true),
            hints: on("hints", true),
        }
    }

    fn show(&self) -> Value {
        json!({
            "fly": self.fly, "snap": self.snap, "steps": self.steps, "grid": self.grid,
            "scale": self.scale, "theme": self.theme, "accent": self.accent, "autosave": self.autosave, "code": self.code, "letters": self.letters,
            "blender": self.blender, "hints": self.hints, "runtime": self.runtime,
        })
    }
}

pub struct Home {
    file: PathBuf,
    pub projects: PathBuf,
    pub recent: Vec<PathBuf>,
    pub hidden: Vec<PathBuf>,
    pub language: Language,
    pub code: Map<String, Value>,
    pub views: Map<String, Value>,
    pub library: PathBuf,
    pub dock: Dock,
    pub prefs: Prefs,
}

fn user_folder() -> PathBuf {
    let names = ["USERPROFILE", "HOME"].iter();
    names
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .next()
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let wrap = || Error::wrap::<std::io::Error>("editor.write", path.display());
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(wrap())?;
    }
    let draft = path.with_extension("draft");
    std::fs::write(&draft, bytes).map_err(wrap())?;
    std::fs::rename(&draft, path).map_err(wrap())
}

pub fn read(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path).map_err(Error::wrap("editor.read", path.display()))?;
    serde_json::from_str(&text).map_err(Error::wrap("editor.read", path.display()))
}

impl Home {
    pub fn load() -> Self {
        let folder = std::env::var_os("THRUST_EDITOR_HOME")
            .map_or_else(|| user_folder().join(".thrust"), PathBuf::from);
        let file = folder.join("editor.json");
        let saved = read(&file).unwrap_or(Value::Null);
        let path = |value: &Value| value.as_str().map(PathBuf::from);
        let recent = saved.get("recent").and_then(Value::as_array);
        let hidden = saved.get("hidden").and_then(Value::as_array);
        Self {
            projects: saved
                .get("projects")
                .and_then(path)
                .unwrap_or_else(|| user_folder().join("ThrustProjects")),
            recent: recent.into_iter().flatten().filter_map(path).collect(),
            hidden: hidden.into_iter().flatten().filter_map(path).collect(),
            language: Language::by_tag(thrust_wire::text(&saved, "words")),
            code: saved
                .get("code")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            views: saved
                .get("views")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            library: saved.get("library").and_then(path).unwrap_or_else(|| {
                let own = Path::new(env!("CARGO_MANIFEST_DIR"));
                own.ancestors().nth(3).unwrap_or(own).join("AssetLibrary")
            }),
            prefs: Prefs::read(saved.get("prefs").unwrap_or(&Value::Null)),
            dock: Dock::read(saved.get("dock")),
            file,
        }
    }

    pub fn save(&self) -> Result<()> {
        let value = json!({ "projects": self.projects, "recent": self.recent, "hidden": self.hidden, "words": self.language.tag(), "code": self.code, "views": self.views, "library": self.library, "dock": self.dock.save(), "prefs": self.prefs.show() });
        write(&self.file, format!("{value:#}\n").as_bytes())
    }

    pub fn hide(&mut self, root: PathBuf) {
        self.recent.retain(|known| *known != root);
        self.hidden.push(root);
        if let Err(error) = self.save() {
            eprintln!("{error}");
        }
    }

    pub fn remember(&mut self, root: &Path) -> Result<()> {
        self.hidden.retain(|known| known != root);
        self.recent.retain(|known| known != root);
        self.recent.insert(0, root.to_owned());
        self.recent.truncate(MOST_RECENT);
        self.save()
    }
}

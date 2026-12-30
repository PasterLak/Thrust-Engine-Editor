use crate::home::{read, write_through};
use crate::sdk::editor_root;
use crate::tongue::Tongue;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use thrust_core::{Error, Fnv, Result};
use thrust_play::places::Places;
use thrust_play_build::folder::{all, repeated};

pub const DAMAGED: &str = "settings.damaged";
const FILES: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        include_str!("../../../templates/base/workspace.toml"),
    ),
    (".gitignore", include_str!("../../../templates/base/gitignore")),
    (
        ".cargo/config.toml",
        include_str!("../../../templates/base/config.toml"),
    ),
    (
        "code/game/Cargo.toml",
        include_str!("../../../templates/base/game.toml"),
    ),
    (
        "code/game/build.rs",
        include_str!("../../../templates/base/game_build.rs"),
    ),
    (
        "code/game/src/lib.rs",
        include_str!("../../../templates/base/game_lib.rs"),
    ),
    (
        "code/host/Cargo.toml",
        include_str!("../../../templates/base/host.toml"),
    ),
    (
        "code/host/src/main.rs",
        include_str!("../../../templates/base/host_main.rs"),
    ),
];
const EMPTY_SCENE: &str = include_str!("../../../templates/empty/scenes/main.scene.json");
pub const RECIPES: [&str; 5] = ["part", "mover", "trigger", "spawner", "door"];
pub const SHADERS: [&str; 5] = ["plain", "lava", "shield", "marble", "rust"];
pub const DRAWN: [&str; 4] = ["nodes", "wall", "magma", "hologram"];
pub const SCENE_END: &str = ".scene.json";

pub const PREFABS: &str = "prefabs/";

const FORMAT: u64 = 1;

pub struct Project {
    pub root: PathBuf,
    pub name: String,
    pub slug: String,
    pub scene: PathBuf,
    pub settings: Value,
    known: Value,
    pub places: Places,
}

pub fn slug_of(name: &str) -> String {
    let plain: String = name
        .to_lowercase()
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                '_'
            }
        })
        .collect();
    let words: Vec<_> = plain.split('_').filter(|word| !word.is_empty()).collect();
    let hash = Fnv::default().write(name.as_bytes()).finish() as u32;
    let slug = words.join("_");
    if slug.starts_with(|letter: char| letter.is_ascii_alphabetic()) && name.is_ascii() {
        slug
    } else {
        format!("game_{hash:08x}")
    }
}

pub fn valid_name(name: &str) -> bool {
    let bad = |letter: char| letter.is_control() || "<>:\"/\\|?*".contains(letter);
    !name.is_empty() && name.len() < 80 && !name.contains(bad) && !name.ends_with(['.', ' '])
}

pub fn game_file(name: &str) -> String {
    let bad = |letter: char| letter.is_control() || "<>:\"/\\|?*".contains(letter);
    let plain: String = name
        .chars()
        .map(|letter| if bad(letter) { '_' } else { letter })
        .take(60)
        .collect();
    let plain = plain.trim_start().trim_end_matches(['.', ' ']);
    let first = plain
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_lowercase();
    let port = first.strip_prefix("com").or(first.strip_prefix("lpt"));
    let port = port.is_some_and(|rest| rest.len() == 1 && rest.bytes().all(|sign| sign.is_ascii_digit()));
    if plain.is_empty() || port || ["con", "prn", "aux", "nul"].contains(&first.as_str()) {
        return format!("Game {plain}").trim_end().to_owned();
    }
    plain.to_owned()
}

fn crates_text() -> String {
    crate::sdk::crates().to_string_lossy().replace('\\', "/")
}

pub fn scene_name(path: &Path) -> String {
    let home = thrust_play::copies::home_of(path).unwrap_or(Path::new(""));
    Places::of(home).scene_name(path)
}

pub fn material_files(root: &Path) -> BTreeMap<String, PathBuf> {
    let places = Places::of(root);
    let (home, files) = (places.home("materials"), places.files("materials"));
    let (first, rest): (Vec<_>, Vec<_>) = files.into_iter().partition(|path| path.starts_with(&home));
    let mut found = BTreeMap::new();
    for path in first.into_iter().chain(rest) {
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        found.entry(name).or_insert(path);
    }
    found
}

pub fn material_path(root: &Path, name: &str) -> PathBuf {
    let plain = Places::of(root).home("materials").join(format!("{name}.json"));
    if plain.is_file() {
        return plain;
    }
    material_files(root).remove(name).unwrap_or(plain)
}

pub fn read_materials(root: &Path) -> (Vec<(String, Value)>, Vec<String>) {
    let (mut found, mut broken) = (Vec::new(), Vec::new());
    for (name, path) in material_files(root) {
        match read(&path) {
            Ok(value) => found.push((name, value)),
            Err(_) => broken.push(name),
        }
    }
    (found, broken)
}

pub fn file_name(name: &str) -> String {
    let letters = name.trim().chars().map(|letter| {
        if letter.is_alphanumeric() || letter == '-' {
            letter
        } else {
            '_'
        }
    });
    letters.take(60).collect()
}

pub fn templates() -> PathBuf {
    editor_root().join("templates")
}

fn template_of(name: &str) -> PathBuf {
    let own = templates().join(name);
    if own.is_dir() {
        own
    } else {
        editor_root().join("tests/templates").join(name)
    }
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn lock(root: &Path) -> Result<()> {
    let lock = std::fs::read(editor_root().join("Cargo.lock"));
    write_through(
        &root.join("Cargo.lock"),
        &lock.map_err(Error::wrap("editor.lock", "Cargo.lock"))?,
    )
}

impl Project {
    pub fn create(folder: &Path, name: &str, template: &str) -> Result<Self> {
        Self::create_with(folder, name, template, &Value::Null)
    }

    pub fn create_with(folder: &Path, name: &str, template: &str, wanted: &Value) -> Result<Self> {
        let name = name.trim();
        if !valid_name(name) {
            return Err(Error::new(
                "editor.name",
                format!("{name:?} cannot be a folder name"),
            ));
        }
        let root = folder.join(name);
        let taken = std::fs::read_dir(&root).is_ok_and(|mut files| files.next().is_some());
        if taken {
            return Err(Error::new(
                "editor.exists",
                format!("{} is not empty", root.display()),
            ));
        }
        crate::sdk::ensure()?;
        let slug = slug_of(name);
        let place = crates_text();
        for (path, text) in FILES {
            let text = text.replace("@CRATES@", &place).replace("@SLUG@", &slug);
            write_through(&root.join(path), text.as_bytes())?;
        }
        lock(&root)?;
        let failed = || Error::wrap("editor.template", template);
        if matches!(template, "sharp" | "lua") {
            for folder in ["assets", "scenes"] {
                copy(&template_of("start").join(folder), &root.join(folder)).map_err(failed())?;
            }
        }
        copy(&template_of(template), &root).map_err(failed())?;
        for folder in ["assets", "materials", "prefabs", "scripts"] {
            std::fs::create_dir_all(root.join(folder)).map_err(Error::wrap("editor.write", folder))?;
        }
        let title = "scenes/title.scene.json";
        let first = if root.join(title).is_file() {
            title
        } else {
            "scenes/main.scene.json"
        };
        let mut settings = json!({
            "format": FORMAT, "name": name, "slug": slug, "scene": first,
            "window": [1280, 720], "vsync": true, "quality": "high",
        });
        if matches!(template, "vr" | "bare") {
            settings["vr"] = true.into();
        }
        for (name, value) in wanted.as_object().into_iter().flatten() {
            settings[name] = value.clone();
        }
        let cover = templates().join("covers").join(format!("{template}.jpg"));
        if cover.is_file() {
            let own = root.join(crate::start::COVER);
            write_through(&own, &std::fs::read(cover).map_err(failed())?)?;
        }
        write_through(&root.join("thrust.json"), format!("{settings:#}\n").as_bytes())?;
        crate::agents::setup::prepare(&root)?;
        Self::open(&root)
    }

    fn adopt(root: &Path, slug: &str) -> Result<()> {
        crate::sdk::ensure()?;
        for (name, text) in FILES.iter().filter(|(name, _)| !root.join(name).exists()) {
            let text = text.replace("@CRATES@", &crates_text()).replace("@SLUG@", slug);
            write_through(&root.join(name), text.as_bytes())?;
        }
        let path = root.join("Cargo.toml");
        let text = std::fs::read_to_string(&path).map_err(Error::wrap("editor.project", path.display()))?;
        let place = crates_text();
        let lines = text.lines().map(|line| {
            let name = line.split(" = ").next().unwrap_or_default();
            if ["thrust-play", "thrust-play-build", "thrust-stage"].contains(&name) && line.contains("path =")
            {
                format!("{name} = {{ path = \"{place}/{name}\" }}")
            } else {
                line.to_owned()
            }
        });
        let next = lines.collect::<Vec<_>>().join("\n") + "\n";
        if next == text.replace("\r\n", "\n") {
            return Ok(());
        }
        write_through(&path, next.as_bytes())
    }

    pub fn open(root: &Path) -> Result<Self> {
        let settings = read(&root.join("thrust.json"))?;
        let format = settings.get("format").and_then(Value::as_u64).unwrap_or(1);
        if format > FORMAT {
            let text = "this project was made with a newer editor, please update";
            return Err(Error::new("editor.newer", text));
        }
        let field = |name: &str| {
            let value = settings.get(name).and_then(Value::as_str).map(str::to_owned);
            value.ok_or_else(|| Error::new("editor.project", format!("thrust.json has no {name}")))
        };
        let (name, slug, scene) = (field("name")?, field("slug")?, root.join(field("scene")?));
        Self::adopt(root, &slug)?;
        let _ = crate::agents::setup::renew(root);
        if !root.join("Cargo.lock").exists() {
            lock(root)?;
        }
        Ok(Self {
            places: Places::with(root, &settings),
            root: root.to_owned(),
            name,
            slug,
            scene,
            known: settings.clone(),
            settings,
        })
    }

    pub fn scene_path(&self, name: &str) -> PathBuf {
        match name.strip_prefix(PREFABS) {
            Some(prefab) => self.places.path("prefabs", &format!("{prefab}.json")),
            None => self.places.scene(name),
        }
    }

    pub fn scene_name(&self) -> String {
        self.places.scene_name(&self.scene)
    }

    pub fn learn(&mut self, settings: Value) {
        self.settings = settings;
        self.places = Places::with(&self.root, &self.settings);
    }

    pub fn accept(&mut self, settings: Value) {
        self.known.clone_from(&settings);
        self.learn(settings);
    }

    pub fn settings_file(&self) -> PathBuf {
        self.root.join("thrust.json")
    }

    pub fn settings_with(&self, wanted: &Value) -> Result<Value> {
        let path = self.settings_file();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(wanted.clone()),
            Err(error) => return Err(Error::wrap(DAMAGED, path.display())(error)),
        };
        let mut found: Value = serde_json::from_str(&text).map_err(Error::wrap(DAMAGED, path.display()))?;
        let (Some(own), Some(known), Some(wanted)) =
            (found.as_object_mut(), self.known.as_object(), wanted.as_object())
        else {
            return Err(Error::new(DAMAGED, path.display().to_string()));
        };
        if !own.contains_key("name") {
            return Err(Error::new(DAMAGED, path.display().to_string()));
        }
        let is_new = |name: &str| match (known.get(name), wanted.get(name)) {
            (Some(old), Some(new)) => !crate::saver::same(old, new),
            (old, new) => old.is_some() != new.is_some(),
        };
        for name in known.keys().chain(wanted.keys()).filter(|name| is_new(name)) {
            match wanted.get(name) {
                Some(value) => drop(own.insert(name.clone(), value.clone())),
                None => drop(own.remove(name)),
            }
        }
        Ok(found)
    }

    pub fn save_settings(&mut self) -> Result<()> {
        let whole = self.settings_with(&self.settings)?;
        write_through(&self.settings_file(), format!("{whole:#}\n").as_bytes())?;
        self.accept(whole);
        Ok(())
    }

    pub fn add_scene(&self, name: &str, from: Option<&Path>) -> Result<String> {
        let (folder, name) = name
            .rsplit_once('/')
            .map_or(("", name), |(folder, name)| (folder, name));
        let name = crate::work::inside(folder, &file_name(name));
        let path = self.scene_path(&name);
        if path.exists() {
            return Err(Error::new("editor.exists", format!("{} exists", path.display())));
        }
        let text = match from {
            Some(from) => std::fs::read(from).map_err(Error::wrap("editor.scene", from.display()))?,
            None => EMPTY_SCENE.as_bytes().to_vec(),
        };
        write_through(&path, &text)?;
        let light = self.light_path(&name);
        match from.map(|from| self.light_path(&self.places.scene_name(from))) {
            Some(old) if old.is_file() => drop(std::fs::copy(old, light)),
            _ => drop(std::fs::remove_file(light)),
        }
        Ok(name)
    }

    pub fn light_path(&self, scene: &str) -> PathBuf {
        self.places.light(scene)
    }

    pub fn is_here(root: &Path) -> bool {
        root.join("thrust.json").is_file()
    }

    pub fn add_script(
        &self,
        folder: &str,
        name: &str,
        recipe: &str,
        tongue: Tongue,
    ) -> Result<(PathBuf, String)> {
        let module = slug_of(name);
        let kind: String = module
            .split('_')
            .map(|word| {
                let mut letters = word.chars();
                let first = letters.next().map(|letter| letter.to_ascii_uppercase());
                first.into_iter().chain(letters).collect::<String>()
            })
            .collect();
        let path = self.root.join(folder).join(match tongue {
            Tongue::Sharp => format!("{kind}.cs"),
            _ => format!("{module}.{}", tongue.end()),
        });
        if path.exists() {
            return Err(Error::new("editor.exists", format!("{} exists", path.display())));
        }
        let mut known = all(&self.root);
        known.push(path.clone());
        if let Some((_, text)) = repeated(known.iter().map(PathBuf::as_path)) {
            return Err(Error::new("editor.exists", text));
        }
        let source = templates()
            .join("scripts")
            .join(format!("{recipe}.{}", tongue.end()));
        let text = std::fs::read_to_string(source).map_err(Error::wrap("editor.template", recipe))?;
        write_through(&path, text.replace("@KIND@", &kind).as_bytes())?;
        Ok((path, kind))
    }

    pub fn add_text(&self, folder: &str, tongue: Tongue, name: &str) -> Result<PathBuf> {
        let folder = self.root.join(folder);
        let path = folder.join(format!("{name}.{}", tongue.end()));
        if path.exists() {
            return Err(Error::new("editor.exists", format!("{} exists", path.display())));
        }
        let first = templates()
            .join(tongue.folder())
            .join(format!("first.{}", tongue.end()));
        let mut text = std::fs::read_to_string(first).map_err(Error::wrap("editor.template", name))?;
        if tongue == Tongue::Minds {
            text = text.replacen("mind guard", &format!("mind {name}"), 1);
        }
        std::fs::create_dir_all(&folder).map_err(Error::wrap("editor.write", name))?;
        write_through(&path, text.as_bytes())?;
        Ok(path)
    }

    pub fn add_check(&self, folder: &str, name: &str) -> Result<PathBuf> {
        let folder = self.root.join(folder);
        let path = folder.join(format!("{name}.rules"));
        if path.exists() {
            return Err(Error::new("editor.exists", format!("{} exists", path.display())));
        }
        let text = std::fs::read(templates().join("checks/first.rules"))
            .map_err(Error::wrap("editor.template", name))?;
        std::fs::create_dir_all(&folder).map_err(Error::wrap("editor.write", name))?;
        write_through(&path, &text)?;
        Ok(path)
    }

    pub fn add_shader(&self, folder: &str, name: &str, recipe: &str) -> Result<PathBuf> {
        let folder = self.root.join(folder);
        let path = folder.join(format!("{name}.glsl"));
        if path.exists() {
            return Err(Error::new("editor.exists", format!("{} exists", path.display())));
        }
        let text = if crate::shades::is_recipe(recipe) {
            crate::shades::painted(&crate::shades::start(recipe)).into_bytes()
        } else {
            let source = templates().join("shaders").join(format!("{recipe}.glsl"));
            std::fs::read(source).map_err(Error::wrap("editor.template", recipe))?
        };
        std::fs::create_dir_all(&folder).map_err(Error::wrap("editor.write", name))?;
        write_through(&path, &text)?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_become_safe_crate_names() {
        assert_eq!(slug_of("My Game 2"), "my_game_2");
        assert!(slug_of("Мост").starts_with("game_"));
        assert_ne!(slug_of("Мост"), slug_of("Лес"));
        assert!(slug_of("2048").starts_with("game_"));
        assert!(!valid_name("../up") && !valid_name("") && valid_name("Мост"));
    }

    #[test]
    fn a_game_of_any_name_can_be_exported() {
        let names = ["My Game", "A/B: \"2\"?", "End. ", "...", "con", "Com1.x", "Мост"];
        let files = [
            "My Game",
            "A_B_ _2__",
            "End",
            "Game",
            "Game con",
            "Game Com1.x",
            "Мост",
        ];
        assert_eq!(names.map(game_file), files);
    }

    #[test]
    fn settings_changed_by_hand_are_never_written_over() {
        let root = std::env::temp_dir().join(format!("thrust-settings-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let known = json!({ "name": "A", "vsync": true, "folders": {}, "size": 0.1 });
        let mut project = Project {
            root: root.clone(),
            name: "A".into(),
            slug: "a".into(),
            scene: root.join("a.scene.json"),
            places: Places::with(&root, &known),
            settings: known.clone(),
            known,
        };
        let file = project.settings_file();
        project.settings["vsync"] = false.into();
        for damaged in ["{ \"name\": \"A\", ", "[]", "{}"] {
            std::fs::write(&file, damaged).unwrap();
            assert_eq!(project.save_settings().unwrap_err().code, DAMAGED);
            assert_eq!(std::fs::read_to_string(&file).unwrap(), damaged);
        }
        let hand = json!({ "name": "B", "vsync": true, "size": 0.1, "light": "rays" });
        std::fs::write(&file, hand.to_string()).unwrap();
        project.save_settings().unwrap();
        let want = json!({ "name": "B", "vsync": false, "size": 0.1, "light": "rays" });
        assert_eq!((read(&file).unwrap(), &project.settings), (want.clone(), &want));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_copied_scene_takes_its_light_and_a_new_one_has_none() {
        let root = std::env::temp_dir().join(format!("thrust-lights-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let project = Project::create(&root, "Lights", "empty").unwrap();
        project.add_scene("a", None).unwrap();
        std::fs::write(project.light_path("a"), "light").unwrap();
        std::fs::write(project.light_path("c"), "old").unwrap();
        project.add_scene("b", Some(&project.scene_path("a"))).unwrap();
        project.add_scene("c", None).unwrap();
        let has = ["a", "b", "c"].map(|name| project.light_path(name).is_file());
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(has, [true, true, false]);
    }
}

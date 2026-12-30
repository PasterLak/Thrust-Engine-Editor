use crate::palette::{is_film, is_foreign_film, is_model, is_picture, is_scan, is_sky, is_sound};
use crate::tiled::{Chart, is_map};
use crate::wavefront::is_wavefront;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use thrust_core::{Error, Result};

#[derive(Clone, PartialEq, Debug)]
pub enum Cargo {
    Model(String),
    Texture(String),
    Sound(String),
    Sky(String),
    Scan(String),
    Film(String),
    Mind(PathBuf),
    Prefab(PathBuf),
    Set(String),
    Material(String),
    Folder(String),
    Part(String),
    Limb(u32, String),
    Library(usize),
    Scene(String),
    Thing(u32),
    Wire(u32, usize),
    Color([f32; 3]),
    Files(Vec<PathBuf>),
    Chart(String, std::sync::Arc<Chart>),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Aim {
    Spot(Option<[f32; 3]>),
    Thing(u32),
    Drop(u32, Option<[f32; 3]>),
    Field(String, String),
    Nowhere,
}

pub struct Item {
    pub name: String,
    pub texture: bool,
    pub preview: PathBuf,
    source: PathBuf,
}

type Brought = (Cargo, Aim);

pub struct Library {
    pub items: Vec<Item>,
    pub folder: PathBuf,
    listing: Option<Receiver<Vec<Item>>>,
    deliver: Sender<Result<Brought>>,
    brought: Receiver<Result<Brought>>,
    busy: HashSet<usize>,
    importing: Arc<AtomicUsize>,
}

fn list(folder: &Path) -> Vec<Item> {
    let mut items = Vec::new();
    for (group, texture) in [("models", false), ("textures", true)] {
        let found = std::fs::read_dir(folder.join(group))
            .into_iter()
            .flatten()
            .flatten();
        for source in found.map(|entry| entry.path()).filter(|path| path.is_dir()) {
            let Some(name) = source.file_name().map(|name| name.to_string_lossy().into_owned()) else {
                continue;
            };
            items.push(Item {
                preview: folder.join("previews").join(format!("{name}.png")),
                name,
                texture,
                source,
            });
        }
    }
    items.sort_by_key(|item| (item.texture, item.name.to_lowercase()));
    items
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else if !target.exists() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn bring(source: &Path, name: &str, texture: bool, assets: &Path) -> Result<Cargo> {
    let failed = || Error::wrap("editor.library", name);
    if texture {
        let place = assets.join("textures").join(name);
        std::fs::create_dir_all(&place).map_err(failed())?;
        for map in ["albedo.jpg", "normal.jpg", "arm.jpg"] {
            std::fs::copy(source.join(map), place.join(map)).map_err(failed())?;
        }
        return Ok(Cargo::Set(name.to_owned()));
    }
    let place = assets.join("models").join(name);
    copy(source, &place).map_err(failed())?;
    let files = std::fs::read_dir(&place).map_err(failed())?.flatten();
    let names = files.map(|file| file.file_name().to_string_lossy().into_owned());
    let model = names
        .into_iter()
        .find(|name| name.ends_with(".gltf") || name.ends_with(".glb"));
    let model = model.ok_or_else(|| Error::new("editor.library", format!("{name} has no model")))?;
    Ok(Cargo::Model(format!("models/{name}/{model}")))
}

pub fn needs(model: &Path) -> Vec<String> {
    let text = std::fs::read(model).unwrap_or_default();
    let value: Value = serde_json::from_slice(&text).unwrap_or(Value::Null);
    let lists = ["buffers", "images"].iter();
    let lists = lists.filter_map(|name| value.get(name)?.as_array());
    let paths = lists.flatten().filter_map(|item| item.get("uri")?.as_str());
    let own = |path: &&str| !path.starts_with("data:") && !path.contains("..") && !path.contains(':');
    paths.filter(own).map(|path| path.replace("%20", " ")).collect()
}

fn import(file: &Path, assets: &Path, scripts: &Path, own: &str) -> Result<Option<Cargo>> {
    let (Some(name), Some(stem)) = (file.file_name(), file.file_stem()) else {
        return Ok(None);
    };
    let (name, stem) = (name.to_string_lossy(), stem.to_string_lossy());
    let group = |usual: &str| if own.is_empty() { usual } else { own }.to_owned();
    let failed = || Error::wrap::<std::io::Error>("editor.import", file.display());
    let put = |from: &Path, to: &Path| -> Result<()> {
        std::fs::create_dir_all(to.parent().unwrap_or(to)).map_err(failed())?;
        if from != to {
            std::fs::copy(from, to).map_err(failed())?;
        }
        Ok(())
    };
    if file.is_dir() {
        let inner = std::fs::read_dir(file).map_err(failed())?.flatten();
        let mut inner: Vec<_> = inner.map(|entry| entry.path()).collect();
        inner.sort();
        if let Some(model) = inner
            .iter()
            .find(|path| is_model(&path.to_string_lossy()) || is_wavefront(&path.to_string_lossy()))
        {
            return import(model, assets, scripts, own);
        }
        if let Some(map) = inner.iter().find(|path| is_map(&path.to_string_lossy())) {
            return import(map, assets, scripts, own);
        }
        let own = if own.is_empty() {
            name.into_owned()
        } else {
            format!("{own}/{name}")
        };
        let useful = |path: &PathBuf| {
            let name = path.to_string_lossy();
            path.is_dir()
                || is_picture(&name)
                || is_sound(&name)
                || is_sky(&name)
                || is_scan(&name)
                || is_film(&name)
        };
        inner.retain(|path| useful(path) && !path.is_symlink());
        if inner.is_empty() {
            let text = format!("{own}: no models, pictures or sounds");
            return Err(Error::new("editor.import", text));
        }
        for path in inner {
            import(&path, assets, scripts, &own)?;
        }
        return Ok(None);
    }
    if is_model(&name) {
        let group = group("models");
        let folder = assets.join(&group).join(&*stem);
        for path in needs(file) {
            put(&file.with_file_name(&path), &folder.join(&path))?;
        }
        put(file, &folder.join(&*name))?;
        return Ok(Some(Cargo::Model(format!("{group}/{stem}/{name}"))));
    }
    if is_wavefront(&name) {
        let group = group("models");
        let model = crate::wavefront::convert(file, &assets.join(&group).join(&*stem), &stem)?;
        return Ok(Some(Cargo::Model(format!("{group}/{stem}/{model}"))));
    }
    if is_map(&name) {
        let path = format!("{}/{stem}", group("tiles"));
        let chart = crate::tiled::bring(file, assets, path)?;
        return Ok(Some(Cargo::Chart(stem.into_owned(), chart.into())));
    }
    if is_picture(&name) {
        let group = group("textures");
        put(file, &assets.join(&group).join(&*name))?;
        return Ok(Some(Cargo::Texture(format!("{group}/{name}"))));
    }
    if is_sound(&name) {
        let group = group("sounds");
        put(file, &assets.join(&group).join(&*name))?;
        return Ok(Some(Cargo::Sound(format!("{group}/{name}"))));
    }
    if is_film(&name) {
        let group = group("films");
        put(file, &assets.join(&group).join(&*name))?;
        return Ok(Some(Cargo::Film(format!("{group}/{name}"))));
    }
    if is_foreign_film(&name) {
        let group = group("films");
        let folder = assets.join(&group);
        std::fs::create_dir_all(&folder).map_err(failed())?;
        crate::filming::convert(file, &folder, &stem)?;
        return Ok(Some(Cargo::Film(format!("{group}/{stem}.ivf"))));
    }
    if is_scan(&name) {
        let group = group("scans");
        put(file, &assets.join(&group).join(&*name))?;
        return Ok(Some(Cargo::Scan(format!("{group}/{name}"))));
    }
    if is_sky(&name) {
        let group = group("skies");
        put(file, &assets.join(&group).join(&*name))?;
        return Ok(Some(Cargo::Sky(format!("{group}/{name}"))));
    }
    if crate::tongue::Tongue::known(file) {
        let target = scripts.join(&*name);
        if target.exists() {
            return Err(Error::new(
                "editor.import",
                format!("{name}: a script with this name exists"),
            ));
        }
        put(file, &target)?;
        return Ok(None);
    }
    Err(Error::new("editor.import", format!("{name}: {}", advice(&name))))
}

fn advice(name: &str) -> &'static str {
    let end = name.rsplit('.').next().unwrap_or_default().to_lowercase();
    match end.as_str() {
        "fbx" | "blend" | "dae" | "3ds" | "max" | "stl" | "usd" | "usdz" => {
            "this kind of model cannot be read, save it as glTF (.glb), for example with Blender"
        }
        "aac" | "m4a" | "wma" | "opus" => "this kind of sound cannot be read, save it as OGG, MP3 or WAV",
        "ase" | "aseprite" | "psd" | "kra" | "xcf" | "webp" | "gif" | "tga" | "bmp" | "tif" | "tiff"
        | "dds" | "exr" | "svg" => "this kind of picture cannot be read, save it as PNG",
        "avi" | "mkv" | "mov" | "webm" | "wmv" => "this kind of film cannot be read, save it as MP4",
        _ => {
            "this kind of file cannot be read. These can: glTF, OBJ, PLY, SPLAT, PNG, JPEG, HDR, WAV, OGG, MP3, FLAC, MP4, IVF, TMX and scripts"
        }
    }
}

impl Library {
    pub fn new(folder: PathBuf) -> Self {
        let (deliver, brought) = channel();
        let (tell, listing) = channel();
        let place = folder.clone();
        thread::spawn(move || tell.send(list(&place)));
        Self {
            items: Vec::new(),
            folder,
            listing: Some(listing),
            deliver,
            brought,
            busy: HashSet::new(),
            importing: Arc::default(),
        }
    }

    pub fn take(&mut self, index: usize, assets: &Path, aim: Aim) {
        let Some(item) = self.items.get(index) else { return };
        if !self.busy.insert(index) {
            return;
        }
        let (source, name, texture) = (item.source.clone(), item.name.clone(), item.texture);
        let (assets, deliver) = (assets.to_owned(), self.deliver.clone());
        thread::spawn(move || {
            deliver.send(bring(&source, &name, texture, &assets).map(|cargo| (cargo, aim)))
        });
    }

    pub fn import(&self, files: Vec<PathBuf>, [assets, scripts]: [&Path; 2], own: String, aim: Aim) {
        let (assets, scripts, deliver) = (assets.to_owned(), scripts.to_owned(), self.deliver.clone());
        let importing = self.importing.clone();
        importing.fetch_add(1, Ordering::Relaxed);
        thread::spawn(move || {
            for file in files {
                if let Some(outcome) = import(&file, &assets, &scripts, &own).transpose() {
                    let _ = deliver.send(outcome.map(|cargo| (cargo, aim.clone())));
                }
            }
            importing.fetch_sub(1, Ordering::Relaxed);
        });
    }

    pub fn twin(&self, from: PathBuf, to: PathBuf) {
        let deliver = self.deliver.clone();
        thread::spawn(move || {
            let outcome = if from.is_dir() {
                copy(&from, &to)
            } else {
                std::fs::copy(&from, &to).map(|_| ())
            };
            if let Err(error) = outcome.map_err(Error::wrap("editor.copy", from.display())) {
                let _ = deliver.send(Err(error));
            }
        });
    }

    pub fn is_busy(&self) -> bool {
        !self.busy.is_empty() || self.importing.load(Ordering::Relaxed) > 0
    }

    pub fn poll(&mut self) -> Vec<Result<Brought>> {
        if let Some(items) = self.listing.as_ref().and_then(|listing| listing.try_recv().ok()) {
            self.items = items;
            self.listing = None;
        }
        let brought: Vec<_> = self.brought.try_iter().collect();
        if !brought.is_empty() {
            self.busy.clear();
        }
        brought
    }

    pub fn preview_of(&self, path: &str) -> Option<PathBuf> {
        let name = path.rsplit('/').next()?.split('.').next()?;
        let item = self
            .items
            .iter()
            .find(|item| !item.texture && item.name == name)?;
        Some(item.preview.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_is_listed_and_copied_into_the_project() {
        let root = std::env::temp_dir().join(format!("thrust-library-{}", std::process::id()));
        let chair = root.join("library/models/Chair");
        std::fs::create_dir_all(chair.join("textures")).unwrap();
        std::fs::write(chair.join("Chair.gltf"), "{}").unwrap();
        std::fs::write(chair.join("textures/wood.jpg"), "x").unwrap();
        let items = list(&root.join("library"));
        assert_eq!((items.len(), items[0].name.as_str()), (1, "Chair"));
        let assets = root.join("assets");
        let cargo = bring(&items[0].source, "Chair", false, &assets).unwrap();
        assert_eq!(cargo, Cargo::Model("models/Chair/Chair.gltf".into()));
        assert!(assets.join("models/Chair/textures/wood.jpg").is_file());
        let from = root.join("in/Old Lamp");
        std::fs::create_dir_all(from.join("maps")).unwrap();
        let text = r#"{ "buffers": [{ "uri": "a.bin" }], "images": [{ "uri": "maps/a%20b.png" }] }"#;
        std::fs::write(from.join("lamp.gltf"), text).unwrap();
        std::fs::write(from.join("a.bin"), "x").unwrap();
        std::fs::write(from.join("maps/a b.png"), "x").unwrap();
        let cargo = import(&from, &assets, &root.join("scripts"), "").unwrap();
        assert_eq!(cargo, Some(Cargo::Model("models/lamp/lamp.gltf".into())));
        assert!(assets.join("models/lamp/maps/a b.png").is_file());
        std::fs::write(from.join("dusk.HDR"), "x").unwrap();
        let cargo = import(&from.join("dusk.HDR"), &assets, &root, "").unwrap();
        assert_eq!(cargo, Some(Cargo::Sky("skies/dusk.HDR".into())));
        std::fs::write(from.join("yard.ply"), "x").unwrap();
        let cargo = import(&from.join("yard.ply"), &assets, &root, "").unwrap();
        assert_eq!(cargo, Some(Cargo::Scan("scans/yard.ply".into())));
        assert!(import(&from.join("a.bin"), &assets, &root, "").is_err());
        let own = import(&from.join("lamp.gltf"), &assets, &root, "props/old").unwrap();
        assert_eq!(own, Some(Cargo::Model("props/old/lamp/lamp.gltf".into())));
        let sounds = root.join("in/sounds");
        std::fs::create_dir_all(sounds.join("steps")).unwrap();
        for name in ["hop.wav", "steps/one.ogg", "read me.txt"] {
            std::fs::write(sounds.join(name), "x").unwrap();
        }
        assert_eq!(import(&sounds, &assets, &root, "").unwrap(), None);
        assert!(assets.join("sounds/hop.wav").is_file() && assets.join("sounds/steps/one.ogg").is_file());
        assert!(!assets.join("sounds/read me.txt").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}

mod moves;
mod relocate;
mod said;
mod steps;

use super::swap::{Swap, moved};
use super::*;
use crate::edits::merged;
use crate::library::needs;
use crate::project::{SCENE_END, file_name, scene_name, slug_of, valid_name};
use std::path::Path;
pub use steps::Steps;
use steps::Trace;
use thrust_core::Error;
use thrust_play::places::is_closed;

#[derive(Clone, PartialEq, Debug)]
pub enum Spot {
    Folder(String),
    Asset(String),
    Scene(String),
    Material(String),
    Script(PathBuf),
    Prefab(PathBuf),
}

const FOLDER: [f32; 3] = [0.95, 0.42, 0.12];

#[derive(Clone, PartialEq, Debug)]
pub enum Deed {
    Name(String),
    Move(String),
    Twin,
    Delete,
    Show,
    Outside,
    CopyPath,
    Palette,
    Paint(Option<[f32; 3]>),
    Mix,
}

pub fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn above(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

pub fn inside(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

fn from_root(path: String, folders: &[String]) -> String {
    let top = path.split('/').next().unwrap_or_default();
    if thrust_play::places::HOMES.contains(&top) || folders.iter().any(|own| own == top) {
        path
    } else {
        inside("assets", &path)
    }
}

fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

pub(super) fn rename(from: &Path, to: &Path) -> Result<()> {
    let listed = |path: &Path| {
        let files = path.parent().and_then(|folder| std::fs::read_dir(folder).ok());
        files.is_some_and(|files| files.flatten().any(|file| file.path() == path))
    };
    let same = from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase()
        && !(from != to && listed(from) && listed(to));
    if to.exists() && !same {
        return Err(Error::new("editor.exists", format!("{} exists", to.display())));
    }
    let failed = || Error::wrap("editor.rename", from.display());
    std::fs::create_dir_all(to.parent().unwrap_or(to)).map_err(failed())?;
    std::fs::rename(from, to).map_err(failed())
}

fn mend_file(path: &Path, swap: &Swap) -> Result<Option<(PathBuf, String)>> {
    let failed = || Error::wrap("editor.rename", path.display());
    let text = std::fs::read_to_string(path).map_err(failed())?;
    if !swap.concerns(&text) {
        return Ok(None);
    }
    let mut value: Value =
        serde_json::from_str(&text).map_err(Error::wrap("editor.rename", path.display()))?;
    let changed = swap.mend(&mut value);
    Ok(changed.then(|| (path.to_owned(), format!("{value:#}\n"))))
}

impl Work {
    pub fn folder_color(&self, path: &str) -> Option<[f32; 3]> {
        let all = self.project.settings.get("folders")?;
        let own = all.get(path).or_else(|| all.get(path.strip_prefix("assets/")?));
        thrust_wire::numbers::<3>(own)
    }

    pub fn paint_folder(&mut self, path: &str, color: Option<[f32; 3]>, keep: bool) {
        let mut all = self.folder_colors();
        match color {
            Some(color) => {
                all.insert(path.to_owned(), serde_json::json!(crate::colors::neat(color)));
            }
            None => {
                all.remove(path);
            }
        }
        if keep {
            self.set_project("folders", Value::Object(all));
        } else {
            self.project.settings["folders"] = Value::Object(all);
        }
    }

    fn folder_colors(&self) -> serde_json::Map<String, Value> {
        let own = self.project.settings.get("folders");
        let all = own.and_then(Value::as_object).cloned().unwrap_or_default();
        all.into_iter()
            .map(|(path, color)| (from_root(path, &self.folders), color))
            .collect()
    }

    fn move_colors(&mut self, old: &str, new: &str) {
        let all = self.folder_colors();
        if all.keys().any(|path| moved(path, old, new).is_some()) {
            let next = all
                .into_iter()
                .map(|(path, color)| (moved(&path, old, new).unwrap_or(path), color));
            let next = next.collect();
            self.set_project("folders", Value::Object(next));
        }
    }

    pub fn is_folder(&self, path: &str) -> bool {
        self.folders.iter().any(|folder| folder == path)
    }

    pub fn is_goods(&self, folder: &str) -> bool {
        let places = &self.project.places;
        places.room(folder) == Some("assets") && places.kind_of_home(folder).is_none()
    }

    pub fn material_place(&self, name: &str) -> &str {
        self.material_places
            .get(name)
            .map_or(self.project.places.short("materials"), String::as_str)
    }

    pub fn path_of(&self, spot: &Spot) -> PathBuf {
        let root = &self.project.root;
        match spot {
            Spot::Folder(path) => root.join(path),
            Spot::Asset(path) => self.project.places.path("assets", path),
            Spot::Scene(name) => self.project.scene_path(name),
            Spot::Material(name) => root.join(self.material_place(name)).join(format!("{name}.json")),
            Spot::Script(path) | Spot::Prefab(path) => path.clone(),
        }
    }

    pub fn label_of(&self, spot: &Spot) -> String {
        match spot {
            Spot::Folder(path) => last(path).to_owned(),
            Spot::Asset(path) => stem(Path::new(path)),
            Spot::Scene(name) => last(name).to_owned(),
            Spot::Material(name) => name.clone(),
            Spot::Script(path) | Spot::Prefab(path) => stem(path),
        }
    }

    pub(crate) fn calm(&mut self) -> Result<()> {
        self.desk.save().map_err(|error| {
            if error.code == CLASH {
                Error::new(CLASH, self.t("clash.code.title"))
            } else {
                error
            }
        })?;
        self.save_now();
        self.saver.settle();
        match self.poll_saver() {
            Some(error) => Err(error),
            None if self.clash => Err(Error::new("editor.clash", self.t("clash.title"))),
            None => Ok(()),
        }
    }

    pub(super) fn deed(&mut self, deed: Deed, spot: Spot) {
        self.steps.fresh = None;
        let outcome = match deed {
            Deed::Name(name) => self.rename_spot(spot, name.trim()),
            Deed::Move(folder) => self.move_spot(spot, &folder),
            Deed::Twin => self.twin(spot),
            Deed::Delete => self.delete_spot(spot),
            Deed::Show => {
                launch::show(&self.path_of(&spot));
                Ok(())
            }
            Deed::Outside => {
                let path = self.path_of(&spot);
                if matches!(spot, Spot::Script(_)) {
                    self.save_code();
                    launch::code(&self.project.root, &path, 1, &self.prefs.code);
                } else {
                    launch::folder(&path);
                }
                Ok(())
            }
            Deed::Palette => {
                self.menu = Some(crate::offers::paints(self, &spot));
                Ok(())
            }
            Deed::Paint(color) => {
                if let Spot::Folder(path) = spot {
                    self.paint_folder(&path, color, true);
                }
                Ok(())
            }
            Deed::Mix => {
                if let Spot::Folder(path) = spot {
                    let color = self.folder_color(&path).unwrap_or(FOLDER);
                    let near = thrust_ui::Rect::new(self.menu_at[0] + 330.0, self.menu_at[1], 0.0, 0.0);
                    self.picker = Some(crate::colors::Picker::new("Folder", &path, near, color));
                }
                Ok(())
            }
            Deed::CopyPath => {
                let path = self.path_of(&spot);
                let short = path.strip_prefix(&self.project.root).unwrap_or(&path);
                self.clip = Some(match spot {
                    Spot::Asset(path) => path,
                    _ => short.to_string_lossy().replace('\\', "/"),
                });
                Ok(())
            }
        };
        self.steps.keep();
        if let Err(error) = outcome {
            self.tell(error.message, Mood::Bad);
        }
    }

    pub(super) fn new_folder(&mut self, folder: &str, name: &str) {
        let path = inside(folder, name.trim());
        self.steps.fresh = None;
        let outcome = if folder.is_empty() && is_closed(name.trim()) {
            Err(Error::new("editor.name", self.t("folder.closed")))
        } else if !valid_name(name.trim()) {
            Err(Error::new(
                "editor.name",
                format!("{name:?} cannot be a folder name"),
            ))
        } else {
            self.make_folder(path)
        };
        self.steps.keep();
        if let Err(error) = outcome {
            self.tell(error.message, Mood::Bad);
        }
    }

    fn make_folder(&mut self, path: String) -> Result<()> {
        let place = self.project.root.join(&path);
        std::fs::create_dir_all(place.parent().unwrap_or(&place))
            .and_then(|()| std::fs::create_dir(&place))
            .map_err(Error::wrap("editor.folder", place.display()))?;
        self.folders.push(path.clone());
        self.folders.sort();
        self.reveals.push((Pane::Drawer(Tab::Files), false));
        self.steps.fresh = Some(Trace::Made(path));
        Ok(())
    }

    fn twin(&mut self, spot: Spot) -> Result<()> {
        let base = self.label_of(&spot);
        let free = |taken: &dyn Fn(&str) -> bool| {
            let mut names = (2..).map(|number| format!("{base}_{number}"));
            names.find(|name| !taken(name)).unwrap_or_default()
        };
        match spot {
            Spot::Material(name) => {
                let new = free(&|name| self.document.state.materials.contains_key(name));
                if let Some(value) = self.document.state.materials.get(&name).cloned() {
                    self.put_material(&new, value, false);
                    self.edit_material(Some(new));
                }
            }
            Spot::Scene(name) => {
                self.calm()?;
                let folder = above(&name).to_owned();
                let new = free(&|name| self.project.scene_path(&inside(&folder, name)).exists());
                let new = inside(&folder, &new);
                let from = self.project.scene_path(&name);
                self.project.add_scene(&new, Some(&from))?;
            }
            Spot::Script(_) => {}
            Spot::Folder(ref path) if !self.is_goods(path) => {}
            Spot::Folder(_) | Spot::Asset(_) | Spot::Prefab(_) => {
                let from = self.path_of(&spot);
                let end = from.extension().filter(|_| from.is_file());
                let end = end.map(|end| format!(".{}", end.to_string_lossy()));
                let end = end.unwrap_or_default();
                let new = free(&|name| from.with_file_name(format!("{name}{end}")).exists());
                self.library
                    .twin(from.clone(), from.with_file_name(format!("{new}{end}")));
            }
        }
        Ok(())
    }

    fn is_needed(&self, folder: &str) -> bool {
        let own = |path: &Path| path.starts_with(self.project.root.join(folder));
        own(&self.project.scene) || own(&self.project.scene_path(&self.scene))
    }

    fn delete_spot(&mut self, spot: Spot) -> Result<()> {
        match &spot {
            Spot::Material(name) => {
                self.delete_material(name);
                return Ok(());
            }
            Spot::Scene(name) if *name == self.scene || *name == self.project.scene_name() => {
                return Err(Error::new("editor.delete", self.t("scene.needed")));
            }
            Spot::Folder(path) if self.is_needed(path) => {
                return Err(Error::new("editor.delete", self.t("scene.needed")));
            }
            Spot::Script(path) => {
                self.calm()?;
                self.close_page(path)?;
            }
            Spot::Folder(path) => {
                self.calm()?;
                let folder = self.project.root.join(path);
                let pages = self.desk.pages.iter().map(|page| page.path.clone());
                let pages: Vec<_> = pages.filter(|page| page.starts_with(&folder)).collect();
                for page in pages {
                    self.close_page(&page)?;
                }
            }
            _ => {}
        }
        let path = self.path_of(&spot);
        let kept = self.bin(&path)?;
        if let Spot::Scene(name) = &spot {
            let light = self.project.light_path(name);
            if light.is_file() {
                rename(&light, &kept.with_file_name(format!("{}.light", last(name))))?;
            }
        }
        if let Spot::Asset(path) = &spot {
            self.assets.retain(|known| moved(known, path, "").is_none());
        }
        if let Spot::Folder(path) = &spot {
            let own = self.project.places.id_at("assets", path);
            if !own.is_empty() && !own.ends_with("..") {
                self.assets.retain(|known| moved(known, &own, "").is_none());
            }
            self.folders.retain(|known| moved(known, path, "").is_none());
            if moved(&self.folder, path, "").is_some() {
                self.folder = above(path).to_owned();
            }
        }
        let needed = self.needed_by(&path);
        self.steps.fresh = Some(Trace::Binned(spot.clone(), kept.clone()));
        self.binned.push((path, kept));
        let mut text = format!("{}: {}", self.t("folder.binned"), self.label_of(&spot));
        if let Some(who) = needed {
            text = format!("{text}. {}: {who}", self.t("check.used"));
        }
        self.tell(text, Mood::Good);
        Ok(())
    }

    pub(super) fn restore(&mut self) {
        let place = self.binned.len().checked_sub(1);
        if let Some(Err(error)) = place.map(|place| self.bring_back(place)) {
            self.tell(error.message, Mood::Bad);
        }
    }

    fn bring_back(&mut self, place: usize) -> Result<()> {
        let (path, kept) = self.binned.remove(place);
        let aside = self.step_aside(&path);
        let done = aside.and_then(|aside| rename(&kept, &path).map(|()| aside));
        match done {
            Ok(aside) => self.binned.extend(aside),
            Err(error) => {
                self.binned.insert(place, (path, kept));
                return Err(error);
            }
        }
        if path.to_string_lossy().ends_with(SCENE_END) {
            let name = scene_name(&path);
            let light = kept.with_file_name(format!("{}.light", last(&name)));
            if light.is_file() {
                rename(&light, &self.project.light_path(&name))?;
            }
        }
        Ok(())
    }

    pub fn material_from(&mut self, path: &str) {
        let file = last(path).split('.').next().unwrap_or(path);
        let name = if file == "albedo" { last(above(path)) } else { file };
        let name = file_name(name);
        let maps = json!({ "texture": path, "color": [1.0, 1.0, 1.0] });
        self.put_material(&name, merged(blank_material(), &maps), false);
        self.edit_material(Some(name));
    }

    pub fn enter(&mut self, folder: &str) {
        let mut folder = folder;
        while !folder.is_empty()
            && !self.is_folder(folder)
            && self.project.places.kind_of_home(folder).is_none()
        {
            folder = above(folder);
        }
        folder.to_owned().clone_into(&mut self.folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_of_older_projects_belong_to_assets() {
        assert_eq!(from_root("pictures/ice".into(), &[]), "assets/pictures/ice");
        assert_eq!(from_root("assets/pictures".into(), &[]), "assets/pictures");
        let own = ["Enemies".to_owned()];
        assert_eq!(from_root("Enemies/deep".into(), &own), "Enemies/deep");
        assert_eq!(from_root("scripts/sea".into(), &[]), "scripts/sea");
    }

    #[test]
    fn a_file_is_never_overwritten_by_a_rename() {
        let root = std::env::temp_dir().join(format!("thrust-disk-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let [first, second] = ["a.png", "b.png"].map(|name| root.join(name));
        std::fs::write(&first, "a").unwrap();
        std::fs::write(&second, "b").unwrap();
        assert!(rename(&first, &second).is_err());
        rename(&first, &root.join("in/A.png")).unwrap();
        assert!(!first.exists() && root.join("in/A.png").is_file());
        assert_eq!(std::fs::read_to_string(&second).unwrap(), "b");
        let large = root.join("B.png");
        if !large.exists() {
            std::fs::write(&large, "B").unwrap();
            assert!(rename(&second, &large).is_err());
            std::fs::remove_file(&large).unwrap();
        }
        rename(&second, &large).unwrap();
        assert_eq!(std::fs::read_to_string(&large).unwrap(), "b");
        std::fs::remove_dir_all(root).unwrap();
        assert_eq!(
            (above("a/b/c"), last("a/b/c"), inside("", "x")),
            ("a/b", "c", "x".into())
        );
    }
}

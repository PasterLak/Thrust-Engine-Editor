use super::bonds::own_name;
use super::swap::{Swap, moved};
use super::*;
use crate::edits::merged;
use crate::library::needs;
use crate::project::{SCENE_END, file_name, scene_name, slug_of, valid_name};
use std::path::Path;
use thrust_core::Error;

#[derive(Clone, PartialEq, Debug)]
pub enum Spot {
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
    if !text.contains(swap.old()) {
        return Ok(None);
    }
    let mut value: Value =
        serde_json::from_str(&text).map_err(Error::wrap("editor.rename", path.display()))?;
    let changed = swap.mend(&mut value);
    Ok(changed.then(|| (path.to_owned(), format!("{value:#}\n"))))
}

impl Work {
    pub fn folder_color(&self, path: &str) -> Option<[f32; 3]> {
        thrust_wire::numbers::<3>(self.project.settings.get("folders")?.get(path))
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
        own.and_then(Value::as_object).cloned().unwrap_or_default()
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

    pub fn path_of(&self, spot: &Spot) -> PathBuf {
        let root = &self.project.root;
        match spot {
            Spot::Asset(path) => root.join("assets").join(path),
            Spot::Scene(name) => self.project.scene_path(name),
            Spot::Material(name) => root.join("materials").join(format!("{name}.json")),
            Spot::Script(path) | Spot::Prefab(path) => path.clone(),
        }
    }

    pub fn label_of(&self, spot: &Spot) -> String {
        match spot {
            Spot::Asset(path) if self.is_folder(path) => last(path).to_owned(),
            Spot::Asset(path) => stem(Path::new(path)),
            Spot::Scene(name) | Spot::Material(name) => name.clone(),
            Spot::Script(path) | Spot::Prefab(path) => stem(path),
        }
    }

    pub(crate) fn calm(&mut self) -> Result<()> {
        self.desk.save()?;
        self.save_now();
        self.saver.settle();
        match self.poll_saver() {
            Some(error) => Err(error),
            None if self.clash => Err(Error::new("editor.clash", self.t("clash.title"))),
            None => Ok(()),
        }
    }

    pub(super) fn deed(&mut self, deed: Deed, spot: Spot) {
        let outcome = match deed {
            Deed::Name(name) => self.rename_spot(spot, name.trim()),
            Deed::Move(folder) => match spot {
                Spot::Asset(path) if above(&path) != folder => {
                    let goal = inside(&folder, last(&path));
                    self.move_asset(&path, &goal)
                }
                _ => Ok(()),
            },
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
                if let Spot::Asset(path) = spot {
                    self.paint_folder(&path, color, true);
                }
                Ok(())
            }
            Deed::Mix => {
                if let Spot::Asset(path) = spot {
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
        if let Err(error) = outcome {
            self.tell(error.message, Mood::Bad);
        }
    }

    pub(super) fn new_folder(&mut self, folder: &str, name: &str) {
        let path = inside(folder, name.trim());
        let place = self.project.root.join("assets").join(&path);
        let outcome = if !valid_name(name.trim()) {
            Err(Error::new(
                "editor.name",
                format!("{name:?} cannot be a folder name"),
            ))
        } else {
            std::fs::create_dir_all(place.parent().unwrap_or(&place))
                .and_then(|()| std::fs::create_dir(&place))
                .map_err(Error::wrap("editor.folder", place.display()))
        };
        match outcome {
            Ok(()) => {
                self.folders.push(path);
                self.folders.sort();
                self.reveals.push((Pane::Drawer(Tab::Files), false));
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    fn rename_spot(&mut self, spot: Spot, name: &str) -> Result<()> {
        if name == self.label_of(&spot) {
            return Ok(());
        }
        if !valid_name(name) {
            return Err(Error::new(
                "editor.name",
                format!("{name:?} cannot be a file name"),
            ));
        }
        match spot {
            Spot::Asset(path) => {
                let end = Path::new(&path).extension().filter(|_| !self.is_folder(&path));
                let end = end.map(|end| format!(".{}", end.to_string_lossy()));
                let name = format!("{name}{}", end.unwrap_or_default());
                self.move_asset(&path, &inside(above(&path), &name))
            }
            Spot::Scene(old) => self.rename_scene(&old, &file_name(name)),
            Spot::Material(old) => {
                let new = file_name(name);
                if self.document.state.materials.contains_key(&new) {
                    return Err(Error::new(
                        "editor.exists",
                        format!("{new}: {}", self.t("material.taken")),
                    ));
                }
                if self.material.as_ref() == Some(&old) {
                    self.material = Some(new.clone());
                }
                self.replace(&Swap::Material(old, new))
            }
            Spot::Script(path) => self.rename_script(&path, name),
            Spot::Prefab(path) => {
                let new = file_name(name);
                let renamed = path.with_file_name(format!("{new}.json"));
                rename(&path, &renamed)?;
                self.mention(&stem(&path));
                let folder = self.project.root.join("prefabs");
                self.relink(&own_name(&folder, &path), &own_name(&folder, &renamed))
            }
        }
    }

    fn rename_scene(&mut self, old: &str, new: &str) -> Result<()> {
        self.calm()?;
        let (from, to) = (self.project.scene_path(old), self.project.scene_path(new));
        rename(&from, &to)?;
        let light = self.project.light_path(old);
        if light.is_file() {
            rename(&light, &self.project.light_path(new))?;
        }
        if self.scene == old {
            new.clone_into(&mut self.scene);
            let materials = self.document.state.materials.clone();
            let seen = crate::saver::print_of(&to);
            self.saver = Saver::new(to.clone(), seen, &self.project.root, materials)?;
        }
        if self.project.scene == from {
            self.project.scene = to;
            self.set_project("scene", format!("scenes/{new}{SCENE_END}").into());
        }
        if let Some(views) = self.views.remove(old) {
            self.views.insert(new.to_owned(), views);
        }
        for name in self.scenes.iter_mut().filter(|name| *name == old) {
            new.clone_into(name);
        }
        self.replace(&Swap::Scene(old.to_owned(), new.to_owned()))
    }

    fn rename_script(&mut self, path: &Path, name: &str) -> Result<()> {
        let tongue = Tongue::of(path);
        let new = if tongue == Tongue::Sharp {
            file_name(name)
        } else {
            slug_of(name)
        };
        let goal = path.with_file_name(format!("{new}.{}", tongue.end()));
        if tongue != Tongue::Shader && !tongue.is_text() {
            self.stop();
        }
        self.calm()?;
        rename(path, &goal)?;
        for page in self.desk.pages.iter_mut().filter(|page| page.path == path) {
            page.path.clone_from(&goal);
        }
        if tongue == Tongue::Shader {
            self.replace(&Swap::Shader(stem(path), new))?;
        } else if tongue.is_named_by_file() {
            let part = |path: &Path| thrust_play_build::blocks::part_name(&stem(path));
            self.renamed = true;
            self.replace(&Swap::Part(part(path), part(&goal)))?;
        }
        Ok(())
    }

    fn holder(&self, path: &str) -> Option<&String> {
        self.assets
            .iter()
            .filter(|model| model.ends_with(".gltf") && *model != path)
            .filter_map(|model| {
                let rest = path.strip_prefix(above(model))?.trim_start_matches('/');
                (!rest.is_empty()).then_some((model, rest.to_owned()))
            })
            .find(|(model, rest)| {
                let used = needs(&self.project.root.join("assets").join(model));
                used.iter().any(|file| moved(file, rest, "").is_some())
            })
            .map(|(model, _)| model)
    }

    pub(super) fn move_asset(&mut self, old: &str, new: &str) -> Result<()> {
        if new.starts_with(&format!("{old}/")) {
            return Err(Error::new("editor.rename", self.t("folder.itself")));
        }
        let own = self.project.root.join("assets");
        let tied = self.holder(old).cloned();
        let leaves = old.ends_with(".gltf") && above(old) != above(new) && !needs(&own.join(old)).is_empty();
        if let Some(model) = tied.or_else(|| leaves.then(|| old.to_owned())) {
            let text = format!("{}: {model}", self.t("folder.tied"));
            return Err(Error::new("editor.rename", text));
        }
        self.calm()?;
        rename(&own.join(old), &own.join(new))?;
        for path in self.assets.iter_mut().chain(&mut self.folders) {
            if let Some(next) = moved(path, old, new) {
                *path = next;
            }
        }
        if let Some(folder) = moved(&self.folder, old, new) {
            self.folder = folder;
        }
        self.move_colors(old, new);
        self.move_block(&own.join(old), &own.join(new))?;
        self.replace(&Swap::Asset(old.to_owned(), new.to_owned()))
    }

    fn replace(&mut self, swap: &Swap) -> Result<()> {
        let messages = self.document.replace(
            |parts| swap.mend_parts(parts),
            |materials| swap.mend_materials(materials),
        );
        if !matches!(swap, Swap::Part(..)) {
            self.commit(messages);
        }
        self.calm()?;
        let scenes = self.scenes.iter().filter(|name| **name != self.scene);
        let scenes = scenes.map(|name| self.project.scene_path(name));
        let paths = scenes.chain(self.prefabs.iter().cloned());
        let mut mended = Vec::new();
        for path in paths.filter(|path| path.is_file()) {
            mended.extend(mend_file(&path, swap)?);
        }
        for (path, text) in mended {
            crate::home::write(&path, text.as_bytes())?;
        }
        if let Swap::Asset(old, new) = swap {
            let mut settings = self.project.settings.clone();
            let imports = settings.get_mut("imports").and_then(Value::as_object_mut);
            let mut changed = imports.is_some_and(|imports| super::swap::mend_keys(imports, old, new));
            if let Some(export) = settings.get_mut("export") {
                changed |= swap.mend(export);
            }
            if changed {
                let value = settings.get("imports").cloned().unwrap_or(Value::Null);
                self.project.settings = settings;
                self.set_project("imports", value);
            }
        }
        self.mention(swap.old());
        Ok(())
    }

    fn mention(&mut self, old: &str) {
        let start = format!("\"{old}");
        let holds = |path: &PathBuf| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            text.match_indices(&start)
                .any(|(at, _)| text[at + start.len()..].starts_with(['"', '/']))
        };
        let scripts = self.scripts.iter().map(|(path, _)| path);
        let found: Vec<_> = scripts
            .filter(|path| holds(path))
            .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
            .collect();
        if !found.is_empty() {
            let text = format!("{}: {}", self.t("folder.mentioned"), found.join(", "));
            self.tell(text, Mood::Bad);
        }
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
                let new = free(&|name| self.project.scene_path(name).exists());
                let from = self.project.scene_path(&name);
                self.project.add_scene(&new, Some(&from))?;
            }
            Spot::Script(_) => {}
            Spot::Asset(_) | Spot::Prefab(_) => {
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

    fn delete_spot(&mut self, spot: Spot) -> Result<()> {
        match &spot {
            Spot::Material(name) => {
                self.delete_material(name);
                return Ok(());
            }
            Spot::Scene(name) if *name == self.scene || *name == self.project.scene_name() => {
                return Err(Error::new("editor.delete", self.t("scene.needed")));
            }
            Spot::Script(path) => {
                self.calm()?;
                self.close_page(path)?;
            }
            _ => {}
        }
        let path = self.path_of(&spot);
        let kept = self.bin(&path)?;
        if let Spot::Scene(name) = &spot {
            let light = self.project.light_path(name);
            if light.is_file() {
                rename(&light, &kept.with_file_name(format!("{name}.light")))?;
            }
        }
        if let Spot::Asset(path) = &spot {
            self.assets.retain(|known| moved(known, path, "").is_none());
            self.folders.retain(|known| moved(known, path, "").is_none());
        }
        self.binned.push((path, kept));
        let text = format!("{}: {}", self.t("folder.binned"), self.label_of(&spot));
        self.tell(text, Mood::Good);
        Ok(())
    }

    pub(super) fn restore(&mut self) {
        let Some((path, kept)) = self.binned.pop() else {
            return;
        };
        let aside = self.step_aside(&path);
        let done = aside.and_then(|aside| rename(&kept, &path).map(|()| aside));
        match done {
            Ok(aside) => self.binned.extend(aside),
            Err(error) => {
                self.binned.push((path, kept));
                return self.tell(error.message, Mood::Bad);
            }
        }
        if path.to_string_lossy().ends_with(SCENE_END) {
            let name = scene_name(&path);
            let light = kept.with_file_name(format!("{name}.light"));
            if light.is_file()
                && let Err(error) = rename(&light, &self.project.light_path(&name))
            {
                self.tell(error.message, Mood::Bad);
            }
        }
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
        if crate::drawer::Room::of(folder).is_some() {
            return folder.clone_into(&mut self.folder);
        }
        let mut folder = folder;
        while !folder.is_empty() && !self.is_folder(folder) {
            folder = above(folder);
        }
        folder.to_owned().clone_into(&mut self.folder);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

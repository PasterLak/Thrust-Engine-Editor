use super::*;

impl Work {
    pub(super) fn rename_spot(&mut self, spot: Spot, name: &str) -> Result<()> {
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
            Spot::Folder(path) => self.move_folder(&path, &inside(above(&path), name)),
            Spot::Asset(path) => {
                let end = Path::new(&path).extension();
                let end = end.map(|end| format!(".{}", end.to_string_lossy()));
                let name = format!("{name}{}", end.unwrap_or_default());
                self.move_asset(&path, &inside(above(&path), &name))
            }
            Spot::Scene(old) => self.rename_scene(&old, &inside(above(&old), &file_name(name))),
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
                let place = self.material_place(&old).to_owned();
                if place != "materials" {
                    self.calm()?;
                    let [from, to] = [&old, &new].map(|name| {
                        let folder = self.project.root.join(&place);
                        folder.join(format!("{name}.json"))
                    });
                    std::fs::copy(&from, &to).map_err(Error::wrap("editor.rename", from.display()))?;
                    self.material_places.insert(new.clone(), place);
                }
                self.replace(&Swap::Material(old, new))
            }
            Spot::Script(path) => self.rename_script(&path, name),
            Spot::Prefab(path) => {
                let new = file_name(name);
                let renamed = path.with_file_name(format!("{new}.json"));
                self.mention(&stem(&path));
                self.move_prefab(&path, &renamed)
            }
        }
    }

    pub(super) fn move_prefab(&mut self, old: &Path, new: &Path) -> Result<()> {
        self.calm()?;
        rename(old, new)?;
        let folder = self.project.root.join("prefabs");
        self.relink(&own_name(&folder, old), &own_name(&folder, new))
    }

    pub(super) fn move_spot(&mut self, spot: Spot, folder: &str) -> Result<()> {
        let top = crate::drawer::top_of(folder).to_owned();
        let from = self.path_of(&spot);
        let own = from.strip_prefix(&self.project.root).unwrap_or(&from);
        let own = own.to_string_lossy().replace('\\', "/");
        if above(&own) == folder {
            return Ok(());
        }
        if crate::drawer::top_of(&own) != top || own == top {
            return Err(Error::new("editor.rename", self.t("folder.kind")));
        }
        let goal = inside(folder, last(&own));
        let to = self.project.root.join(&goal);
        let inner = |path: &str| {
            let rest = path.strip_prefix(&top).unwrap_or(path);
            rest.trim_start_matches('/').to_owned()
        };
        match spot {
            Spot::Folder(_) => self.move_folder(&own, &goal),
            Spot::Asset(path) => self.move_asset(&path, &inner(&goal)),
            Spot::Scene(name) => self.rename_scene(&name, &inside(&inner(folder), last(&name))),
            Spot::Material(name) => {
                self.calm()?;
                rename(&from, &to)?;
                self.material_places.insert(name, folder.to_owned());
                Ok(())
            }
            Spot::Prefab(path) => self.move_prefab(&path, &to),
            Spot::Script(path) => {
                self.calm()?;
                rename(&path, &to)?;
                self.follow_pages(&path, &to);
                Ok(())
            }
        }
    }

    pub(super) fn follow_pages(&mut self, old: &Path, new: &Path) {
        for page in &mut self.desk.pages {
            if let Ok(rest) = page.path.strip_prefix(old) {
                page.path = if rest.as_os_str().is_empty() {
                    new.to_owned()
                } else {
                    new.join(rest)
                };
            }
        }
    }

    pub(super) fn move_folder(&mut self, old: &str, new: &str) -> Result<()> {
        if above(old).is_empty() {
            return Err(Error::new("editor.rename", self.t("folder.fixed")));
        }
        if new.starts_with(&format!("{old}/")) {
            return Err(Error::new("editor.rename", self.t("folder.itself")));
        }
        if let (Some(old), Some(new)) = (old.strip_prefix("assets/"), new.strip_prefix("assets/")) {
            return self.move_asset(old, new);
        }
        self.calm()?;
        let [from, to] = [old, new].map(|path| self.project.root.join(path));
        let kept = self
            .prefabs
            .iter()
            .filter(|path| path.starts_with(&from))
            .cloned();
        let kept: Vec<_> = kept.collect();
        let scenes = self.scenes.iter().filter(|name| {
            let place = inside("scenes", name);
            place.starts_with(&format!("{old}/"))
        });
        let scenes: Vec<_> = scenes.cloned().collect();
        if scenes.is_empty() {
            rename(&from, &to)?;
        } else if to.exists() {
            return Err(Error::new("editor.exists", format!("{} exists", to.display())));
        }
        for path in kept {
            let folder = self.project.root.join("prefabs");
            let goal = path.strip_prefix(&from).map(|rest| to.join(rest));
            let goal = goal.unwrap_or_else(|_| path.clone());
            self.relink(&own_name(&folder, &path), &own_name(&folder, &goal))?;
        }
        for name in scenes {
            if let Some(next) = moved(&inside("scenes", &name), old, new) {
                self.rename_scene(&name, next.trim_start_matches("scenes/"))?;
            }
        }
        let _ = std::fs::remove_dir(&from);
        self.follow_pages(&from, &to);
        for path in self.folders.iter_mut().chain(self.material_places.values_mut()) {
            if let Some(next) = moved(path, old, new) {
                *path = next;
            }
        }
        if let Some(folder) = moved(&self.folder, old, new) {
            self.folder = folder;
        }
        self.move_colors(old, new);
        Ok(())
    }

    pub(super) fn rename_scene(&mut self, old: &str, new: &str) -> Result<()> {
        self.calm()?;
        let (from, to) = (self.project.scene_path(old), self.project.scene_path(new));
        rename(&from, &to)?;
        let light = self.project.light_path(old);
        if light.is_file() {
            rename(&light, &self.project.light_path(new))?;
        }
        if self.scene == old {
            self.stay_at(new)?;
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

    pub(super) fn rename_script(&mut self, path: &Path, name: &str) -> Result<()> {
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

    pub(super) fn holder(&self, path: &str) -> Option<&String> {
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

    pub(in crate::work) fn move_asset(&mut self, old: &str, new: &str) -> Result<()> {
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
        for path in &mut self.assets {
            if let Some(next) = moved(path, old, new) {
                *path = next;
            }
        }
        let [last, next] = [old, new].map(|path| inside("assets", path));
        for path in &mut self.folders {
            if let Some(next) = moved(path, &last, &next) {
                *path = next;
            }
        }
        if let Some(folder) = moved(&self.folder, &last, &next) {
            self.folder = folder;
        }
        self.move_colors(old, new);
        self.move_colors(&last, &next);
        self.move_block(&own.join(old), &own.join(new))?;
        self.replace(&Swap::Asset(old.to_owned(), new.to_owned()))
    }

    pub(super) fn replace(&mut self, swap: &Swap) -> Result<()> {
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

    pub(super) fn mention(&mut self, old: &str) {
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
}

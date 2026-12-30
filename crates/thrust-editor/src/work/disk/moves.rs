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
        let own = self
            .project
            .places
            .within(&self.path_of(&spot))
            .unwrap_or_default();
        match spot {
            Spot::Folder(path) => self.relocate(&path, &inside(above(&path), name)),
            Spot::Asset(_) => {
                let end = own.rsplit_once('.').map_or("", |(_, end)| end);
                let end = if end.contains('/') || end.is_empty() {
                    String::new()
                } else {
                    format!(".{end}")
                };
                self.relocate(&own, &inside(above(&own), &format!("{name}{end}")))
            }
            Spot::Scene(_) => {
                let new = format!("{}{SCENE_END}", file_name(name));
                self.relocate(&own, &inside(above(&own), &new))
            }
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
                if place != self.project.places.short("materials") {
                    self.calm()?;
                    let [from, to] = [&old, &new].map(|name| {
                        let folder = self.project.root.join(&place);
                        folder.join(format!("{name}.json"))
                    });
                    let same = crate::saver::is_one_file(&from, &to);
                    let done = if same {
                        std::fs::rename(&from, &to)
                    } else {
                        std::fs::copy(&from, &to).map(drop)
                    };
                    done.map_err(Error::wrap("editor.rename", from.display()))?;
                    self.material_places.insert(new.clone(), place);
                }
                self.replace(&Swap::Material(old.clone(), new.clone()))?;
                self.steps.fresh = Some(Trace::Material(old, new));
                Ok(())
            }
            Spot::Script(path) => self.rename_script(&path, name),
            Spot::Prefab(path) => {
                let new = format!("{}.json", file_name(name));
                self.relocate(&own, &inside(above(&own), &new))?;
                self.mention(&[stem(&path)]);
                Ok(())
            }
        }
    }

    pub(super) fn move_spot(&mut self, spot: Spot, folder: &str) -> Result<()> {
        let from = self.path_of(&spot);
        let own = self.project.places.within(&from).unwrap_or_default();
        if above(&own) == folder {
            return Ok(());
        }
        self.relocate(&own, &inside(folder, last(&own)))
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

    pub(super) fn rename_script(&mut self, path: &Path, name: &str) -> Result<()> {
        let tongue = Tongue::of(path);
        let new = if tongue == Tongue::Sharp {
            file_name(name)
        } else {
            slug_of(name)
        };
        self.carry_script(path, &path.with_file_name(format!("{new}.{}", tongue.end())))
    }

    pub(super) fn carry_script(&mut self, path: &Path, goal: &Path) -> Result<()> {
        let tongue = Tongue::of(path);
        if tongue != Tongue::Shader && !tongue.is_text() {
            self.stop();
        }
        self.calm()?;
        rename(path, goal)?;
        for page in self.desk.pages.iter_mut().filter(|page| page.path == path) {
            goal.clone_into(&mut page.path);
        }
        if tongue == Tongue::Shader {
            self.replace(&Swap::Shader(stem(path), stem(goal)))?;
        } else if tongue.is_named_by_file() {
            let part = |path: &Path| thrust_play_build::blocks::part_name(&stem(path));
            self.renamed = true;
            let names = [part(path), part(goal)];
            self.replace(&Swap::Part(names[0].clone(), names[1].clone()))?;
            self.mend_code(None, &[], Some([path, goal]))?;
            self.mention(&names[..1]);
        } else {
            self.mend_code(None, &[], Some([path, goal]))?;
        }
        self.steps.fresh = Some(Trace::Script(path.to_owned(), goal.to_owned()));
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
                let used = needs(&self.project.places.path("assets", model));
                used.iter().any(|file| moved(file, rest, "").is_some())
            })
            .map(|(model, _)| model)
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
        if swap.has_assets() {
            let mut settings = self.project.settings.clone();
            let imports = settings.get_mut("imports").and_then(Value::as_object_mut);
            let mut changed = imports.is_some_and(|imports| swap.mend_keys(imports));
            if let Some(export) = settings.get_mut("export") {
                changed |= swap.mend(export);
            }
            if changed {
                let value = settings.get("imports").cloned().unwrap_or(Value::Null);
                self.project.learn(settings);
                self.set_project("imports", value);
            }
        }
        if !matches!(swap, Swap::Part(..)) {
            self.mend_code(Some(swap), &[], None)?;
            self.mention(&swap.olds());
        }
        Ok(())
    }

    pub(super) fn mention(&mut self, names: &[String]) {
        let holds = |path: &PathBuf| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            names.iter().any(|name| {
                let start = format!("\"{name}");
                text.match_indices(&start)
                    .any(|(at, _)| text[at + start.len()..].starts_with(['"', '/']))
            })
        };
        if names.is_empty() {
            return;
        }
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

use super::plan::follow;
use super::*;
use crate::mentions::{Change, Part};

pub(super) fn change_of(swap: &Swap) -> Change<'_> {
    Change {
        swap: Some(swap),
        prefabs: &[],
        part: None,
        thing: None,
    }
}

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
                self.calm()?;
                let swap = Swap::Material(old.clone(), new.clone());
                let plan = self.plan_swap(Some(&swap), &[], &[change_of(&swap)])?;
                let place = self.material_place(&old).to_owned();
                let aside = place != self.project.places.short("materials");
                let folder = self.project.root.join(&place);
                let [from, to] = [&old, &new].map(|name| folder.join(format!("{name}.json")));
                Batch::all(|batch| {
                    if aside && crate::saver::is_one_file(&from, &to) {
                        batch.rename(&from, &to)?;
                    } else if aside {
                        let text = std::fs::read_to_string(&from)
                            .map_err(Error::wrap("editor.rename", from.display()))?;
                        batch.write(&to, &text)?;
                    }
                    plan.write(batch)
                })?;
                if aside {
                    self.material_places.insert(new.clone(), place);
                }
                if self.material.as_ref() == Some(&old) {
                    self.material = Some(new.clone());
                }
                self.steps.fresh = Some(Trace::Material(old, new));
                self.meet_code(&plan);
                self.replace(&swap)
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
            page.path = follow(&page.path, old, new);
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
        let [old, new] = [path, goal].map(stem);
        let names = [&old, &new].map(|name| thrust_play_build::blocks::part_name(name));
        let swap = if tongue == Tongue::Shader {
            Some(Swap::Shader(old.clone(), new.clone()))
        } else if tongue.is_named_by_file() {
            Some(Swap::Part(names[0].clone(), names[1].clone()))
        } else {
            None
        };
        let own = self.text_of(path).unwrap_or_default();
        let change = match &swap {
            Some(swap @ Swap::Shader(..)) => change_of(swap),
            _ => Change {
                swap: None,
                prefabs: &[],
                thing: None,
                part: Some(Part {
                    old: &names[0],
                    new: &names[1],
                    stems: [&old, &new],
                    own: &own,
                }),
            },
        };
        let plan = self.plan_swap(swap.as_ref(), &[], &[change])?.moved(path, goal);
        Batch::all(|batch| {
            batch.rename(path, goal)?;
            plan.write(batch)
        })?;
        self.steps.fresh = Some(Trace::Script(path.to_owned(), goal.to_owned()));
        self.follow_pages(path, goal);
        self.meet_code(&plan);
        let Some(swap) = swap else { return Ok(()) };
        self.renamed |= matches!(swap, Swap::Part(..));
        self.replace(&swap)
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
        self.mention(&swap.olds());
        self.calm()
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

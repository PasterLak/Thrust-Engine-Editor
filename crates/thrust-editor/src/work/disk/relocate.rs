use super::moves::change_of;
use super::plan::follow;
use super::*;
use crate::mentions::Change;
use crate::project::PREFABS;
use std::collections::HashMap;
use thrust_play::places::{Places, is_closed, is_within};

#[derive(Default)]
struct Route {
    assets: HashMap<String, String>,
    scenes: HashMap<String, String>,
    prefabs: Vec<(String, String)>,
    bare: Vec<(String, PathBuf)>,
}

fn name_of(id: &str) -> String {
    id.rsplit_once('.').map_or(id, |(name, _)| name).to_owned()
}

impl Work {
    fn route(&self, after: &Places, old: &str, new: &str) -> Result<Route> {
        let before = &self.project.places;
        let mut route = Route::default();
        let refuse = |key| Err(Error::new("editor.rename", self.t(key)));
        for file in before.census().files {
            let short = before.within(&file.path).unwrap_or_default();
            let next = moved(&short, old, new).unwrap_or_else(|| short.clone());
            if next != short && !file.kind.is_empty() {
                let kind = after.kind(&next, &file.path, file.stamp);
                if kind != file.kind && file.kind == "materials" && kind == "assets" {
                    route.bare.push((stem(&file.path), self.project.root.join(&next)));
                } else if kind != file.kind {
                    let checks = [kind, file.kind].contains(&"checks");
                    return refuse(if checks { "folder.checks" } else { "folder.kind" });
                }
            }
            let [from, to] = [before.id_at(file.kind, &short), after.id_at(file.kind, &next)];
            if from == to {
                continue;
            }
            match file.kind {
                "assets" => drop(route.assets.insert(from, to)),
                "scenes" => {
                    let bare = |id: &str| id.strip_suffix(SCENE_END).unwrap_or(id).to_owned();
                    route.scenes.insert(bare(&from), bare(&to));
                }
                "prefabs" => route.prefabs.push((name_of(&from), name_of(&to))),
                _ => {}
            }
        }
        Ok(route)
    }

    fn is_tied(&self, old: &str, new: &str) -> Result<()> {
        let places = &self.project.places;
        let [from, to] = [old, new].map(|path| places.id_at("assets", path));
        let tied = self.holder(&from).cloned();
        let leaves = || {
            from.ends_with(".gltf")
                && above(&from) != above(&to)
                && !needs(&places.path("assets", &from)).is_empty()
        };
        match tied.or_else(|| leaves().then(|| from.clone())) {
            Some(model) => Err(Error::new(
                "editor.rename",
                format!("{}: {model}", self.t("folder.tied")),
            )),
            None => Ok(()),
        }
    }

    fn follow(&mut self, old: &str, new: &str, route: &Route) {
        let root = self.project.root.clone();
        let short = |path: &mut String| {
            if let Some(next) = moved(path, old, new) {
                *path = next;
            }
        };
        self.folders.iter_mut().for_each(short);
        self.material_places.values_mut().for_each(short);
        short(&mut self.folder);
        self.folders.sort();
        let (from, to) = (root.join(old), root.join(new));
        let long = |path: &mut PathBuf| *path = follow(path, &from, &to);
        let texts = self
            .rules
            .iter_mut()
            .chain(&mut self.minds)
            .chain(&mut self.tests);
        texts.chain(&mut self.prefabs).for_each(long);
        self.scripts.iter_mut().for_each(|(path, _)| long(path));
        self.shaders
            .values_mut()
            .for_each(|shader| long(&mut shader.path));
        for (list, map) in [
            (&mut self.assets, &route.assets),
            (&mut self.scenes, &route.scenes),
        ] {
            for name in list.iter_mut() {
                if let Some(next) = map.get(name) {
                    name.clone_from(next);
                }
            }
        }
        for (old, new) in &route.scenes {
            if let Some(views) = self.views.remove(old) {
                self.views.insert(new.clone(), views);
            }
        }
        self.follow_pages(&from, &to);
    }

    fn settings_after(&self, after: &Places, swap: &Swap, old: &str, new: &str) -> Value {
        let mut settings = self.project.settings.clone();
        if let Some(first) = moved(text(&settings, "scene"), old, new) {
            settings["scene"] = first.into();
        }
        if after != &self.project.places {
            settings[thrust_play::places::SETTING] = after.setting();
        }
        let colors = self.folder_colors();
        if colors.keys().any(|path| moved(path, old, new).is_some()) {
            let next = colors
                .into_iter()
                .map(|(path, color)| (moved(&path, old, new).unwrap_or(path), color));
            settings["folders"] = Value::Object(next.collect());
        }
        if swap.has_assets() {
            if let Some(imports) = settings.get_mut("imports").and_then(Value::as_object_mut) {
                swap.mend_keys(imports);
            }
            if let Some(export) = settings.get_mut("export") {
                swap.mend(export);
            }
        }
        settings
    }

    pub(super) fn relocate(&mut self, old: &str, new: &str) -> Result<()> {
        if old == new {
            return Ok(());
        }
        if old.is_empty() || is_within(new, old) {
            return Err(Error::new("editor.rename", self.t("folder.itself")));
        }
        if !new.contains('/') && is_closed(new) {
            return Err(Error::new("editor.rename", self.t("folder.closed")));
        }
        self.is_tied(old, new)?;
        self.calm()?;
        let before = self.project.places.clone();
        let after = before.shifted(old, new);
        let route = self.route(&after, old, new)?;
        let [from, to] = [old, new].map(|path| self.project.root.join(path));
        let open = self.project.scene_path(&self.scene);
        let ids = [before.id_at("assets", old), after.id_at("assets", new)];
        let inner = !route.assets.is_empty() && !is_within(before.short("assets"), old);
        let folder = inner
            .then_some(ids)
            .filter(|[old, _]| !old.is_empty() && !old.ends_with(".."));
        let swap = Swap::Files {
            folder: folder.map(|[old, new]| (old, new)),
            assets: route.assets.clone(),
            scenes: route.scenes.clone(),
        };
        let swapped = Some(&swap).filter(|swap| !swap.is_empty());
        let mut changes = vec![Change {
            swap: None,
            prefabs: &route.prefabs,
            part: None,
            thing: None,
        }];
        changes.extend(swapped.map(change_of));
        let mut plan = self.plan_swap(swapped, &route.prefabs, &changes)?;
        let is_block = self.plan_block(&mut plan, &from, &to)?;
        let plan = plan.moved(&from, &to);
        let wanted = self.settings_after(&after, &swap, old, new);
        let settings = if wanted == self.project.settings {
            None
        } else {
            Some(self.project.settings_with(&wanted)?)
        };
        Batch::all(|batch| {
            batch.rename(&from, &to)?;
            if let Some(name) = old.strip_suffix(SCENE_END) {
                let light = self.project.root.join(format!("{name}.light"));
                let goal = new.strip_suffix(SCENE_END).unwrap_or(new);
                if light.is_file() {
                    batch.rename(&light, &self.project.root.join(format!("{goal}.light")))?;
                }
            }
            for (name, path) in &route.bare {
                if let Some(value) = self.document.state.materials.get(name) {
                    batch.write(path, &format!("{value:#}\n"))?;
                }
            }
            if let Some(settings) = &settings {
                batch.write(&self.project.settings_file(), &format!("{settings:#}\n"))?;
            }
            plan.write(batch)
        })?;
        self.steps.fresh = Some(Trace::Moved(old.to_owned(), new.to_owned()));
        if let Some(settings) = settings {
            let imports = settings.get("imports").cloned();
            self.project.scene = self.project.root.join(text(&settings, "scene"));
            let changed = imports.as_ref() != self.project.settings.get("imports");
            self.project.accept(settings);
            if changed {
                self.say(json!({ "do": "imports", "value": imports }));
            }
        }
        self.follow(old, new, &route);
        let own = match self.scene.strip_prefix(PREFABS) {
            Some(own) => {
                let known = route.prefabs.iter().find(|(old, _)| old == own);
                known.map(|(_, new)| format!("{PREFABS}{new}"))
            }
            None => route.scenes.get(&self.scene).cloned(),
        };
        let own = own.unwrap_or_else(|| self.scene.clone());
        if own != self.scene || self.project.scene_path(&own) != open {
            self.stay_at(&own)?;
        }
        self.meet_code(&plan);
        if is_block {
            self.meet_blocks();
        }
        for (old, new) in &route.prefabs {
            self.document.relink(old, new);
        }
        if !route.prefabs.is_empty() {
            self.forget_sources();
            self.counted.1 = None;
        }
        if after != before && self.stage.is_some() {
            self.start_stage();
        }
        if swap.is_empty() {
            self.calm()
        } else {
            self.replace(&swap)
        }
    }
}

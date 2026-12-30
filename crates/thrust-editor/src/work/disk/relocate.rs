use super::*;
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
        let long = |path: &mut PathBuf| {
            let rest = path.strip_prefix(&from).map(Path::to_owned);
            if let Ok(rest) = rest {
                *path = if rest.as_os_str().is_empty() {
                    to.clone()
                } else {
                    to.join(rest)
                };
            }
        };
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

    fn keep_places(&mut self, after: &Places, old: &str, new: &str) -> Result<()> {
        let mut settings = self.project.settings.clone();
        let first = moved(text(&settings, "scene"), old, new);
        let moved_homes = after != &self.project.places;
        if first.is_none() && !moved_homes {
            return Ok(());
        }
        if let Some(first) = first {
            self.project.scene = self.project.root.join(&first);
            settings["scene"] = first.into();
        }
        if moved_homes {
            settings[thrust_play::places::SETTING] = after.setting();
        }
        self.project.learn(settings);
        self.project.save_settings()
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
        rename(&from, &to)?;
        if let Some(name) = old.strip_suffix(SCENE_END) {
            let light = self.project.root.join(format!("{name}.light"));
            let goal = new.strip_suffix(SCENE_END).unwrap_or(new);
            if light.is_file() {
                rename(&light, &self.project.root.join(format!("{goal}.light")))?;
            }
        }
        for (name, path) in &route.bare {
            if let Some(value) = self.document.state.materials.get(name) {
                crate::home::write(path, format!("{value:#}\n").as_bytes())?;
            }
        }
        self.keep_places(&after, old, new)?;
        self.follow(old, new, &route);
        self.move_colors(old, new);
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
        self.move_block(&from, &to)?;
        for (old, new) in &route.prefabs {
            self.relink(old, new)?;
        }
        if !route.prefabs.is_empty() {
            self.mend_code(None, &route.prefabs, None)?;
        }
        let ids = [before.id_at("assets", old), after.id_at("assets", new)];
        let inner = !route.assets.is_empty() && !is_within(before.short("assets"), old);
        let folder = inner
            .then_some(ids)
            .filter(|[old, _]| !old.is_empty() && !old.ends_with(".."));
        let swap = Swap::Files {
            folder: folder.map(|[old, new]| (old, new)),
            assets: route.assets,
            scenes: route.scenes,
        };
        if !swap.is_empty() {
            self.replace(&swap)?;
        }
        if after != before && self.stage.is_some() {
            self.start_stage();
        }
        self.steps.fresh = Some(Trace::Moved(old.to_owned(), new.to_owned()));
        Ok(())
    }
}

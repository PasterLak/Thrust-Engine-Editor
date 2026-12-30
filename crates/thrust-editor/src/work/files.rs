use super::*;
use crate::edits::merged;
use crate::project::{PREFABS, file_name, read_materials};
use crate::tongue::Tongue;
use std::sync::mpsc::TryRecvError;

const CROWD: usize = 6;

pub const MATERIAL: &str = "{texture: text, normal: text, arm: text, color: Vec3, roughness: f32, metal: f32, glow: f32, subsurface: f32, tiles: f32, shader: text, height: text, cutout: bool, hair: bool, coat: f32, sheen: f32, brushed: f32, scatter: f32, ior: f32, verge: f32, rooms: Vec2}";

pub fn blank_material() -> Value {
    json!({
        "texture": "", "normal": "", "arm": "", "color": [0.5, 0.5, 0.5],
        "roughness": 0.7, "metal": 0.0, "glow": 0.0, "subsurface": 0.0, "tiles": 1.0, "shader": "",
        "height": "", "cutout": false, "hair": false, "traits": [], "coat": 0.0, "sheen": 0.0, "brushed": 0.0,
        "scatter": 0.0014, "ior": 1.5, "verge": 0.0, "rooms": [0, 0],
    })
}

impl Work {
    pub fn usual(&self, part: &str, field: &str) -> Value {
        let group = if self.selection == 0 { "world" } else { "parts" };
        let kinds = self.catalogue.get(group).and_then(Value::as_array);
        let mut kinds = kinds.into_iter().flatten();
        let blank = if part == "Material" {
            Some(blank_material())
        } else {
            kinds
                .find(|kind| text(kind, "name") == part)
                .and_then(|kind| kind.get("value").cloned())
        };
        blank
            .and_then(|blank| blank.get(field).cloned())
            .unwrap_or(Value::Null)
    }

    pub fn set_project(&mut self, name: &str, value: Value) {
        self.meet_settings();
        self.project.settings[name] = value.clone();
        if name == "name" {
            value
                .as_str()
                .unwrap_or_default()
                .clone_into(&mut self.project.name);
        }
        if let Err(error) = self.project.save_settings() {
            self.tell_trouble(error);
        }
        if name == "imports" {
            let value = self.project.settings.get("imports").cloned();
            self.say(json!({ "do": "imports", "value": value }));
        }
        if name == "keys" {
            let value = self.project.settings.get("keys").cloned();
            self.say(json!({ "do": "keys", "value": value }));
        }
        if matches!(name, "quality" | "light" | "reflections" | "smooth") && self.stage.is_some() {
            self.start_stage();
        }
    }

    pub fn open_scene(&mut self, name: &str) {
        if name == self.scene {
            return;
        }
        if !self.may_leave() {
            return;
        }
        let path = self.project.scene_path(name);
        let seen = crate::saver::print_of(&path);
        let mut document = match Document::open(&path) {
            Ok(document) => document,
            Err(error) => return self.tell(error.message, Mood::Bad),
        };
        self.stop();
        if name.starts_with(PREFABS) {
            if let Some(place) = self.trail.iter().position(|known| known == name) {
                self.trail.truncate(place);
            } else {
                self.trail.push(self.scene.clone());
            }
        } else {
            self.trail.clear();
        }
        document.state.materials = self.document.state.materials.clone();
        match Saver::new(path, seen, &self.project.root, document.state.materials.clone()) {
            Ok(saver) => self.saver = saver,
            Err(error) => return self.tell(error.message, Mood::Bad),
        }
        self.document = document;
        (self.saved, self.ordered) = (0, 0);
        name.clone_into(&mut self.scene);
        self.grab = None;
        self.rename = None;
        self.fold_crowds();
        self.choose(vec![0]);
        self.send_scene();
        if self.is_prefab_open() {
            let root = self.document.state.things.iter().find(|thing| thing.parent == 0);
            self.select(root.map_or(0, |thing| thing.id));
            self.frame_all();
            self.focus();
        }
    }

    pub(super) fn stay_at(&mut self, name: &str) -> Result<()> {
        let path = self.project.scene_path(name);
        let seen = crate::saver::print_of(&path);
        let materials = self.document.state.materials.clone();
        self.saver = Saver::new(path, seen, &self.project.root, materials)?;
        name.clone_into(&mut self.scene);
        Ok(())
    }

    pub fn go_back(&mut self) {
        if let Some(name) = self.trail.last().cloned() {
            let rest = self.trail.len() - 1;
            let trail = self.trail[..rest].to_vec();
            self.open_scene(&name);
            if self.scene == name {
                self.trail = trail;
            }
        }
    }

    pub fn fold_crowds(&mut self) {
        let mut counts = HashMap::new();
        for thing in &self.document.state.things {
            *counts.entry(thing.parent).or_insert(0) += 1;
        }
        counts.remove(&0);
        let crowds = counts.into_iter().filter(|(_, count)| *count > CROWD);
        self.folded = crowds.map(|(id, _)| id).collect();
        self.opened.clear();
        self.bared.clear();
    }

    pub(super) fn unfold(&mut self, id: u32) {
        let mut above = self.document.state.find(id).map_or(0, |thing| thing.parent);
        while above != 0 {
            self.folded.remove(&above);
            above = self.document.state.find(above).map_or(0, |thing| thing.parent);
        }
    }

    pub(super) fn new_scene(&mut self, name: &str, copied: bool) {
        self.save_now();
        self.saver.settle();
        let from = copied.then(|| self.project.scene_path(&self.scene));
        let folder = self.folder_for("scenes");
        let name = inside(&self.project.places.id_at("scenes", &folder), name);
        match self.project.add_scene(&name, from.as_deref()) {
            Ok(name) => {
                self.scenes.push(name.clone());
                self.scenes.sort();
                self.open_scene(&name);
                self.enter(&folder);
                self.reveals.push((Pane::Drawer(Tab::Files), false));
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    pub fn folder_for(&self, top: &str) -> String {
        let places = &self.project.places;
        let own = match places.room(&self.folder) {
            Some(room) if room == top => true,
            Some("assets") => places.kind_of_home(&self.folder).is_none(),
            Some(_) => false,
            None => !self.folder.is_empty() && top != "checks",
        };
        if own && top != "checks" || places.room(&self.folder) == Some(top) {
            self.folder.clone()
        } else {
            places.short(top).to_owned()
        }
    }

    pub(super) fn shelve_materials(&mut self, files: &[PathBuf]) {
        let root = &self.project.root;
        let place = |path: &PathBuf| {
            let name = path.file_name()?.to_str()?.strip_suffix(".json")?.to_owned();
            let folder = path.parent()?.strip_prefix(root).ok()?;
            Some((name, folder.to_string_lossy().replace('\\', "/")))
        };
        self.material_places = files.iter().filter_map(place).collect();
    }

    pub(super) fn start_with(&mut self, name: &str) {
        self.project.scene = self.project.scene_path(name);
        let first = self.project.places.within(&self.project.scene);
        self.set_project("scene", first.into());
        let text = format!("{}: {name}", self.t("scene.first"));
        self.tell(text, Mood::Good);
    }

    pub fn put_material(&mut self, name: &str, value: Value, used: bool) {
        let ids: Vec<_> = self
            .chosen()
            .into_iter()
            .filter(|id| used && self.has_part(*id, "Look"))
            .collect();
        let name = name.to_owned();
        self.edit("", |state| {
            Arc::make_mut(&mut state.materials)
                .entry(name.clone())
                .or_insert(value);
            for id in ids {
                state.change(id, |thing| {
                    if let Some(look) = thing.parts.get_mut("Look") {
                        look["material"] = name.clone().into();
                    }
                });
            }
        });
    }

    pub(super) fn translate(&mut self, language: &str) {
        if !crate::phrases::is_language(language) {
            let text = format!("{language}: {}", self.t("language.name"));
            return self.tell(text, Mood::Bad);
        }
        let mut open = self.pages_unsaved();
        let (scene, state) = (self.project.scene_path(&self.scene), self.document.state.clone());
        let (root, language) = (self.project.root.clone(), language.to_owned());
        let (deliver, answer) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            open.push((scene, state.show().to_string()));
            let report = crate::phrases::collect(&root, &language, &open);
            drop(deliver.send((language, report)));
        });
        self.translating = Some(answer);
    }

    pub(super) fn poll_translation(&mut self) -> bool {
        let Some(answer) = &self.translating else {
            return false;
        };
        match answer.try_recv() {
            Ok((language, Ok(report))) => {
                let text = format!(
                    "assets/languages/{language}.txt: {} {}, {} {}",
                    report.fresh,
                    self.t("language.fresh"),
                    report.all,
                    self.t("language.all")
                );
                self.tell(text, Mood::Good);
            }
            Ok((_, Err(error))) => self.tell(error.message, Mood::Bad),
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {}
        }
        self.translating = None;
        true
    }

    pub(super) fn new_material(&mut self, name: &str) {
        let name = file_name(name);
        if self.document.state.materials.contains_key(&name) {
            let text = format!("{name}: {}", self.t("material.taken"));
            return self.tell(text, Mood::Bad);
        }
        let look = self
            .document
            .state
            .find(self.selection)
            .and_then(|thing| thing.parts.get("Look"));
        let mut value = blank_material();
        for (field, own) in look.and_then(Value::as_object).into_iter().flatten() {
            if value.get(field).is_some() {
                value[field] = own.clone();
            }
        }
        let folder = self.folder_for("materials");
        if folder != self.project.places.short("materials") {
            let path = self.project.root.join(&folder).join(format!("{name}.json"));
            if let Err(error) = crate::home::write_through(&path, format!("{value:#}\n").as_bytes()) {
                return self.tell(error.message, Mood::Bad);
            }
            self.material_places.insert(name.clone(), folder.clone());
        }
        self.put_material(&name, value, true);
        self.edit_material(Some(name));
        self.enter(&folder);
        self.reveals.push((Pane::Drawer(Tab::Files), false));
    }

    pub fn edit_material(&mut self, name: Option<String>) {
        self.choose(vec![0]);
        self.material = name;
    }

    pub fn material_value(&self) -> Option<Value> {
        let name = self.material.as_ref()?;
        self.document.state.materials.get(name).cloned()
    }

    pub(super) fn change_material(&mut self, field: &str, value: Value, merge: &str) {
        let Some(name) = self.material.clone() else { return };
        self.edit(merge, |state| {
            if let Some(material) = Arc::make_mut(&mut state.materials).get_mut(&name) {
                material[field] = value;
            }
        });
    }

    pub(super) fn delete_material(&mut self, name: &str) {
        self.edit("", |state| {
            Arc::make_mut(&mut state.materials).remove(name);
        });
        self.material = None;
    }

    pub fn use_material(&mut self, name: &str) {
        let ids: Vec<_> = self
            .chosen()
            .into_iter()
            .filter(|id| self.has_part(*id, "Look"))
            .collect();
        if ids.is_empty() {
            let text = self.t("drawer.paint");
            return self.tell(text, Mood::Bad);
        }
        self.set_fields(&ids, "Look", "material", &name.into(), "");
    }

    pub(super) fn make_script(&mut self, name: &str, recipe: &str, tongue: Tongue) {
        let kind = thrust_play_build::blocks::part_name(&crate::project::slug_of(name));
        let kinds = self.catalogue.get("parts").and_then(Value::as_array);
        let known = kinds.into_iter().flatten().any(|part| text(part, "name") == kind);
        if known || thrust_play_build::of_engine(&kind) {
            let text = format!("{kind}: {}", self.t("script.taken"));
            return self.tell(text, Mood::Bad);
        }
        match self
            .project
            .add_script(&self.folder_for("scripts"), name, recipe, tongue)
        {
            Ok((path, kind)) => {
                self.pending = self.selected().is_some().then_some((kind, self.chosen()));
                self.open_code(&path, 1);
                let text = format!("{}: {name}", self.t("script.made"));
                self.tell(text, Mood::Good);
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    pub(crate) fn give_later(&mut self, kind: String, ids: Vec<u32>) {
        self.pending = Some((kind, ids));
    }

    pub(super) fn give_pending(&mut self) {
        let Some((kind, ids)) = self.pending.take() else {
            return;
        };
        let kinds = self.catalogue.get("parts").and_then(Value::as_array);
        if !kinds.into_iter().flatten().any(|part| text(part, "name") == kind) {
            self.pending = Some((kind, ids));
            return;
        }
        let blank = self.blank(&kind);
        self.edit("", |state| {
            for id in ids {
                state.change(id, |thing| {
                    thing.parts.entry(kind.clone()).or_insert_with(|| blank.clone());
                });
            }
        });
    }

    pub fn own_tongue(&self) -> Option<Tongue> {
        let count = |tongue: &Tongue| {
            self.scripts
                .iter()
                .filter(|(path, _)| Tongue::of(path) == *tongue)
                .count()
        };
        Tongue::ALL
            .into_iter()
            .filter(|tongue| count(tongue) > 0)
            .max_by_key(count)
    }

    pub fn script_list(&self) -> impl Iterator<Item = &(PathBuf, Vec<String>)> {
        self.scripts.iter()
    }

    pub(super) fn look_from(&mut self, yaw: f32, pitch: f32) {
        if self.flat {
            return self.focus();
        }
        (self.flight.yaw, self.flight.pitch) = (yaw, pitch);
        if self.selection == 0 {
            self.through_game = false;
            self.flight.look_at(Vec3::ZERO, 10.0);
        } else {
            self.focus();
        }
    }

    pub fn is_seen(&self) -> bool {
        let hidden = |id: &u32| {
            let parts = self.document.state.find(*id).map(|thing| &thing.parts);
            let looks = ["Look", "Sprite", "Text", "Tiles"].iter();
            let mut looks = looks.filter_map(|kind| parts?.get(*kind)?.get("hidden")?.as_bool());
            looks.any(|hidden| hidden)
        };
        !self.chosen().iter().any(hidden)
    }

    pub fn hide(&mut self, ids: &[u32], hidden: bool) {
        for kind in ["Look", "Sprite", "Text", "Tiles"] {
            let own = ids.iter().copied().filter(|id| {
                let part = self
                    .document
                    .state
                    .find(*id)
                    .and_then(|thing| thing.parts.get(kind));
                let known = part.map(|part| part.get("hidden").and_then(Value::as_bool) == Some(true));
                known.is_some_and(|known| known != hidden)
            });
            let own: Vec<_> = own.collect();
            if !own.is_empty() {
                let merge = format!("hide {:.1}", self.now);
                self.set_fields(&own, kind, "hidden", &hidden.into(), &merge);
            }
        }
    }

    pub(super) fn material_messages(&mut self) {
        let materials = self.document.state.materials.clone();
        for name in materials.keys() {
            let (name, materials) = (name.clone(), materials.clone());
            self.say_later(move || json!({ "do": "material", "name": name, "value": materials.get(&name) }));
        }
    }

    pub fn materials_of(root: &std::path::Path) -> Materials {
        let (known, broken) = read_materials(root);
        let whole = |(name, value)| (name, merged(blank_material(), &value));
        (Arc::new(known.into_iter().map(whole).collect()), broken)
    }
}

use crate::document::Thing;
use crate::home::{read, write};
use crate::library::Cargo;
use crate::project::slug_of;
use crate::view::{degrees, on_plane};
use crate::work::{Mood, Work, local_of, triple};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use thrust_core::math::{Affine3A, EulerRot, Quat, Vec3};
use thrust_core::{Error, Result};
use thrust_wire::{number, numbers};

const DEEPEST: usize = 32;

fn one(name: &str, value: Value) -> Map<String, Value> {
    Map::from_iter([(name.to_owned(), value)])
}

pub fn place_in(above: &Affine3A, global: &Affine3A) -> Value {
    let (scale, turn, position) = (above.inverse() * *global).to_scale_rotation_translation();
    json!({
        "position": triple(position), "rotation": triple(degrees(turn)), "scale": triple(scale),
    })
}

pub fn merged(mut base: Value, own: &Value) -> Value {
    for (field, value) in own.as_object().into_iter().flatten() {
        base[field] = value.clone();
    }
    base
}

pub fn box_of(value: &Value) -> Option<(Affine3A, [Vec3; 2])> {
    let corner = |name: &str| numbers::<3>(value.get(name)).map(Vec3::from);
    let rows = numbers::<12>(value.get("matrix"))?;
    Some((
        Affine3A::from_cols_array(&rows),
        [corner("low")?, corner("high")?],
    ))
}

fn renumber(source: &[Thing], fresh: &[u32]) -> Vec<Thing> {
    let ids: HashMap<_, _> = source
        .iter()
        .map(|thing| thing.id)
        .zip(fresh.iter().copied())
        .collect();
    let copies = source.iter().map(|thing| Thing {
        id: ids[&thing.id],
        parent: ids.get(&thing.parent).copied().unwrap_or(thing.parent),
        parts: thing.parts.clone(),
    });
    copies.collect()
}

pub fn read_prefab(path: &Path) -> Result<Vec<Thing>> {
    let value = read(path)?;
    let things = value.get("things").and_then(Value::as_array);
    let things = things.into_iter().flatten().map(|thing| Thing {
        id: number(thing, "id") as u32,
        parent: number(thing, "parent") as u32,
        parts: thing
            .get("parts")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
    });
    let things: Vec<_> = things.collect();
    if things.is_empty() {
        return Err(Error::new(
            "editor.prefab",
            format!("{} is empty", path.display()),
        ));
    }
    Ok(things)
}

const BUTTONS: i64 = 100;

impl Work {
    pub fn chosen(&self) -> Vec<u32> {
        let all = std::iter::once(self.selection).chain(self.also.iter().copied());
        all.filter(|id| self.document.state.find(*id).is_some()).collect()
    }

    pub fn tops(&self) -> Vec<u32> {
        let order = self.chosen();
        let chosen: HashSet<u32> = order.iter().copied().collect();
        let inside = |id: u32| {
            let mut above = self.document.state.find(id).map_or(0, |thing| thing.parent);
            for _ in 0..DEEPEST {
                if above == 0 {
                    return false;
                }
                if chosen.contains(&above) {
                    return true;
                }
                above = self.document.state.find(above).map_or(0, |thing| thing.parent);
            }
            false
        };
        order.into_iter().filter(|id| !inside(*id)).collect()
    }

    fn families(&self) -> HashSet<u32> {
        self.document.state.families(&self.tops()).into_iter().collect()
    }

    fn spot(&self) -> Vec3 {
        if self.flat {
            return self.flight.from.with_z(0.0);
        }
        let ray = (self.flight.from, self.flight.forward());
        let ground = on_plane(Vec3::Y, Vec3::ZERO, ray).filter(|point| point.distance(ray.0) < 40.0);
        ground.unwrap_or(ray.0 + ray.1 * 8.0)
    }

    pub fn free_name(&self, wanted: &str, taken: &mut HashSet<String>) -> String {
        if taken.is_empty() {
            let things = self.document.state.things.iter();
            taken.extend(things.map(|thing| thing.name().to_owned()));
        }
        let plain = wanted
            .trim_end_matches(|letter: char| letter.is_ascii_digit())
            .trim_end();
        let base = if plain.is_empty() { wanted } else { plain };
        let numbered = (2..).map(|number| format!("{base} {number}"));
        let mut names = std::iter::once(wanted.to_owned()).chain(numbered);
        let name = names.find(|name| !taken.contains(name)).unwrap_or_default();
        taken.insert(name.clone());
        name
    }

    fn add(&mut self, name: &str, more: Map<String, Value>, at: Option<Vec3>, height: f32) {
        let height = if self.flat { 0.0 } else { height };
        let position = at.unwrap_or_else(|| self.spot()) + Vec3::Y * height;
        let id = self.document.fresh_id();
        let mut place = self.blank("Place");
        place["position"] = triple(position);
        let mut parts = Map::new();
        let name = self.free_name(name, &mut HashSet::new());
        parts.insert("Name".into(), json!({ "text": name }));
        parts.insert("Place".into(), place);
        parts.extend(more);
        self.edit("", |state| {
            state.things.push(Arc::new(Thing { id, parent: 0, parts }))
        });
        self.select(id);
    }

    pub fn add_kind(&mut self, kind: &str) {
        let title = self.word("add", kind);
        match kind {
            "Square" | "Circle" | "Triangle" => {
                let mut sprite = self.blank("Sprite");
                sprite["figure"] = kind.into();
                sprite["color"] = json!([1.0, 0.55, 0.25]);
                self.add(&title, one("Sprite", sprite), None, 0.0);
            }
            "text" => {
                let mut text = self.blank("Text");
                text["words"] = self.t("add.words").into();
                text["on_screen"] = (!self.flat).into();
                let at = (!self.flat).then_some(Vec3::ZERO);
                self.add(&title, one("Text", text), at, 0.0);
            }
            "button" => {
                let (mut sprite, mut text) = (self.blank("Sprite"), self.blank("Text"));
                sprite["figure"] = "Rounded".into();
                sprite["color"] = json!([1.0, 0.55, 0.25]);
                sprite["layer"] = BUTTONS.into();
                text["words"] = self.t("add.play").into();
                text["size"] = 0.5.into();
                text["layer"] = (BUTTONS + 1).into();
                (sprite["on_screen"], text["on_screen"]) = (true.into(), true.into());
                let mut parts = one("Sprite", sprite);
                parts.insert("Text".into(), text);
                parts.insert("Press".into(), self.blank("Press"));
                self.add(&title, parts, Some(Vec3::ZERO), 0.0);
                self.set_field(self.selection, "Place", "scale", json!([3.0, 1.0, 1.0]), "");
            }
            "sparks" => {
                let sparks = self.blank("Sparks");
                self.add(&title, one("Sparks", sparks), None, 0.0);
            }
            "tiles" => {
                let mut tiles = self.blank("Tiles");
                tiles["map"] = "00000000".into();
                tiles["color"] = json!([0.36, 0.66, 0.36]);
                let mut parts = one("Tiles", tiles);
                let mut body = self.blank("Body");
                body["motion"] = "Fixed".into();
                parts.insert("Body".into(), body);
                self.add(&title, parts, None, 0.0);
            }
            "person" => {
                let mut parts = one("Person", self.blank("Person"));
                parts.insert("Body".into(), self.blank("Body"));
                self.add(&title, parts, None, 0.0);
            }
            "empty" => self.add(&title, Map::new(), None, 0.0),
            "lamp" => self.add(&title, one("Lamp", self.blank("Lamp")), None, 2.5),
            "camera" => self.add(&title, one("Camera", self.blank("Camera")), None, 1.7),
            "sound" => self.add(&title, one("Sound", self.blank("Sound")), None, 1.0),
            shape => {
                let mut look = self.blank("Look");
                look["shape"] = shape.into();
                let height = if shape == "Plane" { 0.0 } else { 0.5 };
                self.add(&title, one("Look", look), None, height);
            }
        }
    }

    pub fn put_cargo(&mut self, cargo: Cargo, at: Option<Vec3>) {
        let title = |path: &str| {
            let file = path.rsplit('/').next().unwrap_or(path);
            file.split('.').next().unwrap_or(file).replace('_', " ")
        };
        match cargo {
            Cargo::Model(path) => {
                let mut look = self.blank("Look");
                look["shape"] = "Model".into();
                look["model"] = path.clone().into();
                self.add(&title(&path), one("Look", look), at, 0.0);
            }
            Cargo::Sound(path) => {
                let mut sound = self.blank("Sound");
                sound["file"] = path.clone().into();
                self.add(&title(&path), one("Sound", sound), at, 1.0);
            }
            Cargo::Texture(path) if self.flat => {
                let mut sprite = self.blank("Sprite");
                sprite["picture"] = path.clone().into();
                sprite["layer"] = self.top_layer().into();
                let [wide, high] = self.aspect_of(&path);
                self.add(&title(&path), one("Sprite", sprite), at, 0.0);
                let scale = crate::work::triple(Vec3::new(wide, high, 1.0));
                self.set_field(self.selection, "Place", "scale", scale, "");
            }
            Cargo::Texture(path) => {
                let chosen = self.chosen().into_iter();
                let painted: Vec<_> = chosen.filter(|id| self.has_part(*id, "Look")).collect();
                if painted.is_empty() {
                    let text = self.t("drawer.paint");
                    self.tell(text, Mood::Bad);
                } else {
                    let merge = format!("paint {} {path}", self.document.changes);
                    self.set_fields(&painted, "Look", "texture", &path.into(), &merge);
                    self.set_fields(&painted, "Look", "color", &json!([1.0, 1.0, 1.0]), &merge);
                    self.set_fields(&painted, "Look", "material", &"".into(), &merge);
                }
            }
            Cargo::Set(name) => {
                let map = |kind: &str| format!("textures/{name}/{kind}.jpg");
                let maps = json!({
                    "texture": map("albedo"), "normal": map("normal"), "arm": map("arm"),
                    "color": [1.0, 1.0, 1.0], "roughness": 1.0,
                });
                let value = merged(crate::work::blank_material(), &maps);
                self.put_material(&name, value, true);
                let text = format!("{}: {}", self.t("material.made"), name.replace('_', " "));
                self.tell(text, Mood::Good);
            }
            Cargo::Material(name) => self.use_material(&name),
            Cargo::Part(name) => self.act(crate::work::Act::AddPart(name)),
            Cargo::Prefab(path) => match read_prefab(&path) {
                Ok(things) => self.put_prefab(&things, at),
                Err(error) => self.tell(error.message, Mood::Bad),
            },
            Cargo::Library(_) | Cargo::Files(_) => {
                let aim = crate::library::Aim::Spot(at.map(|at| at.to_array()));
                self.fetch(cargo, aim);
            }
            Cargo::Scene(name) => self.act(crate::work::Act::OpenScene(name)),
            Cargo::Folder(path) => self.enter(&path),
            Cargo::Thing(id) => {
                if let Some(at) = at {
                    self.move_thing(id, at);
                }
            }
            Cargo::Color(color) => {
                let ids = self.chosen();
                self.set_fields(&ids, "Look", "color", &json!(color), "");
            }
        }
    }

    pub fn has_part(&self, id: u32, part: &str) -> bool {
        let thing = self.document.state.find(id);
        thing.is_some_and(|thing| thing.parts.contains_key(part))
    }

    fn put(&mut self, source: &[Thing], shift: Vec3) {
        self.put_all(source, &[shift]);
    }

    fn put_all(&mut self, source: &[Thing], shifts: &[Vec3]) {
        let mut names = HashSet::new();
        let mut tops = Vec::new();
        let mut copies = Vec::with_capacity(source.len() * shifts.len());
        for shift in shifts {
            self.renew(source, *shift, &mut names, &mut tops, &mut copies);
        }
        self.edit("", |state| state.things.extend(copies));
        self.choose(tops);
    }

    fn renew(
        &mut self,
        source: &[Thing],
        shift: Vec3,
        names: &mut HashSet<String>,
        tops: &mut Vec<u32>,
        copies: &mut Vec<Arc<Thing>>,
    ) {
        let fresh: Vec<_> = source.iter().map(|_| self.document.fresh_id()).collect();
        let inside: HashSet<_> = fresh.iter().copied().collect();
        for mut copy in renumber(source, &fresh) {
            if !inside.contains(&copy.parent) {
                tops.push(copy.id);
                if self.document.state.find(copy.parent).is_none() {
                    copy.parent = 0;
                }
                let name = self.free_name(copy.name(), names);
                copy.parts.insert("Name".into(), json!({ "text": name }));
                if let Some(place) = copy.parts.get_mut("Place") {
                    let [position, ..] = local_of(place);
                    place["position"] = triple(position + shift);
                }
            }
            copies.push(Arc::new(copy));
        }
    }

    pub fn repeat(&mut self, shifts: &[Vec3]) {
        let family = self.families();
        let things = self.document.state.things.iter();
        let source: Vec<_> = things
            .filter(|thing| family.contains(&thing.id))
            .map(|thing| Thing::clone(thing))
            .collect();
        if !source.is_empty() && !shifts.is_empty() {
            self.put_all(&source, shifts);
        }
    }

    pub fn duplicate(&mut self) {
        self.duplicate_by(Vec3::X);
    }

    pub fn duplicate_here(&mut self) {
        self.duplicate_by(Vec3::ZERO);
    }

    fn duplicate_by(&mut self, shift: Vec3) {
        let family = self.families();
        let things = self.document.state.things.iter();
        let source: Vec<_> = things
            .filter(|thing| family.contains(&thing.id))
            .map(|thing| Thing::clone(thing))
            .collect();
        if !source.is_empty() {
            self.put(&source, shift);
        }
    }

    fn lifted(&self) -> Vec<Thing> {
        let (family, tops) = (self.families(), self.tops());
        let things = self.document.state.things.iter();
        let chosen = things.filter(|thing| family.contains(&thing.id));
        chosen
            .map(|thing| {
                let mut copy = Thing::clone(thing);
                if tops.contains(&copy.id) {
                    copy.parent = 0;
                    if thing.parent != 0 && copy.parts.contains_key("Place") {
                        let place = place_in(&Affine3A::IDENTITY, &self.still(thing.id));
                        copy.parts.insert("Place".into(), place);
                    }
                }
                copy
            })
            .collect()
    }

    pub fn copy(&mut self) {
        let copies = self.lifted();
        if !copies.is_empty() {
            self.copies = copies;
        }
    }

    pub fn paste(&mut self) {
        let copies = std::mem::take(&mut self.copies);
        if !copies.is_empty() {
            self.put(&copies, Vec3::X);
        }
        self.copies = copies;
    }

    pub fn has_copies(&self) -> bool {
        !self.copies.is_empty()
    }

    fn put_prefab(&mut self, things: &[Thing], at: Option<Vec3>) {
        let at = at.unwrap_or_else(|| self.spot());
        self.put(things, at);
    }

    pub fn save_prefab(&mut self) {
        let mut things = self.lifted();
        let first = things.iter().find(|thing| thing.parent == 0);
        let Some((name, place)) = first.map(|thing| (thing.name().to_owned(), thing.parts.get("Place")))
        else {
            return;
        };
        let middle = place.map_or(Vec3::ZERO, |place| local_of(place)[0]) * Vec3::new(1.0, 0.0, 1.0);
        for thing in things.iter_mut().filter(|thing| thing.parent == 0) {
            if let Some(place) = thing.parts.get_mut("Place") {
                place["position"] = triple(local_of(place)[0] - middle);
            }
        }
        let folder = self.project.root.join("prefabs");
        let slug = slug_of(&name);
        let mut names = std::iter::once(slug.clone()).chain((2..).map(|number| format!("{slug}_{number}")));
        let path = names.find_map(|name| {
            let path = folder.join(format!("{name}.json"));
            (!path.exists()).then_some(path)
        });
        let list: Vec<_> = things
            .iter()
            .map(|thing| json!({ "id": thing.id, "parent": thing.parent, "parts": thing.parts }))
            .collect();
        let text = format!("{:#}\n", json!({ "version": 1, "name": name, "things": list }));
        let Some(path) = path else { return };
        match write(&path, text.as_bytes()) {
            Ok(()) => {
                let text = format!("{}: {name}", self.t("prefab.saved"));
                self.tell(text, Mood::Good);
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    pub fn set_parent(&mut self, parent: u32) {
        let above = if parent == 0 {
            Affine3A::IDENTITY
        } else {
            self.still(parent)
        };
        let moved: Vec<_> = self
            .tops()
            .into_iter()
            .filter(|id| !self.document.state.family(*id).contains(&parent))
            .map(|id| (id, place_in(&above, &self.still(id))))
            .collect();
        self.edit("", |state| {
            for (id, place) in moved {
                state.change(id, |thing| {
                    thing.parent = parent;
                    if thing.parts.contains_key("Place") {
                        thing.parts.insert("Place".into(), place);
                    }
                });
            }
        });
    }

    pub fn delete(&mut self) {
        let family = self.families();
        self.edit("", |state| {
            state.things.retain(|thing| !family.contains(&thing.id))
        });
        self.select(0);
    }

    pub fn camera_here(&mut self) {
        let things = self.document.state.things.iter();
        let active = |thing: &&Arc<Thing>| {
            let camera = thing.parts.get("Camera");
            camera.and_then(|camera| camera.get("active")?.as_bool()) == Some(true)
        };
        let Some(id) = things.filter(active).map(|thing| thing.id).next() else {
            return;
        };
        let turn = Quat::from_euler(EulerRot::YXZ, self.flight.yaw, self.flight.pitch, 0.0);
        let (position, rotation) = (triple(self.flight.from), triple(degrees(turn)));
        self.edit("", |state| {
            state.change(id, |thing| {
                if let Some(place) = thing.parts.get_mut("Place") {
                    place["position"] = position;
                    place["rotation"] = rotation;
                }
            });
        });
        self.select(id);
    }

    pub fn frame_all(&mut self) {
        let things = self.document.state.things.iter();
        let placed = things.filter(|thing| thing.parts.contains_key("Place"));
        let mut span = [Vec3::INFINITY, Vec3::NEG_INFINITY];
        for thing in placed {
            let center = Vec3::from(self.global(thing.id).translation);
            span = [span[0].min(center), span[1].max(center)];
        }
        let [low, high] = span;
        if low.is_finite() && high.is_finite() {
            self.through_game = false;
            self.flight
                .look_at((low + high) * 0.5, ((high - low).length() * 0.5).max(3.0));
        }
    }

    pub fn focus(&mut self) {
        self.through_game = false;
        self.focusing = self.selection != 0 && number(&self.live, "id") as u32 != self.selection;
        if self.focusing {
            return;
        }
        let mut boxes = vec![(self.global(self.selection), self.bounds())];
        let others = self.live.get("others").and_then(Value::as_array);
        boxes.extend(others.into_iter().flatten().filter_map(box_of));
        let mut span = [Vec3::INFINITY, Vec3::NEG_INFINITY];
        for (matrix, [low, high]) in boxes {
            for corner in 0..8 {
                let side = Vec3::from_array([1, 2, 4].map(|bit| f32::from(u8::from(corner & bit != 0))));
                let point = matrix.transform_point3(low + (high - low) * side);
                span = [span[0].min(point), span[1].max(point)];
            }
        }
        let [low, high] = span;
        let least = if self.flat { 1.5 } else { 0.0 };
        self.flight
            .look_at((low + high) * 0.5, ((high - low).length() * 0.5).max(least));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_keep_their_family_and_forget_nothing() {
        let thing = |id, parent| Thing {
            id,
            parent,
            parts: Map::new(),
        };
        let copies = renumber(&[thing(4, 9), thing(7, 4)], &[20, 21]);
        assert_eq!((copies[0].id, copies[0].parent), (20, 9));
        assert_eq!((copies[1].id, copies[1].parent), (21, 20));
    }

    #[test]
    fn a_place_inside_a_turned_parent_gives_the_same_global_place() {
        let above = Affine3A::from_rotation_translation(Quat::from_rotation_y(1.0), Vec3::new(3.0, 1.0, 0.0));
        let global = Affine3A::from_translation(Vec3::new(-2.0, 0.5, 6.0));
        let place = place_in(&above, &global);
        let [position, rotation, scale] = local_of(&place);
        let again = above * crate::view::matrix(position, rotation, scale);
        assert!((Vec3::from(again.translation) - Vec3::from(global.translation)).length() < 0.01);
    }
}

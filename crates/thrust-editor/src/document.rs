use crate::links::Link;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use thrust_core::{Error, Result};
use thrust_play::copies::{Prefabs, home_of, is_prefab};

const MOST_STEPS: usize = 300;
const MERGE: f64 = 1.0;
pub const STROKE: &str = "stroke ";
const VERSION: u64 = 1;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Thing {
    pub id: u32,
    pub parent: u32,
    pub parts: Map<String, Value>,
    pub link: Option<Link>,
    pub order: Vec<String>,
}

#[derive(Clone, Default)]
struct Index(Arc<HashMap<u32, u32>>, bool);

pub fn fresh_edition() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

#[derive(Clone, Default)]
pub struct State {
    pub things: Vec<Arc<Thing>>,
    pub world: Arc<Map<String, Value>>,
    pub materials: Arc<Map<String, Value>>,
    index: Index,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Added,
    Removed,
    Changed,
    World,
    Material,
    Order,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    pub kind: Kind,
    pub name: String,
    pub part: String,
    pub more: usize,
}

struct Step {
    state: State,
    note: Note,
    order: u64,
}

pub struct Document {
    pub state: State,
    undo: Vec<Step>,
    redo: Vec<Step>,
    last: (String, f64),
    next: u32,
    pub changes: u64,
    pub edition: u64,
}

impl Thing {
    pub fn show(&self) -> Value {
        let mut value = json!({ "id": self.id, "parent": self.parent, "parts": self.parts });
        if let Some(link) = &self.link {
            value["link"] = link.show();
        }
        if !self.order.is_empty() {
            value["order"] = json!(self.order);
        }
        value
    }

    pub fn name(&self) -> &str {
        let name = self.parts.get("Name").and_then(|name| name.get("text"));
        name.and_then(Value::as_str).unwrap_or_default()
    }

    pub fn said(&self) -> &str {
        let words = self.parts.get("Text").and_then(|text| text.get("words"));
        let mut lines = words.and_then(Value::as_str).unwrap_or_default().lines();
        lines.find(|line| !line.trim().is_empty()).map_or("", str::trim)
    }
}

fn set_message(thing: &Thing) -> Value {
    let mut message = thing.show();
    message["do"] = "set".into();
    message
}

fn loses(before: &Value, after: &Value) -> bool {
    let mut fields = before.as_object().into_iter().flatten();
    fields.any(|(field, _)| after.get(field).is_none())
}

fn change_message(old: &Thing, new: &Thing) -> Option<Value> {
    let mut parts = Map::new();
    for (name, value) in &new.parts {
        match (old.parts.get(name), value) {
            (Some(before), after) if before == after => {}
            (Some(Value::Object(before)), Value::Object(after)) if !loses(&old.parts[name], value) => {
                let fields = after
                    .iter()
                    .filter(|(field, value)| before.get(*field) != Some(value));
                let fields: Map<_, _> = fields
                    .map(|(field, value)| (field.clone(), value.clone()))
                    .collect();
                parts.insert(name.clone(), Value::Object(fields));
            }
            _ => {
                parts.insert(name.clone(), value.clone());
            }
        }
    }
    let lost = |name: &&String| {
        new.parts
            .get(*name)
            .is_none_or(|after| loses(&old.parts[*name], after))
    };
    let gone: Vec<_> = old.parts.keys().filter(lost).collect();
    if parts.is_empty() && gone.is_empty() && old.parent == new.parent {
        return None;
    }
    Some(json!({ "do": "set", "id": new.id, "parent": new.parent, "parts": parts, "gone": gone }))
}

fn same_order(old: &State, new: &State) -> bool {
    let mut pairs = old.things.iter().zip(&new.things);
    old.things.len() == new.things.len() && pairs.all(|(old, new)| old.id == new.id)
}

fn same_links(old: &State, new: &State) -> bool {
    let mut pairs = old.things.iter().zip(&new.things);
    pairs.all(|(old, new)| Arc::ptr_eq(old, new) || (old.link == new.link && old.order == new.order))
}

pub fn differences(old: &State, new: &State) -> Vec<Value> {
    let mut messages = Vec::new();
    let same_order = same_order(old, new);
    if same_order {
        for (old, thing) in old.things.iter().zip(&new.things) {
            if !Arc::ptr_eq(old, thing) {
                messages.extend(change_message(old, thing));
            }
        }
    }
    let lists = if same_order {
        [&[][..]; 2]
    } else {
        [&old.things[..], &new.things[..]]
    };
    let known: HashMap<_, _> = lists[1].iter().map(|thing| (thing.id, thing)).collect();
    for thing in lists[0] {
        if !known.contains_key(&thing.id) {
            messages.push(json!({ "do": "remove", "id": thing.id }));
        }
    }
    let before: HashMap<_, _> = lists[0].iter().map(|thing| (thing.id, thing)).collect();
    for thing in lists[1] {
        match before.get(&thing.id) {
            Some(old) if Arc::ptr_eq(old, thing) => {}
            Some(old) => messages.extend(change_message(old, thing)),
            None => messages.push(set_message(thing)),
        }
    }
    if !Arc::ptr_eq(&old.world, &new.world) {
        for (name, value) in new.world.iter() {
            if old.world.get(name) != Some(value) {
                if old.world.get(name).is_some_and(|before| loses(before, value)) {
                    messages.push(json!({ "do": "world", "name": name, "value": null }));
                }
                messages.push(json!({ "do": "world", "name": name, "value": value }));
            }
        }
        for name in old.world.keys().filter(|name| !new.world.contains_key(*name)) {
            messages.push(json!({ "do": "world", "name": name, "value": null }));
        }
    }
    if !Arc::ptr_eq(&old.materials, &new.materials) {
        for (name, value) in new.materials.iter() {
            if old.materials.get(name) != Some(value) {
                messages.push(json!({ "do": "material", "name": name, "value": value }));
            }
        }
        for name in old
            .materials
            .keys()
            .filter(|name| !new.materials.contains_key(*name))
        {
            messages.push(json!({ "do": "material", "name": name, "value": null }));
        }
    }
    messages
}

fn note_of(old: &State, new: &State, messages: &[Value]) -> Note {
    let first = messages.first().unwrap_or(&Value::Null);
    let id = first.get("id").and_then(Value::as_u64).unwrap_or(0) as u32;
    let thing = new.find(id).or_else(|| old.find(id));
    let named = first.get("name").and_then(Value::as_str);
    let parts = first.get("parts").and_then(Value::as_object);
    let gone = first.get("gone").and_then(Value::as_array);
    let part = parts.and_then(|parts| parts.keys().next().cloned());
    let part = part.or_else(|| gone?.first()?.as_str().map(str::to_owned));
    Note {
        kind: match first.get("do").and_then(Value::as_str) {
            None => Kind::Order,
            Some("remove") => Kind::Removed,
            Some("world") => Kind::World,
            Some("material") => Kind::Material,
            _ if gone.is_none() => Kind::Added,
            _ => Kind::Changed,
        },
        name: thing
            .map_or(named.unwrap_or_default(), |thing| thing.name())
            .to_owned(),
        part: part.unwrap_or_default(),
        more: messages.len().saturating_sub(1),
    }
}

fn read_parts(item: &Value) -> Map<String, Value> {
    let mut parts = item.get("parts").cloned().unwrap_or_default();
    thrust_play::renew(&mut parts);
    match parts {
        Value::Object(parts) => parts,
        _ => Map::new(),
    }
}

impl State {
    pub fn show(&self) -> Value {
        let things: Vec<_> = self.things.iter().map(|thing| thing.show()).collect();
        json!({ "version": VERSION, "world": *self.world, "things": things })
    }

    pub fn read(value: &Value) -> Result<Self> {
        let damaged = |text: &str| Error::new("editor.scene", text);
        let version = value.get("version").and_then(Value::as_u64);
        if version != Some(VERSION) {
            return Err(damaged("the scene has an unknown version"));
        }
        let list = value.get("things").and_then(Value::as_array);
        let mut things: Vec<Arc<Thing>> = Vec::new();
        let mut taken = HashSet::new();
        for item in list.ok_or_else(|| damaged("the scene has no things"))? {
            let number = |name: &str| item.get(name).and_then(Value::as_u64).unwrap_or(0) as u32;
            let thing = Thing {
                id: number("id"),
                parent: number("parent"),
                parts: read_parts(item),
                link: item.get("link").and_then(Link::read),
                order: item
                    .get("order")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|name| Some(name.as_str()?.to_owned()))
                    .collect(),
            };
            if thing.id == 0 || !taken.insert(thing.id) {
                return Err(damaged("two things of the scene share an id"));
            }
            things.push(Arc::new(thing));
        }
        let world = value.get("world").and_then(Value::as_object);
        Ok(Self {
            things,
            world: Arc::new(world.cloned().unwrap_or_default()),
            materials: Arc::default(),
            index: Index::default(),
        })
    }

    fn place_of(&self, id: u32) -> Option<usize> {
        let known = self.index.0.get(&id).map(|place| *place as usize);
        let holds = |place: &usize| self.things.get(*place).is_some_and(|thing| thing.id == id);
        if self.index.0.len() == self.things.len() && known.is_none() && self.index.1 {
            return None;
        }
        known
            .filter(holds)
            .or_else(|| self.things.iter().position(|thing| thing.id == id))
    }

    fn settle(&mut self) {
        let fits =
            |(place, thing): (usize, &Arc<Thing>)| self.index.0.get(&thing.id) == Some(&(place as u32));
        if self.index.0.len() != self.things.len() || !self.things.iter().enumerate().all(fits) {
            let places = self.things.iter().enumerate();
            let places = places.map(|(place, thing)| (thing.id, place as u32)).collect();
            self.index.0 = Arc::new(places);
        }
        self.index.1 = true;
    }

    pub fn find(&self, id: u32) -> Option<&Arc<Thing>> {
        self.place_of(id).map(|place| &self.things[place])
    }

    pub fn change(&mut self, id: u32, work: impl FnOnce(&mut Thing)) {
        if let Some(place) = self.place_of(id) {
            work(Arc::make_mut(&mut self.things[place]));
        }
    }

    pub fn face_cameras(&mut self) {
        for thing in &mut self.things {
            if thing.parent == 0 && thing.parts.contains_key("Camera") {
                let place = Arc::make_mut(thing).parts.get_mut("Place");
                if let Some(place) = place.and_then(Value::as_object_mut) {
                    let away = place
                        .get("position")
                        .and_then(|position| position.get(2)?.as_f64());
                    place.insert("position".into(), json!([0.0, 0.0, away.unwrap_or(10.0)]));
                    place.insert("rotation".into(), json!([0.0, 0.0, 0.0]));
                }
            }
        }
    }

    pub fn relink(&mut self, old: &str, new: &str) -> bool {
        let mut changed = false;
        for thing in &mut self.things {
            if thing.link.as_ref().is_some_and(|link| link.prefab == old)
                && let Some(link) = &mut Arc::make_mut(thing).link
            {
                new.clone_into(&mut link.prefab);
                changed = true;
            }
        }
        changed
    }

    pub fn family(&self, id: u32) -> Vec<u32> {
        self.families(&[id])
    }

    pub fn families(&self, ids: &[u32]) -> Vec<u32> {
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        for thing in self.things.iter().filter(|thing| thing.parent != 0) {
            children.entry(thing.parent).or_default().push(thing.id);
        }
        let (mut found, mut seen) = (Vec::new(), HashSet::new());
        let mut waiting: Vec<u32> = ids.iter().rev().copied().collect();
        while let Some(id) = waiting.pop() {
            if seen.insert(id) {
                found.push(id);
                waiting.extend(children.get(&id).into_iter().flatten().rev());
            }
        }
        found
    }
}

fn world_of(root: &Path) -> Arc<Map<String, Value>> {
    let read = |path: &Path| -> Option<Value> { serde_json::from_slice(&std::fs::read(path).ok()?).ok() };
    let settings = read(&root.join("thrust.json"));
    let scene = settings
        .as_ref()
        .and_then(|settings| settings.get("scene")?.as_str());
    let scene = scene.and_then(|scene| read(&root.join(scene)));
    let world = scene.as_ref().and_then(|scene| scene.get("world")?.as_object());
    let mut world = world.cloned().unwrap_or_default();
    let flat = world.get("Space").and_then(|space| space.get("flat")?.as_bool());
    if flat != Some(true) {
        world.insert("Studio".into(), show_room());
    }
    Arc::new(world)
}

fn show_room() -> Value {
    json!({
        "on": true, "back": [0.34, 0.35, 0.37], "around": 0.7,
        "light": 1.2, "light_from": [0.4, 1.0, 0.6],
    })
}

pub fn text_of(path: &Path, state: &State) -> String {
    let mut value = state.show();
    if let Some(home) = home_of(path) {
        value = Prefabs::new(home).folded(value);
    }
    if is_prefab(path) {
        let root = state.things.iter().find(|thing| thing.parent == 0);
        value["name"] = root.map_or("", |thing| thing.name()).into();
        if let Some(value) = value.as_object_mut() {
            value.remove("world");
        }
    }
    format!("{value:#}\n")
}

impl Document {
    pub fn new(mut state: State) -> Self {
        state.settle();
        let next = state.things.iter().map(|thing| thing.id).max().unwrap_or(0) + 1;
        Self {
            state,
            undo: Vec::new(),
            redo: Vec::new(),
            last: (String::new(), 0.0),
            next,
            changes: 0,
            edition: fresh_edition(),
        }
    }

    pub fn open(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).map_err(Error::wrap("editor.scene", path.display()))?;
        let value = serde_json::from_str(&text).map_err(Error::wrap("editor.scene", path.display()))?;
        let value = thrust_play::copies::unfolded(path, value);
        let mut state = State::read(&value)?;
        if is_prefab(path)
            && let Some(home) = home_of(path)
        {
            state.world = world_of(home);
        }
        Ok(Self::new(state))
    }

    pub fn newest(&self) -> u32 {
        self.next
    }

    pub fn fresh_id(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }

    pub fn edit(&mut self, merge: &str, now: f64, work: impl FnOnce(&mut State)) -> Vec<Value> {
        let old = self.state.clone();
        self.state.index.1 = false;
        work(&mut self.state);
        self.state.settle();
        let messages = differences(&old, &self.state);
        if messages.is_empty() && same_order(&old, &self.state) && same_links(&old, &self.state) {
            return messages;
        }
        let lasting = merge.starts_with(STROKE) || now - self.last.1 < MERGE;
        let same = !merge.is_empty() && self.last.0 == merge && lasting;
        if !same {
            let note = note_of(&old, &self.state, &messages);
            let order = fresh_edition();
            self.undo.push(Step {
                state: old,
                note,
                order,
            });
            if self.undo.len() > MOST_STEPS {
                self.undo.remove(0);
            }
        }
        self.last = (merge.to_owned(), now);
        self.redo.clear();
        self.changes += 1;
        self.edition = fresh_edition();
        let most = self.state.things.iter().map(|thing| thing.id).max();
        self.next = self.next.max(most.unwrap_or(0) + 1);
        messages
    }

    pub fn amend(&mut self, work: impl FnOnce(&mut State)) -> Vec<Value> {
        let old = self.state.clone();
        self.state.index.1 = false;
        work(&mut self.state);
        self.state.settle();
        self.edition = fresh_edition();
        differences(&old, &self.state)
    }

    pub fn replace(
        &mut self,
        parts: impl Fn(&mut Map<String, Value>) -> bool,
        materials: impl Fn(&mut Map<String, Value>) -> bool,
    ) -> Vec<Value> {
        let old = self.state.clone();
        let mut things: HashMap<*const Thing, Arc<Thing>> = HashMap::new();
        let mut maps: HashMap<*const Map<String, Value>, Arc<Map<String, Value>>> = HashMap::new();
        let steps = self
            .undo
            .iter_mut()
            .chain(&mut self.redo)
            .map(|step| &mut step.state);
        for state in std::iter::once(&mut self.state).chain(steps) {
            for thing in &mut state.things {
                let fresh = things.entry(Arc::as_ptr(thing)).or_insert_with(|| {
                    let mut own = Thing::clone(thing);
                    if parts(&mut own.parts) {
                        Arc::new(own)
                    } else {
                        thing.clone()
                    }
                });
                *thing = fresh.clone();
            }
            let fresh = |map: &Arc<Map<String, Value>>, change: &dyn Fn(&mut Map<String, Value>) -> bool| {
                let mut own = Map::clone(map);
                if change(&mut own) {
                    Arc::new(own)
                } else {
                    map.clone()
                }
            };
            let world = maps.entry(Arc::as_ptr(&state.world));
            state.world = world.or_insert_with(|| fresh(&state.world, &parts)).clone();
            let own = maps.entry(Arc::as_ptr(&state.materials));
            state.materials = own.or_insert_with(|| fresh(&state.materials, &materials)).clone();
        }
        let messages = differences(&old, &self.state);
        if !messages.is_empty() {
            self.last.0.clear();
            self.changes += 1;
            self.edition = fresh_edition();
        }
        messages
    }

    pub fn relink(&mut self, old: &str, new: &str) {
        let steps = self.undo.iter_mut().chain(&mut self.redo);
        let states = steps.map(|step| &mut step.state);
        let changed = states
            .chain([&mut self.state])
            .fold(false, |changed, state| state.relink(old, new) | changed);
        if changed {
            self.changes += 1;
            self.edition = fresh_edition();
        }
    }

    fn travel(&mut self, back: bool) -> Vec<Value> {
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(Step { state, note, order }) = from.pop() else {
            return Vec::new();
        };
        let old = std::mem::replace(&mut self.state, state);
        let messages = differences(&old, &self.state);
        to.push(Step {
            state: old,
            note,
            order,
        });
        self.last.0.clear();
        self.changes += 1;
        self.edition = fresh_edition();
        messages
    }

    pub fn keep(&mut self, merge: &str, now: f64) {
        if self.last.0 == merge {
            self.last.1 = now;
        }
    }

    pub fn cancel(&mut self, merge: &str) -> Vec<Value> {
        if self.last.0 != merge {
            return Vec::new();
        }
        let messages = self.travel(true);
        self.redo.pop();
        messages
    }

    pub fn undo(&mut self) -> Vec<Value> {
        self.travel(true)
    }

    pub fn redo(&mut self) -> Vec<Value> {
        self.travel(false)
    }

    pub fn notes(&self) -> impl Iterator<Item = &Note> {
        self.undo
            .iter()
            .chain(self.redo.iter().rev())
            .map(|step| &step.note)
    }

    pub fn orders(&self) -> [Option<u64>; 2] {
        [&self.undo, &self.redo].map(|steps| steps.last().map(|step| step.order))
    }

    pub fn place(&self) -> usize {
        self.undo.len()
    }

    pub fn jump(&mut self, place: usize) -> Vec<Value> {
        let place = place.min(self.undo.len() + self.redo.len());
        let mut messages = Vec::new();
        while self.undo.len() != place {
            messages.extend(self.travel(self.undo.len() > place));
        }
        messages
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefab_alone_stands_before_a_calm_background_that_is_not_saved() {
        let folder = std::env::temp_dir().join(format!("thrust-show-room-{}", std::process::id()));
        let put = |name: &str, text: &str| {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        };
        put("thrust.json", r#"{ "scene": "scenes/main.scene.json" }"#);
        let scene = |world: &str| {
            let text = format!(r#"{{ "version": 1, "world": {world}, "things": [] }}"#);
            put("scenes/main.scene.json", &text);
        };
        let thing = r#"{ "id": 1, "parent": 0, "parts": { "Name": { "text": "Hat" } } }"#;
        let hat = put(
            "prefabs/hat.json",
            &format!(r#"{{ "version": 1, "name": "Hat", "things": [{thing}] }}"#),
        );
        scene(r#"{ "Studio": { "on": true, "back": [1, 1, 1], "pit_glow": 1 } }"#);
        let open = Document::open(&hat).unwrap();
        assert_eq!(open.state.world["Studio"], show_room());
        assert!(!text_of(&hat, &open.state).contains("Studio"));
        scene(r#"{ "Space": { "flat": true } }"#);
        assert!(!Document::open(&hat).unwrap().state.world.contains_key("Studio"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[derive(Default)]
    struct Mirror {
        things: HashMap<u64, (Value, Map<String, Value>)>,
        maps: [Map<String, Value>; 2],
    }

    impl Mirror {
        fn hear(&mut self, messages: &[Value]) {
            for message in messages {
                let id = message["id"].as_u64().unwrap_or(0);
                match message["do"].as_str().unwrap() {
                    "remove" => assert!(self.things.remove(&id).is_some()),
                    "set" => {
                        let own = self.things.entry(id).or_default();
                        own.0 = message["parent"].clone();
                        for name in message["gone"].as_array().into_iter().flatten() {
                            own.1.remove(name.as_str().unwrap());
                        }
                        for (name, part) in message["parts"].as_object().unwrap() {
                            let known = own.1.entry(name.clone()).or_insert_with(|| json!({}));
                            for (field, value) in part.as_object().unwrap() {
                                known[field] = value.clone();
                            }
                        }
                    }
                    kind => {
                        let map = &mut self.maps[usize::from(kind == "material")];
                        let name = message["name"].as_str().unwrap();
                        if kind == "material" || message["value"].is_null() {
                            map.remove(name);
                        }
                        for (field, value) in message["value"].as_object().into_iter().flatten() {
                            let known = map.entry(name).or_insert_with(|| json!({}));
                            known[field] = value.clone();
                        }
                    }
                }
            }
        }

        fn agrees(&self, state: &State) {
            assert_eq!(self.things.len(), state.things.len());
            for thing in &state.things {
                let (parent, parts) = &self.things[&u64::from(thing.id)];
                assert_eq!(*parent, thing.parent);
                for (name, part) in &thing.parts {
                    for (field, value) in part.as_object().unwrap() {
                        assert_eq!(parts[name][field], *value);
                    }
                    assert!(!loses(&parts[name], part), "{name} keeps an old field");
                }
                assert_eq!(parts.len(), thing.parts.len());
            }
            assert_eq!(self.maps, [(*state.world).clone(), (*state.materials).clone()]);
        }
    }

    #[test]
    fn the_running_scene_follows_every_edit_and_every_way_back() {
        let mut seed = 77u32;
        let mut dice = move |sides: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed % sides
        };
        for _ in 0..60 {
            let mut document = Document::new(State::default());
            let mut mirror = Mirror::default();
            for step in 0..120 {
                let messages = match dice(10) {
                    0 | 1 => document.undo(),
                    2 => document.redo(),
                    3 => document.jump(dice(40) as usize),
                    _ => {
                        let fresh = document.fresh_id();
                        let merge = ["", "drag"][dice(2) as usize];
                        document.edit(merge, f64::from(step) * 0.2, |state| {
                            for _ in 0..=dice(3) {
                                random_edit(state, fresh, &mut dice);
                            }
                        })
                    }
                };
                mirror.hear(&messages);
                mirror.agrees(&document.state);
                let read = State::read(&document.state.show()).unwrap();
                assert_eq!(read.show(), document.state.show());
            }
        }
    }

    fn random_edit(state: &mut State, fresh: u32, dice: &mut impl FnMut(u32) -> u32) {
        let count = state.things.len() as u32;
        let place = dice(count.max(1)) as usize;
        let (name, field) = (
            ["Place", "Shape", "Fox"][dice(3) as usize],
            ["x", "y", "z"][dice(3) as usize],
        );
        let value = dice(3);
        match dice(9) {
            0 | 1 if state.find(fresh).is_none() => state.things.push(Arc::new(Thing {
                id: fresh,
                parent: 0,
                parts: json!({ name: { field: value } }).as_object().unwrap().clone(),
                link: None,
                order: Vec::new(),
            })),
            2 if count > 0 => {
                state.things.remove(place);
            }
            3 if count > 0 => state.things.swap(0, place),
            4 => {
                Arc::make_mut(&mut state.world).insert(name.into(), json!({ field: value }));
            }
            5 => {
                Arc::make_mut(&mut state.materials).remove(name);
                Arc::make_mut(&mut state.world).remove(field);
            }
            6 => {
                Arc::make_mut(&mut state.materials).insert(name.into(), json!({ field: value }));
            }
            _ if count > 0 => {
                let thing = Arc::make_mut(&mut state.things[place]);
                match value {
                    0 => drop(thing.parts.remove(name)),
                    1 => drop(thing.parts.insert(name.into(), json!({ field: dice(9) }))),
                    _ => thing.parent = dice(4),
                }
            }
            _ => {}
        }
    }

    fn thing(id: u32, parent: u32, x: f64) -> Arc<Thing> {
        let parts = json!({ "Place": { "position": [x, 0.0, 0.0], "scale": [1.0, 1.0, 1.0] } });
        Arc::new(Thing {
            id,
            parent,
            parts: parts.as_object().unwrap().clone(),
            link: None,
            order: Vec::new(),
        })
    }

    fn move_to(state: &mut State, id: u32, x: f64) {
        state.change(id, |thing| thing.parts["Place"]["position"][0] = x.into());
    }

    #[test]
    fn a_drag_is_one_undo_step_and_sends_only_what_changed() {
        let state = State {
            things: vec![thing(1, 0, 0.0), thing(2, 1, 0.0)],
            ..State::default()
        };
        let mut document = Document::new(state);
        let sent = document.edit("move", 0.0, |state| move_to(state, 1, 1.0));
        assert_eq!(sent.len(), 1);
        assert_eq!(
            sent[0]["parts"],
            json!({ "Place": { "position": [1.0, 0.0, 0.0] } })
        );
        document.edit("move", 0.1, |state| move_to(state, 1, 2.0));
        document.edit("move", 5.0, |state| move_to(state, 1, 3.0));
        assert_eq!(document.undo()[0]["parts"]["Place"]["position"][0], 2.0);
        assert_eq!(document.undo()[0]["parts"]["Place"]["position"][0], 0.0);
        assert!(document.undo().is_empty());
        document.redo();
        assert_eq!(document.redo()[0]["parts"]["Place"]["position"][0], 3.0);
    }

    #[test]
    fn deleted_things_come_back_and_files_survive_a_round_trip() {
        let state = State {
            things: vec![thing(1, 0, 0.0), thing(2, 1, 4.0), thing(3, 0, 0.0)],
            ..State::default()
        };
        let mut document = Document::new(state);
        let family = document.state.family(1);
        assert_eq!(family, [1, 2]);
        let sent = document.edit("", 0.0, |state| {
            state.things.retain(|thing| !family.contains(&thing.id))
        });
        assert_eq!(sent.len(), 2);
        assert_eq!(document.undo().len(), 2);
        let again = State::read(&document.state.show()).unwrap();
        assert_eq!(again.things, document.state.things);
        assert!(State::read(&json!({ "version": 9, "things": [] })).is_err());
    }

    #[test]
    fn things_are_found_after_every_kind_of_change() {
        let things = (1..=40).map(|id| thing(id, id / 2, 0.0)).collect();
        let mut document = Document::new(State {
            things,
            ..State::default()
        });
        document.edit("", 0.0, |state| {
            state.things.remove(3);
            assert!(state.find(4).is_none() && state.find(40).is_some_and(|thing| thing.id == 40));
            state.things.insert(0, thing(50, 0, 1.0));
            state.change(50, |thing| thing.parent = 2);
        });
        let good = |document: &Document| {
            let state = &document.state;
            (0..60).all(|id| {
                let plain = state.things.iter().find(|thing| thing.id == id);
                state.find(id).map(|thing| thing.id) == plain.map(|thing| thing.id)
            })
        };
        assert!(good(&document) && document.state.find(50).unwrap().parent == 2);
        assert!(document.state.family(2).contains(&50));
        document.undo();
        assert!(good(&document) && document.state.find(4).is_some());
        let families = document.state.families(&[20, 5]);
        assert_eq!(families, [20, 40, 5, 10, 21, 11, 22, 23]);
    }
}

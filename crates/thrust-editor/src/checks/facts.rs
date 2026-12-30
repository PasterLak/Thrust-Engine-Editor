use super::files::Files;
use super::{Place, areas};
use crate::document::Thing;
use crate::refs;
use crate::signals;
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use thrust_core::Result;
use thrust_core::math::{Vec2, Vec3};
use thrust_play::rules::{labels, laws, plain, snake};
use thrust_play::split_reference;
use thrust_rules::{Limits, Relation, Rules, Value as Word};
use thrust_wire::{numbers, text};

const NEAR: f32 = 3.0;
const DEEPEST: usize = 32;
const WIDEST: usize = 3;

pub type Uses = Vec<(String, String)>;
pub type Defaults = HashMap<String, Value>;

pub struct Seen {
    pub id: u32,
    pub parent: u32,
    pub word: String,
    pub title: String,
    pub spot: Vec3,
    pub place: Vec2,
    pub size: Vec2,
    pub parts: Map<String, Value>,
}

pub struct Scene<'a> {
    pub name: &'a str,
    pub things: &'a [Arc<Thing>],
    pub world: &'a Map<String, Value>,
}

fn whole(own: &Value, defaults: Option<&Value>) -> Value {
    let (Some(own), Some(Value::Object(known))) = (own.as_object(), defaults) else {
        return own.clone();
    };
    let mut all = known.clone();
    all.extend(own.iter().map(|(name, value)| (name.clone(), value.clone())));
    Value::Object(all)
}

fn vector(thing: &Thing, name: &str, fallback: Vec3) -> Vec3 {
    let place = thing.parts.get("Place").and_then(|place| place.get(name));
    numbers::<3>(place).map_or(fallback, Vec3::from)
}

pub fn seen(things: &[Arc<Thing>], defaults: &Defaults) -> Vec<Seen> {
    let known: HashMap<_, _> = things.iter().map(|thing| (thing.id, thing)).collect();
    let one = |thing: &Arc<Thing>| {
        let mut spot = vector(thing, "position", Vec3::ZERO);
        let mut size = vector(thing, "scale", Vec3::ONE);
        let mut above = thing.parent;
        for _ in 0..DEEPEST {
            let Some(parent) = known.get(&above) else { break };
            let scale = vector(parent, "scale", Vec3::ONE);
            spot = vector(parent, "position", Vec3::ZERO) + spot * scale;
            size *= scale;
            above = parent.parent;
        }
        let name = thing.name();
        let bare = name.trim().is_empty();
        let parts = thing.parts.iter();
        let parts = parts.map(|(part, own)| (part.clone(), whole(own, defaults.get(part))));
        Seen {
            id: thing.id,
            parent: thing.parent,
            word: if bare {
                format!("#{}", thing.id)
            } else {
                plain(name)
            },
            title: if bare {
                format!("#{}", thing.id)
            } else {
                name.to_owned()
            },
            spot,
            place: Vec2::new(spot.x, spot.y),
            size: Vec2::new(size.x, size.y),
            parts: parts.collect(),
        }
    };
    things.iter().map(one).collect()
}

pub struct Said {
    pub name: String,
    pub row: Vec<String>,
}

pub struct Book {
    pub said: Option<Vec<Said>>,
    pub rules: Rules,
    wanted: HashMap<String, (Relation, usize)>,
    pub places: HashMap<String, Place>,
    pub titles: HashMap<String, String>,
    pub used: Uses,
}

impl Book {
    pub fn new(text: &str) -> Result<Self> {
        let mut rules = Rules::new(&labels::read(&laws::without(text)).0, Limits::default())?;
        let missing: Vec<_> = rules.undefined().map(str::to_owned).collect();
        let mut wanted = HashMap::new();
        for name in missing {
            let found = (1..=WIDEST).find_map(|wide| Some((rules.relation(&name, wide).ok()?, wide)));
            if let Some(found) = found {
                wanted.insert(name, found);
            }
        }
        Ok(Self {
            said: None,
            rules,
            wanted,
            places: HashMap::new(),
            titles: HashMap::new(),
            used: Uses::new(),
        })
    }

    pub fn all() -> Result<Self> {
        let mut own = Self::new("")?;
        own.said = Some(Vec::new());
        Ok(own)
    }

    fn wants(&self, name: &str) -> bool {
        self.said.is_some() || self.wanted.contains_key(name)
    }

    fn put(&mut self, name: &str, words: &[&str]) -> Result<()> {
        if let Some(said) = &mut self.said {
            said.push(Said {
                name: name.to_owned(),
                row: words.iter().map(|word| (*word).to_owned()).collect(),
            });
            return Ok(());
        }
        let Some((relation, wide)) = self.wanted.get(name).copied() else {
            return Ok(());
        };
        if wide != words.len() {
            return Ok(());
        }
        let row: Vec<_> = words.iter().map(|word| self.rules.name(word)).collect();
        self.rules.put(relation, &row)
    }

    fn put_number(&mut self, name: &str, word: &str, number: i64) -> Result<()> {
        if self.said.is_some() {
            return self.put(name, &[word, &number.to_string()]);
        }
        if let Some((relation, 2)) = self.wanted.get(name).copied() {
            let row = [self.rules.name(word), Word::Number(number)];
            self.rules.put(relation, &row)?;
        }
        Ok(())
    }

    pub fn take_files(&mut self, files: &Files) -> Result<()> {
        for file in &files.all {
            self.put("file", &[file])?;
        }
        for file in &files.scripts {
            self.put("script_file", &[file])?;
        }
        for file in &files.unused {
            self.put("unused", &[file])?;
        }
        for scene in &files.scenes {
            self.put("scene_file", &[&plain(scene)])?;
        }
        for (who, file) in &files.uses {
            self.put("uses", &[who, file])?;
        }
        for (who, file) in &files.missing {
            self.put("missing", &[who, file])?;
        }
        for prefab in &files.prefabs {
            self.put("prefab_file", &[prefab])?;
        }
        for (who, prefab) in &files.made {
            self.put("makes", &[who, prefab])?;
        }
        for (who, word) in &files.mentions {
            self.put("mentions", &[who, &plain(word)])?;
        }
        let places = files
            .all
            .iter()
            .map(|file| (file.clone(), Place::File(file.clone())));
        self.places.extend(places);
        Ok(())
    }

    pub fn take_scene(&mut self, scene: &Scene, defaults: &Defaults, files: &Files) -> Result<()> {
        let things = seen(scene.things, defaults);
        self.put("scene", &[&plain(scene.name)])?;
        let mut known = HashSet::new();
        for own in &things {
            let place = Place::Thing(scene.name.to_owned(), own.id);
            self.places.entry(own.word.clone()).or_insert(place);
            self.titles
                .entry(own.word.clone())
                .or_insert_with(|| own.title.clone());
            if !known.insert(&own.word) {
                self.put("twice", &[&own.word])?;
            }
            self.put("thing", &[&own.word])?;
            self.take_parts(own, files)?;
        }
        let words: HashMap<_, _> = things.iter().map(|own| (own.id, &own.word)).collect();
        for own in &things {
            if let Some(above) = words.get(&own.parent) {
                self.put("part_of", &[&own.word, above])?;
            }
        }
        if self.wants("near") {
            self.take_near(&things)?;
        }
        if areas::is_flat(scene.world) && (self.wants("area") || self.wants("borders")) {
            let areas = areas::of(&things);
            for (index, area) in areas.inside {
                self.put_number("area", &things[index].word, area.into())?;
            }
            for (index, area) in areas.beside {
                self.put_number("borders", &things[index].word, area.into())?;
            }
        }
        Ok(())
    }

    fn take_near(&mut self, things: &[Seen]) -> Result<()> {
        let mut all: Vec<_> = things.iter().collect();
        all.sort_by(|one, other| one.spot.x.total_cmp(&other.spot.x));
        for (index, own) in all.iter().enumerate() {
            let beside = all[index + 1..].iter();
            for other in beside.take_while(|other| other.spot.x - own.spot.x <= NEAR) {
                if own.spot.distance_squared(other.spot) <= NEAR * NEAR && own.word != other.word {
                    self.put("near", &[&own.word, &other.word])?;
                    self.put("near", &[&other.word, &own.word])?;
                }
            }
        }
        Ok(())
    }

    fn take_parts(&mut self, own: &Seen, files: &Files) -> Result<()> {
        for (part, value) in &own.parts {
            let name = snake(part);
            self.put(&name, &[&own.word])?;
            for (field, value) in value.as_object().into_iter().flatten() {
                self.take_value(&own.word, &format!("{name}_{field}"), value)?;
                if refs::is_named(part, field) || refs::is_reference(value) {
                    let other = plain(split_reference(value.as_str().unwrap_or_default()).0);
                    if !other.is_empty() {
                        self.put("points_at", &[&own.word, &other])?;
                    }
                }
            }
            if part != "Name" && part != "Text" {
                self.take_uses(&own.word, value, files)?;
            }
        }
        let signals = own
            .parts
            .get(signals::PART)
            .and_then(|part| part.get("list")?.as_array());
        for signal in signals.into_iter().flatten() {
            if text(signal, "does") == "Scene" && !text(signal, "what").is_empty() {
                self.put("leads_to", &[&own.word, &plain(text(signal, "what"))])?;
            }
        }
        Ok(())
    }

    fn take_uses(&mut self, word: &str, value: &Value, files: &Files) -> Result<()> {
        match value {
            Value::String(text) => match files.asset(text) {
                Some(Ok(file)) => {
                    self.put("uses", &[word, &file])?;
                    let title = self.titles.get(word).cloned();
                    self.used.push((title.unwrap_or_else(|| word.to_owned()), file));
                    Ok(())
                }
                Some(Err(file)) => self.put("missing", &[word, &file]),
                None => Ok(()),
            },
            Value::Array(list) => list
                .iter()
                .try_for_each(|value| self.take_uses(word, value, files)),
            Value::Object(map) => map
                .values()
                .try_for_each(|value| self.take_uses(word, value, files)),
            _ => Ok(()),
        }
    }

    fn take_value(&mut self, word: &str, name: &str, value: &Value) -> Result<()> {
        let wide = self.wanted.get(name).map(|(_, wide)| *wide);
        let Some(wide) = wide.or(self.said.as_ref().map(|_| 2)) else {
            return Ok(());
        };
        match value {
            Value::Bool(true) if wide == 1 => self.put(name, &[word]),
            Value::Bool(flag) => self.put(name, &[word, if *flag { "yes" } else { "no" }]),
            Value::Number(number) => {
                self.put_number(name, word, number.as_f64().unwrap_or_default().round() as i64)
            }
            Value::String(text) if !text.is_empty() => {
                self.put(name, &[word, &plain(split_reference(text).0)])
            }
            Value::Array(list) if list.iter().all(Value::is_string) => {
                list.iter().try_for_each(|item| self.take_value(word, name, item))
            }
            _ => Ok(()),
        }
    }
}

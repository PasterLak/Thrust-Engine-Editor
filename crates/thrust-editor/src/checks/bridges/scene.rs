use super::Spot;
use super::read::{Kind, Met, formula};
use crate::signals;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use thrust_play::rules::plain;
use thrust_wire::text;

#[derive(Clone, Default)]
pub struct Scenes {
    pub things: BTreeMap<String, BTreeSet<String>>,
    pub places: BTreeMap<String, BTreeSet<String>>,
    pub thinkers: BTreeMap<String, BTreeSet<String>>,
    pub names: BTreeMap<String, String>,
    pub used: Vec<(Spot, Met)>,
    pub words: HashSet<String>,
    pub titles: BTreeMap<String, (String, bool)>,
}

fn met(kind: Kind, name: &str, makes: bool) -> Met {
    Met {
        kind,
        name: name.to_owned(),
        makes,
        ..Met::default()
    }
}

fn holes(text: &str) -> impl Iterator<Item = &str> {
    let pieces = text.split('{').skip(1);
    pieces.filter_map(|piece| Some(piece.split_once('}')?.0.trim()))
}

impl Scenes {
    pub fn read(&mut self, file: &str, whole: &Value) {
        match whole {
            Value::Array(list) => list.iter().for_each(|own| self.read(file, own)),
            Value::Object(all) => {
                self.title(all);
                let name = all.get("Name").and_then(|name| name.get("text")?.as_str());
                if let Some(name) = name {
                    self.thing(file, name, all);
                }
                all.values().for_each(|own| self.read(file, own));
            }
            Value::String(text) if !text.is_empty() => {
                self.words.insert(text.clone());
            }
            _ => {}
        }
    }

    fn title(&mut self, all: &Map<String, Value>) {
        let things = || all.get("things").and_then(Value::as_array).into_iter().flatten();
        let holders: HashSet<_> = things().filter_map(|own| own.get("parent")?.as_u64()).collect();
        for own in things() {
            let Some(parts) = own.get("parts").and_then(Value::as_object) else {
                continue;
            };
            let Some(name) = parts.get("Name").and_then(|name| name.get("text")?.as_str()) else {
                continue;
            };
            let bare = parts.keys().all(|part| matches!(part.as_str(), "Name" | "Place"));
            let holds = own.get("id").and_then(Value::as_u64);
            let folder = bare && holds.is_some_and(|id| holders.contains(&id));
            let title = (name.to_owned(), folder);
            self.titles.entry(plain(name)).or_insert(title);
        }
    }

    fn thing(&mut self, file: &str, name: &str, parts: &Map<String, Value>) {
        let bare = name.trim_end_matches(|letter: char| letter.is_ascii_digit());
        for name in [plain(name), plain(bare)] {
            let known = self.things.entry(name.clone()).or_default();
            known.extend(parts.keys().cloned());
            self.places.entry(name).or_default().insert(file.to_owned());
        }
        let spot = Spot {
            file: file.to_owned(),
            line: 0,
            text: name.to_owned(),
        };
        let mut put = |met: Met| self.used.push((spot.clone(), met));
        if let Some(mind) = parts.get("Mind").map(|own| text(own, "plan"))
            && !mind.is_empty()
        {
            put(met(Kind::Mind, mind, false));
            let known = self.thinkers.entry(mind.to_owned()).or_default();
            known.extend(parts.keys().cloned());
        }
        for value in parts.values() {
            let message = text(value, "message");
            if !message.is_empty() {
                put(met(Kind::Message, message, true));
            }
        }
        if let Some(own) = parts.get("Text") {
            for hole in holes(text(own, "words")) {
                put(met(Kind::Path, hole, false));
            }
        }
        let list = |part: &str, field: &str| parts.get(part).and_then(|own| own.get(field)?.as_array());
        for cue in list("Track", "cues").into_iter().flatten() {
            put(met(Kind::Message, text(cue, "say"), true));
        }
        for line in list("Formulas", "values").into_iter().flatten() {
            let line = line.as_str().unwrap_or_default();
            formula(line).into_iter().for_each(&mut put);
        }
        for signal in list(signals::PART, "list").into_iter().flatten() {
            if text(signal, "does") == "Tell" {
                put(met(Kind::Message, text(signal, "what"), true));
            }
            if text(signal, "does") == "Scene" {
                put(met(Kind::Scene, text(signal, "what"), false));
            }
            if text(signal, "does") == "Set" {
                formula(text(signal, "what")).into_iter().for_each(&mut put);
            }
            match text(signal, "when") {
                "Hear" => put(met(Kind::Message, text(signal, "of"), false)),
                "Becomes" => formula(text(signal, "of")).into_iter().for_each(&mut put),
                _ => {}
            }
            formula(text(signal, "only")).into_iter().for_each(&mut put);
        }
    }
}

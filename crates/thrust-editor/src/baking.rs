use crate::document::Thing;
use crate::home::{read, write};
use crate::work::Work;
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

const SEEN: [&str; 5] = ["Place", "Look", "Lamp", "Land", "Baked"];
const QUIET: [&str; 9] = [
    "Name", "Place", "Look", "Lamp", "Land", "Sound", "Baked", "Body", "Collider",
];

#[derive(Default)]
pub struct Warmth {
    begun: String,
    known: Option<(String, u64, bool)>,
}

fn stands(thing: &Thing) -> bool {
    let fixed = |body: &Value| body.get("motion").and_then(Value::as_str) == Some("Fixed");
    thing.parts.keys().all(|part| QUIET.contains(&part.as_str())) && thing.parts.get("Body").is_none_or(fixed)
}

fn print<'a>(things: impl Iterator<Item = &'a Thing>, worn: impl Fn(&str) -> String) -> String {
    let mut hasher = DefaultHasher::new();
    let lit = |thing: &&Thing| stands(thing) && SEEN[1..].iter().any(|part| thing.parts.contains_key(*part));
    for thing in things.filter(lit) {
        thing.parent.hash(&mut hasher);
        for part in SEEN {
            if let Some(value) = thing.parts.get(part) {
                (part, value.to_string()).hash(&mut hasher);
            }
        }
        let look = thing.parts.get("Look");
        if let Some(name) = look.and_then(|look| look.get("material")?.as_str()) {
            worn(name).hash(&mut hasher);
        }
    }
    format!("{:016x}", hasher.finish())
}

impl Work {
    fn warmth_file(&self) -> PathBuf {
        self.project.root.join(".thrust").join("light.json")
    }

    fn print_now(&self) -> String {
        let state = &self.document.state;
        let worn = |name: &str| state.materials.get(name).map(ToString::to_string);
        print(state.things.iter().map(AsRef::as_ref), |name| {
            worn(name).unwrap_or_default()
        })
    }

    pub fn note_warmth(&mut self) {
        self.warmth.begun = self.print_now();
    }

    pub fn keep_warmth(&mut self) {
        let file = self.warmth_file();
        let mut kept = read(&file)
            .ok()
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({}));
        kept[&self.scene] = self.warmth.begun.clone().into();
        let _ = write(&file, format!("{kept}\n").as_bytes());
        self.warmth.known = None;
    }

    pub fn light_is_old(&mut self) -> bool {
        let edition = self.document.edition;
        if let Some((scene, known, old)) = &self.warmth.known
            && *known == edition
            && *scene == self.scene
        {
            return *old;
        }
        let kept = read(&self.warmth_file()).ok();
        let kept = kept.as_ref().and_then(|kept| kept.get(&self.scene)?.as_str());
        let old = kept.is_some_and(|kept| kept != self.print_now());
        self.warmth.known = Some((self.scene.clone(), edition, old));
        old
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(id: u32, parts: Value) -> Thing {
        Thing {
            id,
            parent: 0,
            parts: parts.as_object().cloned().unwrap(),
            link: None,
            order: Vec::new(),
        }
    }

    #[test]
    fn only_what_stands_still_makes_baked_light_old() {
        let wall = |x: f32| thing(1, json!({ "Place": { "position": [x, 0, 0] }, "Look": {} }));
        let ball = |x: f32| {
            thing(
                2,
                json!({ "Place": { "position": [x, 0, 0] }, "Look": {}, "Body": { "motion": "Free" } }),
            )
        };
        let of = |things: [Thing; 2]| print(things.iter(), |_| String::new());
        let first = of([wall(0.0), ball(0.0)]);
        assert_eq!(first, of([wall(0.0), ball(3.0)]));
        assert_ne!(first, of([wall(1.0), ball(0.0)]));
    }
}

use super::repoint;
use serde_json::{Map, Value, json};

pub fn same(one: &Value, two: &Value) -> bool {
    match (one, two) {
        (Value::Number(one), Value::Number(two)) => one.as_f64() == two.as_f64(),
        (Value::Array(one), Value::Array(two)) => {
            one.len() == two.len() && one.iter().zip(two).all(|(one, two)| same(one, two))
        }
        (Value::Object(one), Value::Object(two)) => {
            let found =
                |(name, value): (&String, &Value)| two.get(name).is_some_and(|other| same(value, other));
            one.len() == two.len() && one.iter().all(found)
        }
        _ => one == two,
    }
}

pub fn fresh_parts(thing: &Value, find: &dyn Fn(u32) -> Option<u32>) -> Map<String, Value> {
    let parts = thing.get("parts").and_then(Value::as_object);
    let mut parts = parts.cloned().unwrap_or_default();
    repoint(&mut parts, find);
    parts
}

#[derive(Default)]
pub struct Change {
    parts: Map<String, Value>,
    whole: Vec<String>,
    gone: Vec<String>,
}

fn words(value: &Value, name: &str) -> Vec<String> {
    let list = value.get(name).and_then(Value::as_array).into_iter().flatten();
    list.filter_map(|word| Some(word.as_str()?.to_owned())).collect()
}

impl Change {
    pub fn between(old: &Map<String, Value>, thing: &Value) -> Self {
        let mut change = Self::default();
        let none = Map::new();
        let new = thing.get("parts").and_then(Value::as_object).unwrap_or(&none);
        for (part, value) in new {
            match (old.get(part), value) {
                (Some(before), value) if same(before, value) => {}
                (Some(Value::Object(before)), Value::Object(after))
                    if before.keys().all(|field| after.contains_key(field)) =>
                {
                    let fields = after
                        .iter()
                        .filter(|(field, value)| before.get(*field).is_none_or(|old| !same(old, value)));
                    let fields: Map<_, _> = fields
                        .map(|(field, value)| (field.clone(), value.clone()))
                        .collect();
                    change.parts.insert(part.clone(), Value::Object(fields));
                }
                (before, value) => {
                    if before.is_some() {
                        change.whole.push(part.clone());
                    }
                    change.parts.insert(part.clone(), value.clone());
                }
            }
        }
        let gone = old.keys().filter(|part| !new.contains_key(*part));
        change.gone = gone.cloned().collect();
        change
    }

    pub fn read(value: &Value) -> Self {
        let parts = value.get("parts").and_then(Value::as_object);
        Self {
            parts: parts.cloned().unwrap_or_default(),
            whole: words(value, "whole"),
            gone: words(value, "gone"),
        }
    }

    pub fn show(self) -> Map<String, Value> {
        let mut out = Map::new();
        if !self.parts.is_empty() {
            out.insert("parts".into(), Value::Object(self.parts));
        }
        for (name, list) in [("whole", self.whole), ("gone", self.gone)] {
            if !list.is_empty() {
                out.insert(name.into(), json!(list));
            }
        }
        out
    }

    pub fn apply(self, parts: &mut Map<String, Value>) {
        for (part, value) in self.parts {
            let whole = self.whole.contains(&part);
            match (parts.get_mut(&part), value) {
                (Some(Value::Object(own)), Value::Object(fields)) if !whole => own.extend(fields),
                (_, value) => {
                    parts.insert(part, value);
                }
            }
        }
        for part in &self.gone {
            parts.remove(part);
        }
    }
}

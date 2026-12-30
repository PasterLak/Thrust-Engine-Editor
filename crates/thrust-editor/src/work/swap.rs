use serde_json::{Map, Value};
use std::collections::HashMap;

const WORDS: [&str; 2] = ["Name", "Text"];

pub enum Swap {
    Material(String, String),
    Part(String, String),
    Shader(String, String),
    Files {
        folder: Option<(String, String)>,
        assets: HashMap<String, String>,
        scenes: HashMap<String, String>,
    },
}

pub fn moved(path: &str, old: &str, new: &str) -> Option<String> {
    let rest = path.strip_prefix(old)?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{new}{rest}"))
}

fn renamed(map: &mut Map<String, Value>, old: &str, new: &str) -> bool {
    if map.contains_key(new) {
        return false;
    }
    let Some(value) = map.remove(old) else {
        return false;
    };
    map.insert(new.to_owned(), value);
    true
}

fn exchanged(value: Option<&mut Value>, old: &str, new: &str) -> bool {
    match value {
        Some(Value::String(text)) if text.trim() == old => {
            new.clone_into(text);
            true
        }
        _ => false,
    }
}

fn led(path: &str, place: usize, old: &str, new: &str) -> Option<String> {
    let mut steps: Vec<_> = path.split('.').collect();
    let step = steps.get_mut(place).filter(|step| step.trim() == old)?;
    *step = new;
    (path.split('.').count() == place + 2).then(|| steps.join("."))
}

fn led_words(words: &str, old: &str, new: &str) -> Option<String> {
    let named = thrust_play::asked(words).filter_map(|path| Some((path, led(path, 1, old, new)?)));
    let named: Vec<_> = named.collect();
    let next = named.iter().fold(words.to_owned(), |words, (path, next)| {
        words.replace(&format!("{{{path}}}"), &format!("{{{next}}}"))
    });
    (!named.is_empty()).then_some(next)
}

fn rewritten(value: Option<&mut Value>, change: impl FnOnce(&str) -> Option<String>) -> bool {
    let Some(Value::String(text)) = value else {
        return false;
    };
    change(text).map(|next| *text = next).is_some()
}

fn each<'a>(value: &'a mut Value, name: &str) -> impl Iterator<Item = &'a mut Value> {
    let list = value.get_mut(name).and_then(Value::as_array_mut);
    list.into_iter().flatten()
}

fn does(signal: &Value, wanted: &str) -> bool {
    signal.get("does").and_then(Value::as_str) == Some(wanted)
}

impl Swap {
    pub fn olds(&self) -> Vec<String> {
        match self {
            Self::Material(old, _) | Self::Part(old, _) | Self::Shader(old, _) => vec![old.clone()],
            Self::Files {
                folder,
                assets,
                scenes,
            } => {
                let assets = match folder {
                    Some((old, _)) => vec![old.clone()],
                    None => assets.keys().cloned().collect(),
                };
                assets.into_iter().chain(scenes.keys().cloned()).collect()
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.olds().is_empty()
    }

    pub fn concerns(&self, text: &str) -> bool {
        self.olds().iter().any(|old| text.contains(old))
    }

    pub fn has_assets(&self) -> bool {
        matches!(self, Self::Files { assets, .. } if !assets.is_empty())
    }

    pub fn asset(&self, path: &str) -> Option<String> {
        let Self::Files { folder, assets, .. } = self else {
            return None;
        };
        let inner = || {
            let (old, new) = folder.as_ref()?;
            moved(path, old, new)
        };
        assets.get(path).cloned().or_else(inner)
    }

    fn scene(&self, value: Option<&mut Value>) -> bool {
        let Self::Files { scenes, .. } = self else {
            return false;
        };
        rewritten(value, |name| scenes.get(name.trim()).cloned())
    }

    pub fn mend_keys(&self, map: &mut Map<String, Value>) -> bool {
        let next = |key: &String| Some((key.clone(), self.asset(key)?));
        let known: Vec<_> = map.keys().filter_map(next).collect();
        known
            .into_iter()
            .fold(false, |changed, (key, next)| renamed(map, &key, &next) | changed)
    }

    fn mend_words(&self, part: &str, value: &mut Value) -> bool {
        match (part, self) {
            ("Press", Self::Files { .. }) => self.scene(value.get_mut("scene")),
            ("Signals", Self::Files { .. }) => each(value, "list")
                .filter(|signal| does(signal, "Scene"))
                .fold(false, |changed, signal| {
                    self.scene(signal.get_mut("what")) | changed
                }),
            ("Signals", Self::Part(old, new)) => each(value, "list")
                .filter(|signal| does(signal, "Set"))
                .fold(false, |changed, signal| {
                    rewritten(signal.get_mut("what"), |what| {
                        let (path, rest) = what.split_at(what.find(['=', '+', '-', '*'])?);
                        Some(led(path, 0, old, new)? + rest)
                    }) | changed
                }),
            ("Track", Self::Part(old, new)) => each(value, "lines").fold(false, |changed, line| {
                exchanged(line.get_mut("part"), old, new) | changed
            }),
            ("Bar", Self::Part(old, new)) => rewritten(value.get_mut("shows"), |path| led(path, 1, old, new)),
            ("Text", Self::Part(old, new)) => {
                rewritten(value.get_mut("words"), |words| led_words(words, old, new))
            }
            _ => false,
        }
    }

    pub fn mend(&self, value: &mut Value) -> bool {
        match (value, self) {
            (Value::Object(map), _) => {
                let mut changed = false;
                for (key, value) in map.iter_mut() {
                    changed |= match (key.as_str(), value, self) {
                        ("parts", Value::Object(parts), _) => self.mend_parts(parts),
                        ("material", Value::String(name), Self::Material(old, new)) if name == old => {
                            name.clone_from(new);
                            true
                        }
                        (_, value, _) => self.mend(value),
                    };
                }
                changed
            }
            (Value::Array(list), _) => list
                .iter_mut()
                .fold(false, |changed, value| self.mend(value) | changed),
            (Value::String(text), Self::Files { .. }) => {
                let next = self.asset(text);
                next.map(|next| *text = next).is_some()
            }
            _ => false,
        }
    }

    pub fn mend_parts(&self, parts: &mut Map<String, Value>) -> bool {
        let mut changed = match self {
            Self::Part(old, new) => renamed(parts, old, new),
            _ => false,
        };
        for (name, value) in parts.iter_mut() {
            changed |= self.mend_words(name, value);
            if !WORDS.contains(&name.as_str()) {
                changed |= self.mend(value);
            }
        }
        changed
    }

    pub fn mend_materials(&self, materials: &mut Map<String, Value>) -> bool {
        match self {
            Self::Material(old, new) => renamed(materials, old, new),
            Self::Files { .. } => materials
                .values_mut()
                .fold(false, |changed, value| self.mend(value) | changed),
            Self::Part(..) => false,
            Self::Shader(old, new) => {
                let mut changed = false;
                for value in materials.values_mut() {
                    if value.get("shader").and_then(Value::as_str) == Some(old) {
                        value["shader"] = new.clone().into();
                        changed = true;
                    }
                }
                changed
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn files(folder: Option<[&str; 2]>, assets: &[[&str; 2]], scenes: &[[&str; 2]]) -> Swap {
        let pair = |own: &[&str; 2]| (own[0].to_owned(), own[1].to_owned());
        Swap::Files {
            folder: folder.map(|own| pair(&own)),
            assets: assets.iter().map(pair).collect(),
            scenes: scenes.iter().map(pair).collect(),
        }
    }

    #[test]
    fn names_change_only_where_they_mean_the_file() {
        let mut scene = json!({ "things": [{ "parts": {
            "Name": { "text": "textures/a.png" },
            "Look": { "texture": "textures/a.png", "model": "textures/a.png.glb", "material": "Gold" },
            "Door": { "speed": 1.0 },
        } }] });
        let asset = files(
            Some(["textures", "pictures/old"]),
            &[["textures/x.png", "y.png"]],
            &[],
        );
        assert!(asset.mend(&mut scene));
        assert!(Swap::Material("Gold".into(), "Brass".into()).mend(&mut scene));
        assert!(Swap::Part("Door".into(), "Gate".into()).mend(&mut scene));
        let parts = &scene["things"][0]["parts"];
        assert_eq!(parts["Name"]["text"], "textures/a.png");
        assert_eq!(parts["Look"]["texture"], "pictures/old/a.png");
        assert_eq!(parts["Look"]["material"], "Brass");
        assert_eq!(parts["Gate"]["speed"], 1.0);
        assert!(!Swap::Part("Door".into(), "Gate".into()).mend(&mut scene));
        assert_eq!(moved("textures/a.png.glb", "textures/a.png", "b"), None);
    }

    #[test]
    fn buttons_and_connections_follow_a_scene() {
        let mut scene = json!({ "things": [{ "parts": {
            "Text": { "words": "Cave" }, "Press": { "scene": "Cave", "message": "Cave" },
            "Signals": { "list": [
                { "does": "Scene", "what": "Cave" }, { "does": "Tell", "what": "Cave" }, { "does": "Scene", "what": "" },
            ] },
        } }] });
        assert!(files(None, &[], &[["Cave", "Deep"]]).mend(&mut scene));
        let parts = &scene["things"][0]["parts"];
        assert_eq!(parts["Press"], json!({ "scene": "Deep", "message": "Cave" }));
        let whats = [0, 1, 2].map(|index| parts["Signals"]["list"][index]["what"].as_str().unwrap());
        assert_eq!(
            (whats, &parts["Text"]["words"]),
            (["Deep", "Cave", ""], &json!("Cave"))
        );
        assert!(!files(None, &[], &[["Cave", "Deep"]]).mend(&mut scene));
    }

    #[test]
    fn everything_that_names_a_part_follows_it() {
        let mut parts = json!({
            "Text": { "words": "{Left.Door.speed} of {Door.open} {doors}" },
            "Bar": { "shows": "Left.Door.speed" },
            "Track": { "lines": [{ "part": "Door", "field": "speed" }, { "part": "Look", "field": "glow" }] },
            "Signals": { "list": [
                { "does": "Set", "what": "Door.speed + 0.5" }, { "does": "Set", "what": "Look.glow = Door.speed" },
                { "does": "Tell", "what": "Door.speed" },
            ] },
        });
        let parts = parts.as_object_mut().unwrap();
        assert!(Swap::Part("Door".into(), "Gate".into()).mend_parts(parts));
        assert_eq!(parts["Text"]["words"], "{Left.Gate.speed} of {Door.open} {doors}");
        assert_eq!(parts["Bar"]["shows"], "Left.Gate.speed");
        let named = [0, 1].map(|index| parts["Track"]["lines"][index]["part"].as_str().unwrap());
        assert_eq!(named, ["Gate", "Look"]);
        let whats = [0, 1, 2].map(|index| parts["Signals"]["list"][index]["what"].as_str().unwrap());
        assert_eq!(
            whats,
            ["Gate.speed + 0.5", "Look.glow = Door.speed", "Door.speed"]
        );
    }
}

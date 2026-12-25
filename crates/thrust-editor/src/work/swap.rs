use serde_json::{Map, Value};

const WORDS: [&str; 2] = ["Name", "Text"];

pub enum Swap {
    Asset(String, String),
    Material(String, String),
    Part(String, String),
    Shader(String, String),
}

pub fn moved(path: &str, old: &str, new: &str) -> Option<String> {
    let rest = path.strip_prefix(old)?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{new}{rest}"))
}

pub fn mend_keys(map: &mut Map<String, Value>, old: &str, new: &str) -> bool {
    let known: Vec<_> = map
        .keys()
        .filter_map(|key| Some((key.clone(), moved(key, old, new)?)))
        .collect();
    known
        .into_iter()
        .fold(false, |changed, (key, next)| renamed(map, &key, &next) | changed)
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

impl Swap {
    pub fn old(&self) -> &str {
        match self {
            Self::Asset(old, _) | Self::Material(old, _) | Self::Part(old, _) | Self::Shader(old, _) => old,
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
            (Value::String(text), Self::Asset(old, new)) => {
                let next = moved(text, old, new);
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
            if !WORDS.contains(&name.as_str()) {
                changed |= self.mend(value);
            }
        }
        changed
    }

    pub fn mend_materials(&self, materials: &mut Map<String, Value>) -> bool {
        match self {
            Self::Material(old, new) => renamed(materials, old, new),
            Self::Asset(..) => materials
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

    #[test]
    fn names_change_only_where_they_mean_the_file() {
        let mut scene = json!({ "things": [{ "parts": {
            "Name": { "text": "textures/a.png" },
            "Look": { "texture": "textures/a.png", "model": "textures/a.png.glb", "material": "Gold" },
            "Door": { "speed": 1.0 },
        } }] });
        let asset = Swap::Asset("textures".into(), "pictures/old".into());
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
}

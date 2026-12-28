use serde_json::{Value, json};
use thrust_play::TRAITS;

pub const PART: &str = "Traits";
const START: &str = "trait.";

fn worn(material: &Value) -> impl Iterator<Item = &str> {
    let list = material.get("traits").and_then(Value::as_array);
    list.into_iter().flatten().filter_map(Value::as_str)
}

pub fn rows(material: &Value) -> impl Iterator<Item = (String, bool)> {
    let own: Vec<_> = worn(material).collect();
    TRAITS
        .map(|name| (format!("{START}{name}"), own.contains(&name)))
        .into_iter()
}

pub fn switched(material: &Value, field: &str, on: bool) -> Value {
    let name = field.strip_prefix(START).unwrap_or(field);
    let mut list: Vec<_> = worn(material).filter(|known| *known != name).collect();
    if on {
        list.push(name);
    }
    json!(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_adds_or_removes_one_name() {
        let material = json!({ "traits": ["wet", "strange"] });
        let lit: Vec<_> = rows(&material).filter(|(_, on)| *on).collect();
        assert_eq!(lit, [("trait.wet".to_owned(), true)]);
        assert_eq!(
            switched(&material, "trait.moss", true),
            json!(["wet", "strange", "moss"])
        );
        assert_eq!(switched(&material, "trait.wet", false), json!(["strange"]));
        assert_eq!(switched(&json!({}), "trait.wet", true), json!(["wet"]));
    }
}

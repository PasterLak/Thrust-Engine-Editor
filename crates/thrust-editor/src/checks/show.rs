use super::facts::Defaults;
use super::{defaults_of, state_of};
use crate::builder::goods;
use crate::document::{State, Thing};
use crate::project::{SCENE_END, scene_name};
use serde_json::Value;
use std::fmt::Write;
use std::path::Path;
use thrust_core::{Error, Result};

const LONGEST: usize = 48;
const DEEPEST: usize = 32;

fn short(value: &Value) -> String {
    let text = match value {
        Value::String(text) => text.replace('\n', "/"),
        Value::Number(number) => {
            let own = number.as_f64().unwrap_or_default();
            format!("{}", (own * 1000.0).round() / 1000.0)
        }
        Value::Array(list) if list.iter().all(Value::is_number) => {
            list.iter().map(short).collect::<Vec<_>>().join(" ")
        }
        value => value.to_string(),
    };
    let count = text.chars().count();
    if count <= LONGEST {
        return text;
    }
    let begin: String = text.chars().take(LONGEST).collect();
    format!("{begin}... ({count} letters)")
}

fn fields(part: &str, value: &Value, defaults: &Defaults) -> String {
    let usual = defaults.get(part);
    let differs = |(name, own): &(&String, &Value)| usual.and_then(|usual| usual.get(*name)) != Some(*own);
    let own = value.as_object().into_iter().flatten().filter(differs);
    let own: Vec<_> = own.map(|(name, own)| format!("{name}={}", short(own))).collect();
    own.join(", ")
}

fn line(thing: &Thing, defaults: &Defaults) -> String {
    let mut out = format!("#{} {}", thing.id, thing.name());
    if let Some(at) = thing.parts.get("Place").and_then(|place| place.get("position")) {
        let _ = write!(out, "  at {}", short(at));
    }
    for (part, value) in &thing.parts {
        if part != "Name" && part != "Place" {
            let _ = write!(out, "  {part}({})", fields(part, value, defaults));
        }
    }
    out
}

fn below(state: &State, parent: u32, depth: usize, defaults: &Defaults, out: &mut String) {
    let own = state.things.iter().filter(|thing| thing.parent == parent);
    for thing in own.filter(|thing| thing.id != parent) {
        let _ = writeln!(out, "{}{}", "  ".repeat(depth), line(thing, defaults));
        if depth < DEEPEST {
            below(state, thing.id, depth + 1, defaults, out);
        }
    }
}

pub fn show(root: &Path, wanted: Option<&str>) -> Result<String> {
    let mut names = Vec::new();
    goods::files(&root.join("scenes"), "", &mut names).map_err(Error::wrap("editor.project", "scenes"))?;
    names.retain(|name| name.ends_with(SCENE_END));
    names.sort();
    let names: Vec<_> = names
        .iter()
        .map(|name| scene_name(&root.join("scenes").join(name)))
        .collect();
    if names.is_empty() {
        let text = format!("{} has no scenes", root.display());
        return Err(Error::new("editor.project", text));
    }
    let defaults = defaults_of(root, None);
    let mut out = String::new();
    let whole = wanted.is_none_or(|wanted| names.iter().any(|name| name == wanted));
    let chosen = |name: &&String| !whole || wanted.is_none_or(|wanted| wanted == name.as_str());
    for name in names.iter().filter(chosen) {
        let Some(state) = state_of(root, name) else {
            let _ = writeln!(out, "scene {name} cannot be read");
            continue;
        };
        if whole {
            let _ = writeln!(out, "scene {name}, {} things", state.things.len());
            for (part, value) in state.world.iter() {
                let _ = writeln!(out, "  world {part}({})", fields(part, value, &defaults));
            }
            below(&state, 0, 1, &defaults, &mut out);
            continue;
        }
        let wanted = wanted.unwrap_or_default();
        let is = |thing: &Thing| thing.name() == wanted || format!("#{}", thing.id) == wanted;
        for thing in state.things.iter().filter(|thing| is(thing)) {
            let _ = writeln!(out, "scene {name}, #{}, inside #{}", thing.id, thing.parent);
            let parts = serde_json::to_string_pretty(&thing.parts);
            let _ = writeln!(out, "{}", parts.unwrap_or_default());
        }
    }
    if out.is_empty() {
        let wanted = wanted.unwrap_or_default();
        let text = format!(
            "no scene or thing is called {wanted}, scenes: {}",
            names.join(", ")
        );
        return Err(Error::new("editor.show", text));
    }
    Ok(out)
}

#![allow(clippy::unwrap_used)]

use serde_json::{Map, Value, json};
use std::path::Path;
use thrust_stage::trial::Trial;

const STEPS: u32 = 120;
const OWN: [&str; 7] = ["seen", "words", "items", "count", "told", "sure", "all"];

fn scene(parts: &[String]) -> Value {
    let place = |at: f64| json!({ "position": [at, 3.0, 0.0] });
    let around = json!({ "Text": { "words": "a" }, "Sprite": {}, "Body": { "motion": "Free" }, "Bar": {}, "Screen": {} });
    let own = parts.iter().enumerate().map(|(index, name)| {
        let mut all = around.as_object().cloned().unwrap();
        all.insert("Name".into(), json!({ "text": name }));
        all.insert("Place".into(), place(index as f64 * 12.0));
        all.insert(name.clone(), json!({}));
        json!({ "id": index + 2, "parts": all })
    });
    let other = json!({ "id": 1, "parts": { "Name": { "text": "Other" }, "Place": place(-5.0) } });
    let things: Vec<_> = std::iter::once(other).chain(own).collect();
    json!({ "version": 1, "world": { "Space": { "flat": true } }, "things": things })
}

fn plain(parts: &mut Map<String, Value>, made: &[String]) {
    for name in made {
        if let Some(Value::Object(fields)) = parts.get_mut(name) {
            fields.retain(|field, _| OWN.contains(&field.as_str()));
        }
    }
}

fn unlike(path: &str, one: &Value, two: &Value, found: &mut Vec<String>) {
    match (one, two) {
        (Value::Object(one), Value::Object(two)) => {
            let names: std::collections::BTreeSet<_> = one.keys().chain(two.keys()).collect();
            for name in names {
                let get = |map: &Map<String, Value>| map.get(name).cloned().unwrap_or_default();
                unlike(&format!("{path}/{name}"), &get(one), &get(two), found);
            }
        }
        _ if one == two => {}
        _ => found.push(format!("{path}: built {one}, loose {two}")),
    }
}

#[test]
fn every_block_does_the_same_built_and_loose() {
    let root = Path::new(env!("SAME_PROJECT"));
    let files = std::fs::read_dir(root.join("scripts")).unwrap();
    let mut made: Vec<_> = files
        .map(|file| Trial::part_name(&file.unwrap().path()))
        .filter(|name| name != "Paths")
        .collect();
    made.sort();
    let saves = std::env::temp_dir().join(format!("thrust-same-{}", std::process::id()));
    let scene = scene(&made);
    let mut built = Trial::built(&thrust_same::PROJECT, root, &saves.join("built"), &scene).unwrap();
    let mut loose = Trial::loose(root, &saves.join("loose"), &scene).unwrap();
    for step in 0..STEPS {
        let mut found = Vec::new();
        let [mut one, mut two] = [built.step().unwrap(), loose.step().unwrap()];
        for state in [&mut one, &mut two] {
            for (_, parts) in state.as_object_mut().unwrap() {
                plain(parts.as_object_mut().unwrap(), &made);
            }
        }
        unlike("", &one, &two, &mut found);
        assert!(found.is_empty(), "step {step}:\n{}", found.join("\n"));
    }
    let last = built.step().unwrap();
    let last = last.as_object().unwrap();
    assert!(last.len() > made.len(), "only {} things are left", last.len());
    let mixed = last.values().find_map(|parts| parts.get("Mixed")).unwrap();
    assert_eq!((&mixed["told"], &mixed["count"]), (&json!("e"), &json!(2.5)));
    let _ = std::fs::remove_dir_all(saves);
}

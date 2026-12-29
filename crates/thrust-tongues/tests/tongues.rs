#![allow(clippy::unwrap_used)]

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use thrust_play_build::script::thrust::known;
use thrust_stage::trial::Trial;

include!("../given.rs");

static TURN: Mutex<()> = Mutex::new(());

const APART: [&str; 7] = [
    "scene_data",
    "tell",
    "ask",
    "glide",
    "turn_slowly",
    "wait",
    "wait_until",
];
const ALWAYS: [&str; 4] = ["tick", "number", "said", "spot"];

fn tongues(all: [&'static str; 4]) -> Vec<&'static str> {
    let sharp = env!("TONGUES_SHARP") == "true";
    if !sharp {
        eprintln!("no .NET here, C# is skipped");
    }
    all.into_iter()
        .filter(|name| sharp || *name != "Edgy" && !name.ends_with("Sharp"))
        .collect()
}

fn trial(name: &str, things: Value, flat: bool) -> Trial {
    let root = Path::new(env!("TONGUES_PROJECT"));
    let saves = std::env::temp_dir().join(format!("thrust-tongues-{}-{name}-{flat}", std::process::id()));
    let _ = std::fs::remove_dir_all(&saves);
    let scene = json!({ "version": 1, "world": { "Space": { "flat": flat } }, "things": things });
    Trial::built(&thrust_tongues::PROJECT, root, &saves, &scene).unwrap()
}

fn place(x: f32, y: f32) -> Value {
    json!({ "position": [x, y, 0.0] })
}

fn named(name: &str) -> Value {
    json!({ "text": name })
}

fn stage(part: &str) -> Value {
    json!([
        { "id": 1, "parts": {
            "Name": named("Own"), "Place": place(0.0, 5.0), "Text": { "words": "old" }, "Sprite": {}, "Bar": {},
            "Body": { "motion": "Free" }, "Sound": {}, "Screen": { "file": "a.ivf" }, "Track": {}, "Actor": {},
            "Sparks": {}, "Camera": {}, "Tiles": { "map": "1" }, "Lamp": {}, part: {},
        } },
        { "id": 2, "parts": { "Name": named("Ball"), "Place": place(0.0, 9.0), "Body": { "motion": "Free" } } },
        { "id": 3, "parts": { "Name": named("Door"), "Place": place(6.0, 2.0), "Sprite": {} } },
        { "id": 4, "parts": { "Name": named("Pause"), "Menu": { "pauses": false } } },
        { "id": 5, "parts": { "Name": named("Sample"), "Tiles": { "map": "000\n010\n000" } } },
    ])
}

fn one_name(state: &mut Value, part: &str) {
    for (_, parts) in state.as_object_mut().unwrap() {
        let parts = parts.as_object_mut().unwrap();
        if let Some(Value::Object(mut fields)) = parts.remove(part) {
            fields.retain(|field, _| ALWAYS.contains(&field.as_str()));
            parts.insert("Own".into(), fields.into());
        }
    }
}

fn unlike(path: &str, one: &Value, two: &Value, found: &mut Vec<String>) {
    match (one, two) {
        (Value::Object(one), Value::Object(two)) => {
            let names: BTreeSet<_> = one.keys().chain(two.keys()).collect();
            for name in names {
                let get = |map: &Map<String, Value>| map.get(name).cloned().unwrap_or_default();
                unlike(&format!("{path}/{name}"), &get(one), &get(two), found);
            }
        }
        _ if one == two => {}
        _ => found.push(format!("{path}: {one} and {two}")),
    }
}

#[test]
fn every_command_is_tried() {
    let mut tried: BTreeSet<_> = GIVEN.iter().filter_map(|line| line.split(' ').next()).collect();
    tried.extend(APART);
    let known = known::OF_THINGS.keys().chain(known::OF_FACTS.keys());
    let missing: Vec<_> = known.filter(|name| !tried.contains(*name)).collect();
    assert!(missing.is_empty(), "write a line for {missing:?} in given.rs");
}

#[test]
fn every_command_does_the_same_in_every_language() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    for flat in [true, false] {
        let (mut answers, mut last) = (BTreeSet::new(), 0.0);
        let names = tongues(["Told", "Lunar", "Edgy", "Geared"]);
        let mut all: Vec<_> = names
            .iter()
            .map(|name| (*name, trial(name, stage(name), flat)))
            .collect();
        for step in 0..GIVEN.len() + 3 {
            let mut first: Option<Value> = None;
            for (name, trial) in &mut all {
                let mut state = trial.step().unwrap();
                one_name(&mut state, name);
                state["world"].as_object_mut().unwrap().remove("Everyone");
                let Some(first) = &first else {
                    if let Some(own) = state
                        .as_object()
                        .unwrap()
                        .values()
                        .find_map(|parts| parts.get("Own"))
                    {
                        last = own["tick"].as_f64().unwrap().max(last);
                        answers.insert(own["number"].to_string());
                        answers.insert(own["said"].to_string());
                    }
                    first = Some(state);
                    continue;
                };
                let mut found = Vec::new();
                unlike("", first, &state, &mut found);
                let line = GIVEN.get(step).unwrap_or(&"nothing");
                assert!(
                    found.is_empty(),
                    "{name}, {line}, flat {flat}:\n{}",
                    found.join("\n")
                );
            }
        }
        assert!(last >= (GIVEN.len() - 1) as f64, "only {last} steps were made");
        let wanted = [
            "\"2\"",
            "\"Door, mill, Ball\"",
            "\"Ball\"",
            "\"mill\"",
            "5.0",
            "0.123",
            "7.5",
            "12.5",
        ];
        for own in wanted {
            assert!(answers.contains(own), "{own} in {answers:?}");
        }
    }
}

#[test]
fn neighbours_minds_messages_and_shared_values_work_in_every_language() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let names = tongues(["ByThrust", "ByLua", "BySharp", "ByRust"]);
    let mut things = vec![
        json!({ "id": 1, "parts": { "Name": named("Robot 2"), "Place": place(50.0, 0.0) } }),
        json!({ "id": 2, "parts": { "Name": named("Robot"), "Place": place(2.0, 0.0) } }),
    ];
    for (index, name) in names.iter().enumerate() {
        things.push(json!({ "id": index + 3, "parts": {
            "Name": named(name), "Place": place(0.0, 0.0), "Legs": {}, "Mind": { "plan": "worker" }, *name: {},
        } }));
    }
    let mut trial = trial("together", things.into(), true);
    let mut state = Value::Null;
    for _ in 0..200 {
        state = trial.step().unwrap();
    }
    let all = state.as_object().unwrap();
    let done = "done ".repeat(names.len());
    for name in &names {
        let parts = all.values().find(|parts| parts.get(name).is_some()).unwrap();
        let own = &parts[name];
        let wanted = json!({
            "speed": 3.0, "robot": 2.0, "robots": 2.0, "mixed": 9.5, "news": done, "word": "deep2", "told": true, "chosen": "Bruno",
        });
        for (field, value) in wanted.as_object().unwrap() {
            assert_eq!(&own[field], value, "{name}.{field}");
        }
        assert!(own["digs"].as_f64().unwrap() >= 3.0, "{name}");
        assert_eq!(parts["Legs"]["speed"], 8.0, "{name}");
        let at = parts["Place"]["position"].as_array().unwrap();
        let near = |place: usize, wanted: f64| (at[place].as_f64().unwrap() - wanted).abs() < 1e-3;
        assert!(near(0, 3.0) && near(1, 4.0), "{name}: {at:?}");
        let turned = parts["Place"]["rotation"][2].as_f64().unwrap();
        assert!((turned - 90.0).abs() < 1e-2, "{name}: {turned}");
    }
    let everyone = &state["world"]["Everyone"];
    assert_eq!(everyone["coins"], names.len() as f64);
    let mut shared = vec!["first", "rust"];
    shared.extend((names.len() == 4).then_some("sharp"));
    assert_eq!(everyone["names"], json!(shared));
}

#[test]
fn a_message_brings_its_values_from_every_language_to_every_language() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let posts = tongues(["PostThrust", "PostLua", "PostSharp", "PostRust"]);
    for sends in tongues(["SendsThrust", "SendsLua", "SendsSharp", "PostRust"]) {
        let mut one = json!({ "Name": named("One"), "Place": place(0.0, 0.0) });
        let mut two = json!({ "Name": named("Two"), "Place": place(9.0, 0.0) });
        for post in &posts {
            one[*post] = json!({});
            two[*post] = json!({});
        }
        let sender = json!({ "Name": named("Sender"), "Place": place(0.0, 0.0), sends: { "sends": true } });
        let things = json!([
            { "id": 1, "parts": one }, { "id": 2, "parts": two }, { "id": 3, "parts": sender },
        ]);
        let mut trial = trial("letters", things, true);
        let mut state = Value::Null;
        for _ in 0..5 {
            state = trial.step().unwrap();
        }
        for (name, power) in [("One", 7.5), ("Two", 5.0)] {
            let all = state.as_object().unwrap();
            let parts = all.values().find(|parts| parts["Name"]["text"] == name).unwrap();
            for post in &posts {
                assert_eq!(parts[*post]["power"], power, "{sends} to {post} of {name}");
                assert_eq!(parts[*post]["note"], "a \"б\"", "{sends} to {post}");
            }
        }
    }
}

#[test]
fn thrust_and_lua_call_functions_written_in_rust_and_c_sharp() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let names = tongues(["CallsRust", "LuaRust", "CallsSharp", "LuaSharp"]);
    let things = names.iter().enumerate().map(|(index, name)| {
        json!({ "id": index + 1, "parts": {
            "Name": named(name), "Place": place(0.0, 1.0), "Text": { "words": "" }, *name: {},
        } })
    });
    let mut trial = trial("own", things.collect(), true);
    trial.step().unwrap();
    let state = trial.step().unwrap();
    for name in &names {
        let mut all = state.as_object().unwrap().values();
        let parts = all.find(|parts| parts.get(name).is_some()).unwrap();
        let wanted = json!({
            "high": 3.5, "said": "HEY HEY Ada", "spot": [1.0, 2.0, 3.0], "even": true, "odd": false, "turned": "c, b, a",
        });
        for (field, value) in wanted.as_object().unwrap() {
            assert_eq!(&parts[*name][field], value, "{name}.{field}");
        }
        assert_eq!(parts["Text"]["words"], "done", "{name}");
        assert_eq!(parts["Place"]["position"][1], 3.5, "{name}");
    }
}

#[test]
fn every_language_reads_and_sends_the_data_of_a_scene() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    for name in tongues(["DoorThrust", "DoorLua", "DoorSharp", "DoorRust"]) {
        let root = Path::new(env!("TONGUES_PROJECT"));
        let saves = std::env::temp_dir().join(format!("thrust-tongues-{}-{name}", std::process::id()));
        let scene = json!({
            "version": 1,
            "world": { "Space": { "flat": true }, "Level": { "given": "{\"door\":\"left\",\"coins\":4}" } },
            "things": [{ "id": 1, "parts": { "Name": named("Hero"), "Place": place(0.0, 0.0), name: {} } }],
        });
        let mut trial = Trial::built(&thrust_tongues::PROJECT, root, &saves, &scene).unwrap();
        let state = trial.step().unwrap();
        let level = &state["world"]["Level"];
        assert_eq!(level["next"], "cave", "{name}");
        let along: Value = serde_json::from_str(level["along"].as_str().unwrap()).unwrap();
        assert_eq!(along["door"], "left", "{name}");
        assert_eq!(along["coins"].as_f64(), Some(5.0), "{name}");
        if name != "DoorRust" {
            assert_eq!(along["at"]["vec"], json!([1, 2, 3]), "{name}");
        }
    }
}

use serde_json::{Value, json};

pub fn scene() -> Value {
    let parts = json!({ "Name": { "text": "Paths" }, "Place": {}, "Paths": {} });
    json!({ "version": 1, "world": {}, "things": [{ "id": 1, "parts": parts }] })
}

pub fn check(state: &Value) {
    let mut all = state.as_object().unwrap().values();
    let paths = all.find_map(|parts| parts.get("Paths")).unwrap();
    let own = ["count", "told", "words", "sure"].map(|name| &paths[name]);
    assert_eq!(own, [&json!(8.0), &json!("5"), &json!("310"), &json!(true)]);
}

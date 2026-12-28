use super::*;

struct Room(PathBuf);

impl Room {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("thrust-copies-{name}-{}", std::process::id()));
        std::fs::create_dir_all(root.join("prefabs/street")).unwrap();
        Self(root)
    }

    fn put(&self, name: &str, things: &Value) {
        let path = self.0.join("prefabs").join(format!("{name}.json"));
        std::fs::write(path, json!({ "version": 1, "things": things }).to_string()).unwrap();
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn named(text: &str, more: Value) -> Value {
    let mut parts =
        json!({ "Name": { "text": text }, "Place": { "position": [0, 0, 0], "scale": [1, 1, 1] } });
    for (part, value) in more.as_object().unwrap() {
        parts[part] = value.clone();
    }
    parts
}

fn lamp(color: f64) -> Value {
    json!([
        { "id": 1, "parent": 0, "parts": named("Lamp", json!({})) },
        { "id": 2, "parent": 1, "parts": named("Bulb", json!({ "Look": { "color": color, "metal": 0.0 } })) },
        { "id": 3, "parent": 1, "parts": named("Switch", json!({ "Chase": { "to": "Bulb#2" } })) },
    ])
}

fn sorted(mut things: Vec<Value>) -> Vec<Value> {
    things.sort_by_key(id_of);
    things
}

fn find(things: &[Value], id: u32) -> &Value {
    things.iter().find(|thing| id_of(thing) == id).unwrap()
}

#[test]
fn a_copy_keeps_its_ids_and_only_its_own_changes() {
    let room = Room::new("ids");
    room.put("lamp", &lamp(1.0));
    let mut prefabs = Prefabs::new(&room.0);
    let first = [json!({ "id": 40, "parent": 7, "copy": "lamp", "ids": "2-3:50",
        "parts": { "Place": { "position": [4, 0, 0] } } })];
    let mut whole = prefabs.unfold(&first);
    assert_eq!(whole.iter().map(id_of).collect::<Vec<_>>(), [40, 50, 51]);
    assert_eq!(find(&whole, 51)["parts"]["Chase"]["to"], "Bulb#50");
    assert_eq!(find(&whole, 40)["parent"], 7);
    assert_eq!(prefabs.fold(&whole), first);
    whole[1]["parts"]["Look"]["metal"] = json!(0.5);
    whole[2]["parts"].as_object_mut().unwrap().remove("Chase");
    whole.push(json!({ "id": 90, "parent": 50, "parts": named("Moth", json!({})) }));
    let short = prefabs.fold(&whole);
    assert_eq!(short.len(), 2);
    assert_eq!(
        short[0]["changes"],
        json!({ "2": { "parts": { "Look": { "metal": 0.5 } } }, "3": { "gone": ["Chase"] } })
    );
    assert_eq!(sorted(prefabs.unfold(&short)), sorted(whole));
}

#[test]
fn a_changed_prefab_reaches_copies_and_leaves_their_changes() {
    let room = Room::new("reach");
    room.put("lamp", &lamp(1.0));
    let mut prefabs = Prefabs::new(&room.0);
    let mut whole = prefabs.unfold(&[json!({ "id": 5, "parent": 0, "copy": "lamp" })]);
    assert_eq!(whole.iter().map(id_of).collect::<Vec<_>>(), [5, 6, 7]);
    whole[1]["parts"]["Look"]["metal"] = json!(0.5);
    whole.remove(2);
    let short = prefabs.fold(&whole);
    assert_eq!(short[0]["without"], json!([3]));
    let mut next = lamp(3.0);
    next.as_array_mut().unwrap().extend([
        json!({ "id": 4, "parent": 1, "parts": named("Hook", json!({})) }),
        json!({ "id": 5, "parent": 3, "parts": named("Screw", json!({})) }),
    ]);
    room.put("lamp", &next);
    prefabs.forget();
    let loose = json!({ "id": 9, "parent": 30, "parts": {} });
    let held = json!({ "id": 5, "parent": 0, "copy": "lamp", "ids": "2:6 8:30" });
    assert_eq!(find(&prefabs.unfold(&[held, loose]), 9)["parent"], 5);
    let fresh = prefabs.unfold(&short);
    assert_eq!(fresh.iter().map(id_of).collect::<Vec<_>>(), [5, 6, 7]);
    assert_eq!(fresh[1]["parts"]["Look"], json!({ "color": 3.0, "metal": 0.5 }));
    assert_eq!(fresh[2]["parts"]["Name"]["text"], "Hook");
}

#[test]
fn prefabs_stand_in_prefabs_but_never_in_themselves() {
    let room = Room::new("nested");
    room.put("lamp", &lamp(1.0));
    room.put(
        "street/house",
        &json!([
            { "id": 1, "parent": 0, "parts": named("House", json!({})) },
            { "id": 2, "parent": 1, "copy": "lamp", "ids": "2-3:3", "parts": { "Name": { "text": "Porch" } } },
            { "id": 5, "parent": 1, "copy": "loop" },
        ]),
    );
    room.put(
        "loop",
        &json!([{ "id": 1, "parent": 0, "parts": named("Loop", json!({})) }, { "id": 2, "parent": 1, "copy": "street/house" }]),
    );
    let mut prefabs = Prefabs::new(&room.0);
    assert!(prefabs.holds("street/house", "lamp") && !prefabs.holds("lamp", "street/house"));
    let whole = prefabs.unfold(&[json!({ "id": 1, "parent": 0, "copy": "street/house" })]);
    let porch = whole
        .iter()
        .find(|thing| thing["parts"]["Name"]["text"] == "Porch")
        .unwrap();
    assert_eq!(
        porch["link"],
        json!({ "prefab": "street/house", "id": 2, "top": false })
    );
    assert!(whole.len() >= 5 && whole.len() < 20);
    assert_eq!(prefabs.fold(&whole).len(), 1);
}

#[test]
fn a_copy_of_a_lost_prefab_is_kept_as_it_was() {
    let room = Room::new("lost");
    let mut prefabs = Prefabs::new(&room.0);
    let first = [json!({ "id": 4, "parent": 0, "copy": "gone", "ids": "2:8",
        "parts": { "Name": { "text": "Old" } }, "changes": { "2": { "gone": ["Look"] } } })];
    let mut whole = prefabs.unfold(&first);
    assert_eq!(prefabs.fold(&whole), first);
    whole[0]["parts"]["Name"]["text"] = "New".into();
    assert_eq!(prefabs.fold(&whole)[0]["ids"], "2:8");
    assert_eq!(prefabs.fold(&whole)[0]["parts"]["Name"]["text"], "New");
}

#[test]
fn a_file_knows_its_project() {
    let of = |path: &str| {
        (
            home_of(Path::new(path)).map(Path::to_owned),
            is_prefab(Path::new(path)),
        )
    };
    assert_eq!(of("game/scenes/a.scene.json"), (Some("game".into()), false));
    assert_eq!(of("game/prefabs/world/lamp.json"), (Some("game".into()), true));
    assert_eq!(of("game/thrust.json"), (None, false));
}

#[test]
fn ids_are_written_in_runs() {
    let ids = Ids::from([(2, 10), (3, 11), (4, 12), (6, 14), (9, 3)]);
    assert_eq!(write_ids(&ids), "2-4:10 6:14 9:3");
    assert_eq!(read_ids(&write_ids(&ids)), ids);
}

#[test]
fn a_copy_of_an_old_button_stays_free_of_changes_after_it_is_renewed() {
    let room = Room::new("renewed");
    let own = json!([
        { "id": 1, "parent": 0, "parts": named("Lamp", json!({})) },
        { "id": 2, "parent": 1, "parts": named("Switch", json!({ "Press": { "grow": 0.1, "opens": "Lamp#1" } })) },
    ]);
    room.put("old", &own);
    let copy = json!([{ "id": 7, "parent": 0, "copy": "old", "ids": "1:7 2:8" }]);
    let mut prefabs = Prefabs::new(&room.0);
    let things = prefabs.unfold(copy.as_array().unwrap());
    let switch = find(&things, 8);
    assert!(switch["parts"]["Press"].get("opens").is_none());
    assert_eq!(switch["parts"]["Signals"]["list"][0]["to"], "Lamp#7");
    let folded = prefabs.fold(&things);
    assert_eq!(folded.len(), 1);
    assert!(folded[0].get("changes").is_none(), "{folded:?}");
}

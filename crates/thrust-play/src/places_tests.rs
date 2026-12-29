use crate::places::*;
use serde_json::json;
use std::path::{Path, PathBuf};

struct Game(PathBuf);

impl Drop for Game {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn game(name: &str, files: &[(&str, &str)]) -> Game {
    let root = std::env::temp_dir().join(format!("thrust-places-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    Game(root)
}

const GOLD: &str = r#"{ "color": [1, 1, 0], "metal": 1.0, "roughness": 0.2 }"#;
const ORC: &str = r#"{ "things": [{ "id": 1, "parts": {} }] }"#;

#[test]
fn files_are_known_by_what_they_are_and_not_by_their_folder() {
    let game = game(
        "kinds",
        &[
            ("thrust.json", "{}"),
            ("Cargo.toml", ""),
            ("notes.txt", ""),
            ("Enemies/orc.thrust", ""),
            ("Enemies/orc.png", ""),
            ("Enemies/orc.mind", ""),
            ("Enemies/orc.json", ORC),
            ("Enemies/gold.json", GOLD),
            ("Enemies/table.json", r#"{ "things": [1, 2], "roughness": 1 }"#),
            ("Enemies/cave.scene.json", "{}"),
            ("Enemies/cave.light", ""),
            ("Enemies/deep/hit.rules", ""),
            ("checks/a.rules", ""),
            ("materials/bare.json", "{}"),
            ("code/game/lib.rs", ""),
            ("tool/Cargo.toml", ""),
            ("tool/main.rs", ""),
            (".thrust/bin/old.lua", ""),
        ],
    );
    let places = Places::of(&game.0);
    let census = places.census();
    let of = |kind: &str| -> Vec<_> {
        let own = census.of(kind).filter_map(|file| places.within(&file.path));
        own.collect()
    };
    assert_eq!(of("scripts"), ["Enemies/orc.thrust"]);
    assert_eq!(of("minds"), ["Enemies/orc.mind"]);
    assert_eq!(of("prefabs"), ["Enemies/orc.json"]);
    assert_eq!(of("materials"), ["Enemies/gold.json", "materials/bare.json"]);
    assert_eq!(of("scenes"), ["Enemies/cave.scene.json"]);
    assert_eq!(of("rules"), ["Enemies/deep/hit.rules"]);
    assert_eq!(of("checks"), ["checks/a.rules"]);
    assert_eq!(
        of("assets"),
        ["Enemies/orc.png", "Enemies/table.json", "notes.txt"]
    );
    assert_eq!(census.folders, ["Enemies", "Enemies/deep", "checks", "materials"]);
}

#[test]
fn names_lead_to_files_in_any_folder_and_back() {
    let settings = json!({ "places": { "assets": "game/art", "scenes": "../out" } });
    let places = Places::with(Path::new("root"), &settings);
    assert_eq!(
        (places.short("assets"), places.short("scenes")),
        ("game/art", "scenes")
    );
    for (short, id) in [
        ("game/art/a.png", "a.png"),
        ("game/b.png", "../b.png"),
        ("Enemies/c.png", "../../Enemies/c.png"),
    ] {
        assert_eq!(places.id_at("assets", short), id);
        assert_eq!(places.path("assets", id), Path::new("root").join(short));
    }
    assert_eq!(
        places.scene_name(Path::new("root/scenes/in/a.scene.json")),
        "in/a"
    );
    assert_eq!(
        places.scene_name(Path::new("root/Cave/a.scene.json")),
        "../Cave/a"
    );
    assert_eq!(places.scene("../Cave/a"), Path::new("root/Cave/a.scene.json"));
    assert_eq!(places.room("game/art/deep"), Some("assets"));
    assert_eq!(places.room("game/arts"), None);
    let next = places.shifted("game", "stuff/game").shifted("scenes", "levels");
    assert_eq!(
        next.setting(),
        json!({ "assets": "stuff/game/art", "scenes": "levels" })
    );
}

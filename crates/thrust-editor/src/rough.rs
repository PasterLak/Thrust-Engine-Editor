use crate::document::State;
use crate::shades::{Graph, start, wrapped};
use serde_json::{Value, json};
use thrust_play_build::blocks::Program;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides.max(1) as u64) as usize
    }

    fn odd(&mut self) -> Value {
        let all = [
            Value::Null,
            json!(-1),
            json!(0),
            json!(u64::MAX),
            json!(i64::MIN),
            json!(1e300),
            json!(0.5),
            json!(true),
            json!(""),
            json!("Мост\u{0}#7#"),
            json!("%{0}\n\"\\"),
            json!([]),
            json!([1, "a", null]),
            json!({}),
        ];
        all[self.roll(all.len())].clone()
    }

    fn harm(&mut self, value: &mut Value) {
        let count = match value {
            Value::Array(list) => list.len(),
            Value::Object(map) => map.len(),
            _ => 0,
        };
        if count == 0 || self.roll(6) == 0 {
            *value = self.odd();
            return;
        }
        let index = self.roll(count);
        match value {
            Value::Array(list) => match self.roll(8) {
                0 => {
                    list.remove(index);
                }
                1 => list.push(list[index].clone()),
                _ => self.harm(&mut list[index]),
            },
            Value::Object(map) => {
                let Some(key) = map.keys().nth(index).cloned() else {
                    return;
                };
                if self.roll(8) == 0 {
                    map.remove(&key);
                } else if let Some(inner) = map.get_mut(&key) {
                    self.harm(inner);
                }
            }
            _ => {}
        }
    }

    fn scratch(&mut self, text: &str) -> String {
        let mut letters: Vec<char> = text.chars().collect();
        for _ in 0..=self.roll(4) {
            if letters.is_empty() {
                break;
            }
            let at = self.roll(letters.len());
            match self.roll(4) {
                0 => letters.truncate(at),
                1 => {
                    letters.remove(at);
                }
                2 => letters.insert(at, ['{', '"', '(', ';', '\n', 'ж', '\0', '9'][self.roll(8)]),
                _ => letters[at] = [']', '}', ',', '-', 'e', '#', ')', ' '][self.roll(8)],
            }
        }
        letters.into_iter().collect()
    }
}

fn harmed(text: &str, seed: u64, rounds: usize, mut see: impl FnMut(&str)) {
    let mut dice = Dice(seed);
    let whole: Value = serde_json::from_str(text).unwrap();
    for _ in 0..rounds {
        let mut value = whole.clone();
        for _ in 0..=dice.roll(3) {
            dice.harm(&mut value);
        }
        see(&value.to_string());
        see(&dice.scratch(text));
    }
}

#[test]
fn damaged_scenes_never_stop_the_editor() {
    for scene in [
        include_str!("../../../templates/start/scenes/main.scene.json"),
        include_str!("../../../templates/flat/scenes/main.scene.json"),
    ] {
        harmed(scene, 11, 400, |text| {
            if let Ok(value) = serde_json::from_str(text)
                && let Ok(state) = State::read(&value)
            {
                let again = State::read(&state.show()).unwrap();
                assert_eq!(again.things.len(), state.things.len());
            }
        });
    }
}

#[test]
fn damaged_blocks_never_stop_the_editor() {
    for blocks in [
        include_str!("../../../templates/blocks/scripts/fox.blocks"),
        include_str!("../../../templates/blocks/scripts/slime.blocks"),
    ] {
        harmed(blocks, 23, 1500, |text| {
            if let Ok(program) = Program::read(text) {
                let shown = program.show();
                assert_eq!(Program::read(&shown).unwrap().show(), shown);
                let _ = thrust_play_build::blocks::pretty(&program);
            }
        });
    }
}

#[test]
fn damaged_shaders_never_stop_the_editor() {
    let mut dice = Dice(5);
    for name in crate::project::DRAWN {
        let whole = crate::shades::painted(&start(name));
        let graph = whole.lines().last().unwrap().strip_prefix("//graph ").unwrap();
        harmed(graph, 37, 600, |text| {
            if let Some((graph, _)) = Graph::read(&format!("//graph {text}")) {
                let again = crate::shades::painted(&graph);
                assert!(Graph::read(&again).unwrap().1);
            }
        });
    }
    let hand = include_str!("../../../templates/shaders/shield.glsl");
    for _ in 0..4000 {
        let text = dice.scratch(hand);
        let _ = thrust_play::shade::Shade::read(&text);
        let _ = thrust_play::shade::flaws(&text);
        let _ = wrapped(&text);
    }
}

#[test]
fn damaged_maps_never_stop_the_editor() {
    let folder = std::env::temp_dir().join(format!("thrust-rough-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let assets = folder.join("assets");
    image::RgbaImage::new(64, 32)
        .save(folder.join("land.png"))
        .unwrap();
    let map = json!({
        "width": 3, "height": 2, "tilewidth": 16, "tileheight": 16, "orientation": "orthogonal",
        "tilesets": [{ "firstgid": 1, "name": "land", "image": "land.png", "imagewidth": 64, "imageheight": 32,
            "tilewidth": 16, "tileheight": 16, "columns": 4, "tilecount": 8, "margin": 0, "spacing": 0 }],
        "layers": [
            { "type": "tilelayer", "name": "ground", "width": 3, "height": 2, "data": [1, 2, 0, 2147483650_u32, 5, 9] },
            { "type": "tilelayer", "name": "packed", "width": 1, "height": 1, "encoding": "base64", "data": "AQAAAA==" },
            { "type": "group", "name": "more", "layers": [{ "type": "objectgroup", "name": "marks", "objects": [
                { "id": 1, "name": "door", "x": 5, "y": 6, "width": 7, "height": 8, "gid": 2 },
                { "id": 2, "name": "spot", "x": 1, "y": 2, "point": true }] }] }
        ]
    });
    let file = folder.join("map.tmj");
    harmed(&map.to_string(), 41, 700, |text| {
        std::fs::write(&file, text).unwrap();
        let _ = crate::tiled::bring(&file, &assets, "land".into());
    });
    std::fs::write(&file, map.to_string()).unwrap();
    crate::tiled::bring(&file, &assets, "land".into()).unwrap();
    let old = r#"<map orientation="orthogonal" width="2" height="2" tilewidth="16" tileheight="16" infinite="0">
<tileset firstgid="1" name="land" tilewidth="16" tileheight="16" tilecount="8" columns="4"><image source="land.png"/></tileset>
<layer name="floor" width="2" height="2"><data encoding="csv">1,2,0,3</data></layer>
<objectgroup name="things"><object id="1" name="hero" gid="3" x="4" y="4" width="4" height="4"/></objectgroup></map>"#;
    let file = folder.join("map.tmx");
    let mut dice = Dice(43);
    for _ in 0..1500 {
        std::fs::write(&file, dice.scratch(old)).unwrap();
        let _ = crate::tiled::bring(&file, &assets, "land".into());
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn damaged_messages_never_stop_the_editor() {
    let mut dice = Dice(53);
    let picture = thrust_wire::Message::Picture(thrust_wire::Picture {
        size: [2, 2],
        view: [0.0; 7],
        rgba: vec![7; 16],
    });
    let mut whole = Vec::new();
    thrust_wire::write(&mut whole, &picture).unwrap();
    thrust_wire::write(&mut whole, &thrust_wire::Message::Text(json!({ "do": "scene" }))).unwrap();
    for _ in 0..20_000 {
        let mut bytes = whole.clone();
        for _ in 0..=dice.roll(4) {
            let at = dice.roll(bytes.len());
            bytes[at] = [0, 255, dice.roll(256) as u8][dice.roll(3)];
        }
        bytes.truncate(1 + dice.roll(bytes.len() * 2));
        let mut input = bytes.as_slice();
        while thrust_wire::read(&mut input, &mut Vec::new()).is_ok() {}
    }
}

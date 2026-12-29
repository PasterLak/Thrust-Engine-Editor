use super::*;
use crate::tries::{Replay, feed, read_moves, search, trier};
use std::time::Duration;

const HERO: &str = "steps = 0 in 0 to 9\nevery step { if holds(\"right\") { x += 8 per second } }\nwhen x > 3 {\n    steps = steps + 10\n    print(\"far\")\n}\n";
const RULES: &str = "never far(player), not allowed(player).\nfar(X) :- place_x(X, N), N > 5.\n";

#[test]
fn a_random_player_finds_the_mistake_and_a_short_way_to_it() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let root = project("tries", &[("hero.thrust", HERO)]);
    std::fs::create_dir_all(root.join("rules")).unwrap();
    std::fs::write(root.join("rules/far.rules"), RULES).unwrap();
    let scene = json!({ "version": 1, "world": { "Space": { "flat": true } }, "things": [
        { "id": 1, "parts": { "Name": { "text": "Camera" }, "Place": {}, "Camera": {} } },
        { "id": 2, "parts": { "Name": { "text": "Player" }, "Place": {}, "Hero": {} } },
    ] });
    let file = root.join("main.scene.json");
    std::fs::write(&file, scene.to_string()).unwrap();
    let mut own = trier(&root, Path::new(""), &file, 7).unwrap();
    let mut told = Vec::new();
    search(&mut own, Duration::from_secs(3), |news| told.push(news.clone())).unwrap();
    let found: Vec<_> = told.iter().filter(|news| news["say"] == "found").collect();
    let texts: Vec<_> = found.iter().filter_map(|news| news["text"].as_str()).collect();
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with("scripts/hero.thrust:4: `steps` goes from 0 to 9")),
        "{texts:?}"
    );
    let first = found[0];
    assert!(
        first["sure"] == true && first["steps"].as_u64().unwrap() < 200,
        "{first}"
    );
    drop(own);
    let mut session = Session::live(Path::new(""), &root).unwrap();
    session.load(&scene).unwrap();
    let mut replay = Replay::new(read_moves(first));
    while let Some(own) = replay.next() {
        feed(&mut session, &own).unwrap();
        session.step().unwrap();
    }
    let log = session.world.resource::<thrust_core::EventLog>().unwrap();
    assert!(log.since(0).any(|event| event.text == first["text"]));
}

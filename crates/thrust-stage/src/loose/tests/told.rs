use super::*;

const COIN: &str = "shared open coins = 0
speed = 60
marks = \"\"

every step {
    y += speed per second
}

when start {
    first = 1
    forever {
        wait(0.05)
        first += 1
        marks = \"{first}\"
    }
}
";

const BAG: &str = "shared coins
shared score

when start {
    coins += 2
    score += 10
}
";

fn world(session: &mut Session) -> Value {
    let (world, registry) = session.parts();
    scene::resources(world, registry)["Everyone"].take()
}

#[test]
fn thrust_scripts_run_rewind_and_change_without_a_build() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let program = json!({
        "variables": [{ "name": "Score", "kind": "number", "start": "1", "shared": true }],
        "stacks": [{ "blocks": [{ "is": "when_start" }, { "is": "change", "slots": ["Score", "1"] }] }],
    });
    let files = [
        ("coin.thrust", COIN),
        ("bag.thrust", BAG),
        ("tick.blocks", &program.to_string()),
    ];
    let root = project("told", &files);
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let place = json!({ "position": [0.0, 0.0, 0.0] });
    let things =
        json!({ "things": [{ "id": 1, "parts": { "Place": place, "Coin": {}, "Bag": {}, "Tick": {} } }] });
    assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
    steps(&mut session, 30);
    let seen = part(&mut session, 1, "Coin")["marks"].clone();
    assert_eq!(seen, "10");
    let height = |session: &mut Session| part(session, 1, "Place")["position"][1].as_f64().unwrap();
    assert!((height(&mut session) - 30.0).abs() < 0.01);
    assert_eq!(world(&mut session), json!({ "coins": 2.0, "score": 12.0 }));
    session.rewind(10).unwrap();
    assert_ne!(part(&mut session, 1, "Coin")["marks"], seen);
    let left = 30 - session.at();
    assert!(left >= 20);
    steps(&mut session, left);
    assert_eq!(part(&mut session, 1, "Coin")["marks"], seen);

    let new = COIN.replace("speed per second", "2 * speed per second");
    std::fs::write(root.join("scripts/coin.thrust"), new).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let before = height(&mut session);
    steps(&mut session, 1);
    assert!((height(&mut session) - before - 2.0).abs() < 0.01);
    drop(session);

    let wrong = |file: &str, text: &str, words: &str| {
        std::fs::write(root.join("scripts").join(file), text).unwrap();
        let Err(error) = Session::live(Path::new(""), &root) else {
            panic!("{words}");
        };
        assert!(error.message.contains(words), "{}", error.message);
    };
    wrong(
        "bag.thrust",
        "\nshared coints",
        "scripts/bag.thrust:2: no script has a shared `coints`, maybe you mean `coins`",
    );
    wrong(
        "bag.thrust",
        "\nshared far",
        "write shared far = 0 in one of them",
    );
    wrong(
        "bag.thrust",
        "when start {\n    sya(\"a\")\n}",
        "scripts/bag.thrust:2: there is no command `sya`, maybe you mean `say`",
    );
    std::fs::remove_dir_all(root).unwrap();
}

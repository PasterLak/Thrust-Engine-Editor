use super::*;

fn thing(id: u32, name: &str, at: [f32; 3], more: &Value) -> Value {
    let mut parts = json!({ "Name": { "text": name }, "Place": { "position": at } });
    for (part, value) in more.as_object().unwrap() {
        parts[part] = value.clone();
    }
    json!({ "id": id, "parts": parts })
}

const TOLD: &str = "seen = false\nclose = false\nmood = 0\nevery step {\n seen = sees(\"Player\")\n close = sees(\"Player\", 2)\n}\nfunction chase() { }\nfunction calm() { }\n";
const MIND: &str =
    "mind guard {\n when sees(player, 5) and mood = 0 { chase }\n when sees(player, 5) { calm }\n}\n";

fn stage(name: &str, solid: &Value, flat: bool) -> Session {
    let root = project(name, &[("guard.thrust", TOLD)]);
    std::fs::create_dir_all(root.join("minds")).unwrap();
    std::fs::write(root.join("minds/guard.mind"), MIND).unwrap();
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let mind = json!({ "Mind": { "plan": "guard" }, "Guard": {} });
    let things = json!({
        "world": { "Space": { "flat": flat }, "Gravity": { "pull": [0, 0, 0] } },
        "things": [
            thing(1, "Guard", [0.0, 0.0, 0.0], &mind),
            thing(2, "Player", [4.0, 0.0, 0.0], &json!({})),
            thing(3, "Wall", [2.0, 9.0, 0.0], solid),
        ],
    });
    assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
    session
}

fn move_wall(session: &mut Session, height: f32) {
    let (world, registry) = session.parts();
    let wall = world.entities().find(|entity| {
        world
            .get::<thrust_play::Name>(*entity)
            .is_some_and(|own| own.text == "Wall")
    });
    let _ = registry;
    world
        .get_mut::<thrust_play::Place>(wall.unwrap())
        .unwrap()
        .position
        .y = height;
}

fn looks(session: &mut Session, solid: &str) {
    let seen = |session: &mut Session| {
        steps(session, 3);
        let guard = part(session, 1, "Guard");
        let doing = part(session, 1, "Mind")["doing"].clone();
        (guard["seen"].clone(), guard["close"].clone(), doing)
    };
    let (yes, no) = (json!(true), json!(false));
    assert_eq!(
        seen(session),
        (yes.clone(), no.clone(), json!("chase")),
        "{solid}"
    );
    move_wall(session, 0.0);
    assert_eq!(seen(session), (no.clone(), no.clone(), json!("")), "{solid}");
    move_wall(session, 9.0);
    assert_eq!(seen(session), (yes, no, json!("chase")), "{solid}");
}

#[test]
fn walls_are_in_the_way_in_flat_and_in_deep_games() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let flat = json!({ "Sprite": {}, "Body": { "motion": "Fixed" } });
    looks(&mut stage("sight-flat", &flat, true), "flat");
    let deep = json!({ "Look": {}, "Body": { "motion": "Fixed" } });
    looks(&mut stage("sight-deep", &deep, false), "deep");
}

#[test]
fn those_who_walk_hide_nobody_and_triggers_are_no_walls() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let trigger = json!({ "Sprite": {}, "Body": { "motion": "Fixed", "trigger": true } });
    let walker = json!({ "Sprite": {}, "Body": { "motion": "Fixed" }, "Walker": {} });
    for (name, solid) in [("sight-trigger", trigger), ("sight-walker", walker)] {
        let mut session = stage(name, &solid, true);
        move_wall(&mut session, 0.0);
        steps(&mut session, 3);
        assert_eq!(part(&mut session, 1, "Guard")["seen"], true, "{name}");
    }
}

#[test]
#[ignore = "a measurement, run it in release"]
fn many_eyes_cost_little() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    for mind in ["when sees(player) { chase }", "when near(player, 1) { chase }"] {
        let root = project("sight-cost", &[("guard.thrust", "function chase() { }\n")]);
        std::fs::create_dir_all(root.join("minds")).unwrap();
        std::fs::write(root.join("minds/guard.mind"), format!("mind guard {{ {mind} }}")).unwrap();
        let mut session = Session::live(Path::new(""), &root).unwrap();
        let wall = json!({ "Sprite": {}, "Body": { "motion": "Fixed" } });
        let own = json!({ "Mind": { "plan": "guard" } });
        let mut things = vec![thing(1, "Player", [0.0, 0.0, 0.0], &json!({}))];
        for id in 0..1000_u32 {
            let turn = id as f32 * 0.37;
            let place = |far: f32| [turn.cos() * far, turn.sin() * far, 0.0];
            things.push(thing(id + 2, "Guard", place(40.0 + (id % 7) as f32), &own));
            things.push(thing(id + 2000, "Wall", place(10.0 + (id % 29) as f32), &wall));
        }
        let scene = json!({ "world": { "Space": { "flat": true } }, "things": things });
        session.load(&scene).unwrap();
        steps(&mut session, 60);
        let start = std::time::Instant::now();
        steps(&mut session, 300);
        println!("{mind}: {:.3} ms a step", start.elapsed().as_secs_f64() / 0.3);
    }
}

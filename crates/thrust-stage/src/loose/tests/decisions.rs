use super::*;

#[test]
fn blocks_and_lua_ask_the_same_rules() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let program = json!({
        "variables": [
            { "name": "opened", "kind": "number", "start": "0" },
            { "name": "who", "kind": "text", "start": "" },
        ],
        "stacks": [{ "blocks": [
            { "is": "when_true", "slots": [{ "is": "is_true", "slots": ["can_open(me, red_door)"] }] },
            { "is": "change", "slots": ["opened", "1"] },
            { "is": "set", "slots": ["who", { "is": "find_fact", "slots": ["can_open(Who, red_door)"] }] },
            { "is": "change_fact", "slots": ["stage(quest, 2)"] },
        ]}],
    });
    let lua = "local Finder = part { ticks = 0, stage = 0, seen = 0 }\nfunction Finder:update()\n  self.ticks = self.ticks + 1\n  if self.ticks == 5 then self:know(\"has_key\", \"Big Player\", \"Red Key\") end\n  self.stage = tonumber(self:find_fact(\"stage(quest, Now)\")) or 0\n  self.seen = #self:find_facts(\"late(Who)\")\nend";
    let root = project(
        "rules",
        &[("hero.blocks", &program.to_string()), ("finder.lua", lua)],
    );
    std::fs::create_dir_all(root.join("rules")).unwrap();
    let rules = |late: u32| {
        format!(
            "can_open(P, D) :- has_key(P, K), fits(K, D).\nfits(red_key, red_door).\nlate(X) :- finder_ticks(X, T), T > {late}.\n"
        )
    };
    std::fs::write(root.join("rules/doors.rules"), rules(8)).unwrap();
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let named = |name: &str| json!({ "text": name });
    let things = json!({ "things": [
        { "id": 1, "parts": { "Name": named("Big Player"), "Hero": {} } },
        { "id": 2, "parts": { "Name": named("Finder"), "Finder": {} } },
    ]});
    assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
    steps(&mut session, 7);
    let hero = part(&mut session, 1, "Hero");
    assert_eq!(
        (&hero["opened"], &hero["who"]),
        (&json!(1.0), &json!("Big Player"))
    );
    assert_eq!(part(&mut session, 2, "Finder")["seen"], 0.0);
    steps(&mut session, 5);
    let finder = part(&mut session, 2, "Finder");
    assert_eq!((&finder["stage"], &finder["seen"]), (&json!(2.0), &json!(1.0)));

    session.rewind(0).unwrap();
    steps(&mut session, 1);
    let known = |session: &mut Session| {
        let (world, registry) = session.parts();
        scene::resources(world, registry)["Rulebook"]["known"].clone()
    };
    assert_eq!(known(&mut session), json!([]));
    steps(&mut session, 4);
    assert_eq!(
        known(&mut session),
        json!(["has_key(big_player, red_key)", "stage(quest, 2)"])
    );
    assert_eq!(part(&mut session, 1, "Hero")["opened"], 1.0);

    std::fs::write(root.join("rules/doors.rules"), "late(X :-").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    session.poll().unwrap();
    steps(&mut session, 8);
    assert_eq!(part(&mut session, 2, "Finder")["seen"], 1.0);
    std::fs::write(root.join("rules/doors.rules"), rules(1000)).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    session.poll().unwrap();
    steps(&mut session, 1);
    assert_eq!(part(&mut session, 2, "Finder")["seen"], 0.0);
    drop(session);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_mind_lets_lua_and_blocks_act() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let program = json!({
        "variables": [{ "name": "rests", "kind": "number", "start": "0" }],
        "stacks": [{ "blocks": [
            { "is": "when_true", "slots": [{ "is": "is_doing", "slots": ["rest"] }] },
            { "is": "change", "slots": ["rests", "1"] },
            { "is": "deed_done" },
        ]}],
    });
    let lua = "local Arm = part { swings = 0, side = \"\" }\nfunction Arm:swing(delta, how, often)\n  self.swings = self.swings + 1\n  self.side = how .. often\n  if self.swings % 3 == 0 then return true end\nend";
    let files = [("rest.blocks", &*program.to_string()), ("arm.lua", lua)];
    let root = project("minds", &files);
    std::fs::create_dir_all(root.join("minds")).unwrap();
    let mind = root.join("minds/a.mind");
    std::fs::write(&mind, "mind fighter { swing(\"left \", swings + 1) rest }").unwrap();
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let things = json!({ "things": [{ "id": 1, "parts": {
        "Name": { "text": "Fox" }, "Arm": {}, "Rest": {}, "Mind": { "plan": "fighter" },
    } }]});
    assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
    steps(&mut session, 3);
    let arm = part(&mut session, 1, "Arm");
    assert_eq!((&arm["swings"], &arm["side"]), (&json!(3.0), &json!("left 1")));
    steps(&mut session, 9);
    let rests = part(&mut session, 1, "Rest")["rests"].as_f64().unwrap();
    let swings = part(&mut session, 1, "Arm")["swings"].as_f64().unwrap();
    assert!(rests >= 2.0 && swings >= 6.0, "{rests} {swings}");
    std::fs::write(&mind, "mind fighter { sleep }").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    session.poll().unwrap();
    steps(&mut session, 3);
    assert_eq!(part(&mut session, 1, "Mind")["doing"], "sleep");
    session.rewind(0).unwrap();
    assert_eq!(part(&mut session, 1, "Arm")["swings"], 0.0);
    drop(session);
    std::fs::remove_dir_all(root).unwrap();
}

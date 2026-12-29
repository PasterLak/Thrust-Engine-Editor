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
fn blocks_and_scripts_find_the_way_around_a_broken_bridge() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let program = json!({
        "variables": [
            { "name": "cost", "kind": "number", "start": "0" },
            { "name": "next", "kind": "text", "start": "" },
            { "name": "stops", "kind": "list", "start": "" },
            { "name": "close", "kind": "list", "start": "" },
        ],
        "stacks": [{ "blocks": [
            { "is": "when_start" },
            { "is": "link", "slots": ["path", "me", "Mill", "2"] },
            { "is": "link", "slots": ["path", "Mill", "Well", "2"] },
            { "is": "unlink", "slots": ["path", "mill", "well"] },
        ]}, { "blocks": [
            { "is": "when_step" },
            { "is": "set", "slots": ["cost", { "is": "way_cost", "slots": ["road", "me", "castle"] }] },
            { "is": "set", "slots": ["next", { "is": "next_on_way", "slots": ["road", "me", "castle"] }] },
            { "is": "way", "slots": ["stops", "road", "me", "castle"] },
            { "is": "reach", "slots": ["close", "path", "me", "9"] },
        ]}],
    });
    let lua = "local Seer = part { cost = 0, next = \"\", stops = { \"\" }, far = 0 }\nfunction Seer:update()\n  self.cost = self:way_cost(\"road\", \"Big Town\", \"castle\")\n  self.next = self:next_on_way(\"road\", \"Big Town\", \"castle\")\n  self.stops = self:way(\"road\", \"Big Town\", \"castle\")\n  self.far = #self:reach(\"road\", \"Big Town\", 4)\n  if self.time > 0.1 then self:forget(\"whole(bridge)\") end\nend";
    let thrust = "cost = 0\ngoes = 0\nevery step {\n    cost = way_cost(\"road\", \"Big Town\", \"castle\")\n    goes = length(way(\"road\", nearest(\"Big Town\"), \"castle\"))\n}";
    let files = [
        ("town.blocks", &*program.to_string()),
        ("seer.lua", lua),
        ("oracle.thrust", thrust),
    ];
    let root = project("ways", &files);
    std::fs::create_dir_all(root.join("rules")).unwrap();
    let rules = "whole(bridge).\nroad(big_town, bridge, 1) :- whole(bridge).\nroad(bridge, castle, 2).\nroad(big_town, ford, 4).\nroad(ford, castle, 4).\n";
    std::fs::write(root.join("rules/roads.rules"), rules).unwrap();
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let named = |name: &str| json!({ "text": name });
    let things = json!({ "things": [
        { "id": 1, "parts": { "Name": named("Big Town"), "Town": {} } },
        { "id": 2, "parts": { "Name": named("Seer"), "Seer": {} } },
        { "id": 3, "parts": { "Name": named("Oracle"), "Oracle": {} } },
    ]});
    assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
    steps(&mut session, 3);
    let town = part(&mut session, 1, "Town");
    assert_eq!((&town["cost"], &town["next"]), (&json!(3.0), &json!("bridge")));
    assert_eq!(town["stops"], json!(["Big Town", "bridge", "castle"]));
    assert_eq!(town["close"], json!(["Mill"]));
    let seer = part(&mut session, 2, "Seer");
    assert_eq!((&seer["cost"], &seer["far"]), (&json!(3.0), &json!(3.0)));
    let oracle = part(&mut session, 3, "Oracle");
    assert_eq!((&oracle["cost"], &oracle["goes"]), (&json!(3.0), &json!(3.0)));
    steps(&mut session, 60);
    let town = part(&mut session, 1, "Town");
    assert_eq!((&town["cost"], &town["next"]), (&json!(8.0), &json!("ford")));
    let seer = part(&mut session, 2, "Seer");
    assert_eq!((&seer["next"], &seer["far"]), (&json!("ford"), &json!(1.0)));
    assert_eq!(seer["stops"], json!(["Big Town", "ford", "castle"]));
    session.rewind(0).unwrap();
    let (world, registry) = session.parts();
    assert_eq!(scene::resources(world, registry)["Graphs"]["list"], json!([]));
    steps(&mut session, 3);
    assert_eq!(part(&mut session, 1, "Town")["cost"], 3.0);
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

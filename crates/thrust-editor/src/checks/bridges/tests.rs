use super::*;

fn game(
    scripts: &[(&str, &str)],
    minds: &[(&str, &str)],
    rules: &[(&str, &str)],
    scene: &serde_json::Value,
) -> Bridges {
    let own = |files: &[(&str, &str)]| -> Vec<(String, String)> {
        let files = files.iter();
        files
            .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
            .collect()
    };
    let scenes = [(
        "main".to_owned(),
        "scenes/main.scene.json".to_owned(),
        scene.to_string(),
    )];
    Bridges::read(&Sources {
        scripts: &own(scripts),
        blocks: &[],
        minds: &own(minds),
        rules: &own(rules),
        scenes: &scenes,
    })
}

fn said(own: &Bridges) -> Vec<String> {
    let line = |own: &Remark| format!("{} {}:{} {}", own.text, own.file, own.line, own.about);
    own.remarks.iter().map(line).collect()
}

fn spots(list: &[Spot]) -> Vec<String> {
    list.iter().map(short).collect()
}

fn scene() -> serde_json::Value {
    serde_json::json!({ "things": [
        { "id": 1, "parts": { "Name": { "text": "Player" }, "Thief": {}, "Walker": {} } },
        { "id": 2, "parts": { "Name": { "text": "Gustav" }, "Guard": {}, "Walker": {}, "Mind": { "plan": "guard" } } },
        { "id": 3, "parts": { "Name": { "text": "Sign" }, "Text": { "words": "Loot {loot}" },
            "Signals": { "list": [{ "when": "Hear", "of": "alarm", "does": "Tell", "what": "bell" }] } } }
    ] })
}

const THIEF: &str = "steps = 0\nshared loot = 0\nshared won = false\nwhen hear(\"bell\") { loot += 1 }\n";
const GUARD: &str = "breath = 100\nshared won\nfunction chase() {\n    send(\"alarm\")\n    if thing(\"Player\").steps > 0 { say(\"{won}\") }\n    x = get(\"Player.Thief.steps\")\n}\n";

#[test]
fn one_script_owns_a_shared_value() {
    let files = [
        (
            "scripts/a.thrust",
            "shared won = false\nshared loot = 0\nshared coins = 1\n",
        ),
        (
            "scripts/b.thrust",
            "shared won = false // again\nshared loot = 0.0\nshared coins\n",
        ),
        (
            "scripts/c.lua",
            "local C = part { n = 1 }\nshared {\n  won = true, loot = 0,\n  far = 2,\n}\n",
        ),
        (
            "scripts/d.blocks",
            "{\"variables\": [{\"name\": \"far\", \"kind\": \"number\", \"start\": \"2\", \"shared\": true},\n{\"name\": \"coins\", \"kind\": \"number\", \"start\": \"5\", \"shared\": true}]}",
        ),
    ];
    let own = game(&files, &[], &[], &serde_json::Value::Null);
    let mut found = said(&own);
    found.sort();
    assert_eq!(
        found,
        [
            "check.shared.other scripts/c.lua:3 won = true, scripts/a.thrust:1: won = false",
            "check.shared.other scripts/d.blocks:2 coins = 5, scripts/a.thrust:3: coins = 1",
            "check.shared.twice scripts/b.thrust:1 won, scripts/a.thrust:1",
            "check.shared.twice scripts/b.thrust:2 loot, scripts/a.thrust:2",
            "check.shared.twice scripts/c.lua:3 loot, scripts/a.thrust:2",
        ]
    );
    let word = own.word(&(Kind::Shared, "won".into())).unwrap();
    assert_eq!(spots(&word.born)[0], "a.thrust:1");
}

const MIND: &str = "mind guard {
    when won or breath < 5 until breath > 70 { say(won) chase }
    when near(player, 2) and not Player.Thief.hidden { walk_to(player) }
    when heard(alarm) and Walker.speed > 1 and speed > 0 { set(breath, 5) breath = 3 }
    when shared.loot > 2 and Guard.breath > 3 and calm(me, player) and time > 3 { know(angry(me)) }
}
";

#[test]
fn words_of_a_mind_lead_to_the_script_that_has_them() {
    let thief = THIEF.replace("steps = 0", "steps = 0\nhidden = true");
    let rules = "calm(X, Y) :- thing(X), thing(Y), guard_breath(X, 100), not angry(X).\n";
    let own = game(
        &[("scripts/guard.thrust", GUARD), ("scripts/thief.thrust", &thief)],
        &[("minds/guard.mind", MIND)],
        &[("rules/a.rules", rules)],
        &scene(),
    );
    assert_eq!(said(&own), Vec::<String>::new());
    let keys = |wanted: &str| {
        let mets = read::read("minds/guard.mind", MIND);
        let met = mets.into_iter().find(|(_, met)| met.name == wanted);
        let met = met.unwrap_or_else(|| panic!("{wanted}")).1;
        own.resolve("minds/guard.mind", &met)
    };
    let key = |kind, name: &str| vec![(kind, name.to_owned())];
    assert_eq!(keys("won"), key(Kind::Shared, "won"));
    assert_eq!(keys("shared.loot"), key(Kind::Shared, "loot"));
    assert_eq!(keys("breath"), key(Kind::Value, "Guard.breath"));
    assert_eq!(keys("Guard.breath"), key(Kind::Value, "Guard.breath"));
    assert_eq!(keys("Player.Thief.hidden"), key(Kind::Value, "Thief.hidden"));
    assert_eq!(keys("Walker.speed"), key(Kind::Engine, "Walker.speed"));
    assert_eq!(keys("speed"), key(Kind::Engine, "Walker.speed"));
    assert_eq!(keys("calm"), key(Kind::Fact, "calm"));
    assert_eq!(keys("player"), key(Kind::Thing, "player"));
    assert_eq!(keys("time"), []);
    let word = own.word(&(Kind::Shared, "won".into())).unwrap();
    assert_eq!(spots(&word.born), ["thief.thrust:4"]);
    assert_eq!(
        spots(&word.used),
        ["guard.thrust:2", "guard.thrust:5", "guard.mind:2"]
    );
    let loot = own.word(&(Kind::Shared, "loot".into())).unwrap();
    assert!(spots(&loot.used).contains(&"Sign (main)".to_owned()));
    let steps = own.word(&(Kind::Value, "Thief.steps".into())).unwrap();
    assert_eq!(spots(&steps.used), ["guard.thrust:5", "guard.thrust:6"]);
    let breath = own.word(&(Kind::Value, "Guard.breath".into())).unwrap();
    assert!(spots(&breath.used).contains(&"a.rules:1".to_owned()));
    let alarm = own.word(&(Kind::Message, "alarm".into())).unwrap();
    assert_eq!(
        (spots(&alarm.born), spots(&alarm.used)),
        (
            vec!["guard.thrust:4".into()],
            vec!["guard.mind:4".into(), "Sign (main)".into()]
        )
    );
}

#[test]
fn a_word_nobody_has_is_told_with_a_hint() {
    let mind = "mind guard {\n    when wno and braeth < 5 { stand }\n    when Player.Thief.stesp > 0 or Player.Thife.steps > 1 or shared.wno { stand }\n    say(hello)\n    stand(quickly)\n}\n";
    let scripts = [("scripts/guard.thrust", GUARD), ("scripts/thief.thrust", THIEF)];
    let own = game(&scripts, &[("minds/guard.mind", mind)], &[], &scene());
    let found = said(&own)
        .into_iter()
        .filter(|line| line.starts_with("check.value"));
    assert_eq!(
        found.collect::<Vec<_>>(),
        [
            "check.value minds/guard.mind:2 won? wno",
            "check.value minds/guard.mind:2 breath? braeth",
            "check.value minds/guard.mind:3 Player.Thief.steps? Player.Thief.stesp",
            "check.value minds/guard.mind:3 Player.Thief.steps? Player.Thife.steps",
            "check.value minds/guard.mind:3 shared.won? shared.wno",
        ]
    );
    let spare = mind.replace("mind guard", "mind spare");
    let own = game(&scripts, &[("minds/spare.mind", &spare)], &[], &scene());
    assert!(!said(&own).iter().any(|line| line.starts_with("check.value")));
}

#[test]
fn a_message_needs_somebody_on_both_sides() {
    let lua =
        "local A = part { n = 1 }\nA:when(\"hear\", \"alarm\", function(self) self:send(\"done\") end)\n";
    let own = game(
        &[
            ("scripts/a.lua", lua),
            ("scripts/b.thrust", "when start { send(\"alram\") }\n"),
        ],
        &[],
        &[],
        &serde_json::Value::Null,
    );
    assert_eq!(
        said(&own),
        [
            "check.unsent scripts/a.lua:2 alram? alarm",
            "check.unheard scripts/a.lua:2 done",
            "check.unheard scripts/b.thrust:1 alarm? alram",
        ]
    );
    let any = "when hear { print(1) }\nwhen start { send(name) }\n";
    let files = [("scripts/a.lua", lua), ("scripts/b.thrust", any)];
    assert!(said(&game(&files, &[], &[], &serde_json::Value::Null)).is_empty());
}

#[test]
fn facts_in_the_quotes_of_lua_lead_to_their_rules() {
    let lua = "local Door = part { house = \"red\" }\nfunction Door:start()\n  self:know(\"open(me)\")\n  if self:is_true(\"may_pass(me, Who)\") then end\nend\n";
    let rules = "may_pass(X, Y) :- open(X),\n  door_house(X, red), heard(bell),\n  thing(Y).\n";
    let own = game(
        &[("scripts/door.lua", lua)],
        &[],
        &[("rules/a.rules", rules)],
        &serde_json::Value::Null,
    );
    let word = |kind, name: &str| {
        let own = own.word(&(kind, name.to_owned())).unwrap();
        (spots(&own.born), spots(&own.used))
    };
    assert_eq!(
        word(Kind::Fact, "may_pass"),
        (vec!["a.rules:1".into()], vec!["door.lua:4".into()])
    );
    assert_eq!(
        word(Kind::Fact, "open"),
        (vec!["door.lua:3".into()], vec!["a.rules:1".into()])
    );
    assert_eq!(
        word(Kind::Value, "Door.house"),
        (vec!["door.lua:1".into()], vec!["a.rules:2".into()])
    );
    assert_eq!(said(&own), ["check.unsent rules/a.rules:2 bell"]);
}

#[test]
fn laws_ask_for_facts_and_make_none() {
    let lua = "local Door = part { house = \"red\" }\n";
    let rules = "never door_house(X, blue), door(X).\nalways door(X) :- door_house(X, red).\n";
    let own = game(
        &[("scripts/door.lua", lua)],
        &[],
        &[("rules/a.rules", rules)],
        &serde_json::Value::Null,
    );
    assert_eq!(said(&own), [""; 0]);
}

#[test]
fn strangers_and_clashing_names_are_told() {
    let files = [
        (
            "scripts/red.thrust",
            "door_open = 1\nshared won = false\nBlue = 2\n",
        ),
        (
            "scripts/red_door.thrust",
            "open = 1\nshared won\nwhen start {\n    won = true\n    won = false\n}\n",
        ),
        (
            "scripts/dog.lua",
            "local Dog = part { speed = 1 }\nfunction Dog:start()\n    shared.won = true\nend\n",
        ),
        (
            "scripts/blue.thrust",
            "shared won\nwhen start { if won = true { x = 1 } }\n",
        ),
    ];
    let rules = "a(X) :- red_door_open(X, 1).\nred_door(X) :- thing(X).\nnear(X, Y) :- touches(X, Y).\n";
    let own = game(&files, &[], &[("rules/a.rules", rules)], &serde_json::Value::Null);
    let mut found = said(&own);
    found.sort();
    assert_eq!(
        found,
        [
            "check.fact.taken rules/a.rules:2 red_door (RedDoor)",
            "check.fact.taken rules/a.rules:3 near (near)",
            "check.fact.twice scripts/red_door.thrust:1 red_door_open: Red.door_open, RedDoor.open",
            "check.shared.stranger scripts/dog.lua:3 won, scripts/red.thrust:2",
            "check.value.script scripts/red.thrust:3 Blue",
        ]
    );
}

#[test]
fn a_value_that_goes_along_is_read_by_somebody() {
    let files = [
        (
            "scripts/a.thrust",
            "when start {\n    load_scene(\"cave\", { dor: \"left: x\", level: 3, deep: { odd: 1 } })\n}\n",
        ),
        ("scripts/b.thrust", "given door = \"\"\ngiven level = 1\n"),
        (
            "scripts/c.lua",
            "local C = part { n = 1 }\nfunction C:start()\n  self.n = self:scene_data().deep\nend\n",
        ),
    ];
    let own = game(&files, &[], &[], &serde_json::Value::Null);
    let told: Vec<_> = said(&own)
        .into_iter()
        .filter(|line| line.contains("along"))
        .collect();
    assert_eq!(told, ["check.along scripts/a.thrust:2 door? dor"]);
}

#[test]
fn a_label_that_names_a_thing_or_a_folder_is_noticed() {
    let scene = serde_json::json!({ "things": [
        { "id": 1, "parts": { "Name": { "text": "Portal" }, "Look": {} } },
        { "id": 2, "parts": { "Name": { "text": "Forest" }, "Place": {} } },
        { "id": 3, "parts": { "Name": { "text": "Red Key" }, "Look": {} } },
        { "id": 4, "parts": { "Name": { "text": "Red Door" }, "Look": {} } },
        { "id": 5, "parent": 2, "parts": { "Name": { "text": "twig" }, "Look": {} } }
    ] });
    let told = |rules: &str| {
        let own = game(&[], &[], &[("rules/a.rules", rules)], &scene);
        let mut said = said(&own);
        said.retain(|line| line.starts_with("check.word.thing"));
        said
    };
    let found = told("unlocks(trick, portal).\nunlocks(stick, bridge).\n");
    assert_eq!(found, ["check.word.thing rules/a.rules:1 portal = \"Portal\""]);
    assert_eq!(told("unlocks(stick, forest).").len(), 1);
    assert!(told("fits(red_key, red_door).\nneeds(stick, twig).").is_empty());
}

#[test]
fn a_private_value_is_used_only_by_its_own_script() {
    let guard = "private rage = 0\nbreath = 1\nwhen start { rage = 5 }\n";
    let told = |other: &str, rules: &str| {
        let files = [("scripts/guard.thrust", guard), ("scripts/hero.thrust", other)];
        let own = game(&files, &[], &[("rules/a.rules", rules)], &scene());
        let mut said = said(&own);
        said.retain(|line| line.starts_with("check.value.private"));
        said
    };
    let about = "Guard.rage, scripts/guard.thrust:1";
    assert!(told("when start { x = thing(\"Gustav\").breath }", "").is_empty());
    assert_eq!(
        told(
            "when start { x = thing(\"Gustav\").rage }",
            "angry(X) :- guard_rage(X, N), N > 3."
        ),
        [
            format!("check.value.private rules/a.rules:1 {about}"),
            format!("check.value.private scripts/hero.thrust:1 {about}"),
        ]
    );
    assert!(told("rage = 1\nwhen start { x = thing(\"Player\").rage }", "").is_empty());
    assert!(told("when start { rage = thing(\"Player\").Tracked.rage }", "").is_empty());
    assert_eq!(
        told("when start { x = thing(\"Player\").Guard.rage }", "").len(),
        1
    );
}

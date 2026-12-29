use super::*;

struct Game(PathBuf);

impl Drop for Game {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copied(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

impl Game {
    fn new(template: &str, name: &str) -> Self {
        let own = std::env::temp_dir().join(format!("thrust-checks-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&own);
        copied(&crate::project::templates().join(template), &own);
        Self(own)
    }

    fn things(&self, change: impl Fn(&str, &mut Value)) {
        let path = self.0.join("scenes/main.scene.json");
        let mut scene: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        for thing in scene["things"].as_array_mut().unwrap() {
            let parts = if thing.get("parts").is_some() {
                &mut thing["parts"]
            } else {
                thing
            };
            let name = parts["Name"]["text"].as_str().unwrap_or_default().to_owned();
            change(&name, parts);
        }
        std::fs::write(path, scene.to_string()).unwrap();
    }

    fn said(&self) -> Vec<String> {
        let found = whole(&self.0);
        let line = |own: &Finding| own.line(crate::words::Language::English);
        found.iter().map(line).collect()
    }
}

fn has(said: &[String], wanted: &str) {
    assert!(
        said.iter().any(|line| line.contains(wanted)),
        "{wanted}: {said:#?}"
    );
}

#[test]
fn both_games_have_no_mistakes() {
    for name in ["castle", "detective"] {
        let said = Game::new(name, &format!("clean-{name}")).said();
        assert!(said.is_empty(), "{name}: {said:#?}");
    }
}

#[test]
fn the_bridges_of_every_template_are_whole() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/templates");
    let folders = [crate::project::templates(), tests];
    let folders = folders
        .iter()
        .flat_map(|folder| std::fs::read_dir(folder).unwrap());
    for folder in folders.flatten() {
        let own = deeds::Deeds::read(&folder.path(), &deeds::Deeds::default());
        assert_eq!(own.bridges.remarks, [], "{}", folder.path().display());
    }
}

#[test]
fn a_shared_value_with_two_owners_is_told_but_stops_nothing() {
    let game = Game::new("museum", "owners");
    assert!(game.said().is_empty(), "{:#?}", game.said());
    let board = game.0.join("scripts/board.thrust");
    let text = std::fs::read_to_string(&board).unwrap();
    std::fs::write(&board, text.replace("shared won", "shared won = true")).unwrap();
    has(
        &game.said(),
        "thief.thrust:10: two scripts give this shared value different first values: won = false, scripts/board.thrust:4: won = true",
    );
    assert!(crate::builder::mistakes(&game.0).is_empty());
}

#[test]
fn a_cloak_behind_its_own_gate_is_found_with_the_reason() {
    let game = Game::new("castle", "cloak");
    game.things(|name, parts| {
        if name == "Blue Cloak" {
            parts["Place"]["position"] = json!([34.0, 2.0, 0.0]);
        }
    });
    let said = game.said();
    has(&said, "Blue Gate: nothing can open this gate");
    has(
        &said,
        "Blue Cloak: the player can never take it, and it is needed for: Blue Gate",
    );
    assert_eq!(said.len(), 2, "{said:#?}");
    let found = whole(&game.0);
    let own = found.iter().find(|own| own.who == "Blue Cloak").unwrap();
    assert!(own.why.contains("not can_take(blue_cloak)"), "{}", own.why);
    assert!(own.why.contains("not lets_through(blue_gate)"), "{}", own.why);
    assert!(matches!(&own.place, Place::Thing(scene, id) if scene == "main" && *id > 0));
    assert_eq!(own.rule.as_ref().unwrap().0, "checks/castle.rules");
}

#[test]
fn two_cloaks_that_wait_for_each_other_and_a_walled_treasure_are_found() {
    let game = Game::new("castle", "circle");
    game.things(|name, parts| {
        if name == "Blue Captain" {
            parts["Knight"]["guards"] = "Red Cloak".into();
        }
    });
    let said = game.said();
    has(&said, "Blue Gate: nothing can open this gate");
    has(
        &said,
        "Blue Cloak: the player can never take it, and it is needed for: Blue Gate",
    );
    has(
        &said,
        "Red Cloak: the player can never take it, and it is needed for: Blue Gate",
    );
    assert_eq!(said.len(), 3, "{said:#?}");
    let game = Game::new("castle", "walled");
    game.things(|name, parts| {
        if name == "Treasure" {
            parts["Place"]["position"] = json!([200.0, 0.0, 0.0]);
        }
    });
    let said = game.said();
    assert_eq!(said, ["Treasure: the player can never get here  (main)"]);
}

#[test]
fn a_missing_generator_guard_and_law_are_found() {
    let game = Game::new("castle", "guard");
    game.things(|name, parts| match name {
        "Generator" => {
            parts.as_object_mut().unwrap().remove("Source");
        }
        "Blue Knight" => parts["Knight"]["guards"] = "Old Door".into(),
        "Stone of War" => parts["Stone"]["law"] = "wra".into(),
        _ => {}
    });
    let said = game.said();
    has(&said, "Iron Gate: nothing can open this gate");
    has(
        &said,
        "Blue Knight: guards a thing that is not in the scene: old_door",
    );
    has(&said, "Stone of War: no rule knows this law: wra");
}

#[test]
fn a_renamed_suspect_is_missed_by_the_case() {
    let game = Game::new("detective", "names");
    game.things(|name, parts| {
        if name == "Ada" {
            parts["Name"]["text"] = "Adele".into();
        }
    });
    let said = game.said();
    has(&said, "deals a name that is not in the scene: ada");
    has(&said, "Adele: the case never deals this suspect");
    has(&said, "notes about somebody who is not in the scene: ada");
}

#[test]
fn files_that_are_gone_or_not_used_are_found() {
    let game = Game::new("castle", "files");
    std::fs::copy(
        game.0.join("assets/pictures/tiles.png"),
        game.0.join("assets/pictures/old.png"),
    )
    .unwrap();
    std::fs::remove_file(game.0.join("assets/pictures/tiles.png")).unwrap();
    let said = game.said();
    has(
        &said,
        "Floor: needs a file that is not there: assets/pictures/tiles.png",
    );
    has(&said, "Walls: needs a file");
    has(&said, "assets/pictures/old.png: nobody uses this file");
}

#[test]
fn a_prefab_that_is_made_but_not_there_is_named() {
    let game = Game::new("castle", "made");
    std::fs::create_dir_all(game.0.join("prefabs/small")).unwrap();
    std::fs::write(game.0.join("prefabs/small/Coin.json"), "{\"things\":[]}").unwrap();
    let text = "when start {\n    make(\"small/Coin\")\n    make(\"Coyn\")\n}\n";
    std::fs::write(game.0.join("scripts/maker.thrust"), text).unwrap();
    let said = game.said();
    has(
        &said,
        "scripts/maker.thrust: makes a prefab that is not there: Coyn",
    );
    assert!(
        !said.iter().any(|line| line.contains("not there: small")),
        "{said:?}"
    );
}

#[test]
fn a_mistake_in_a_check_leads_to_its_line_and_the_game_rules_do_not_stop_it() {
    let game = Game::new("castle", "line");
    std::fs::write(game.0.join("checks/bad.rules"), "good(a).\nbad(X) :- .\n").unwrap();
    let found = whole(&game.0);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].rule, Some(("checks/bad.rules".into(), 2)));
    std::fs::write(game.0.join("checks/bad.rules"), "wrong(X, 'no') :- item(X).").unwrap();
    std::fs::write(game.0.join("rules/bad.rules"), "bad(X) :- .\n").unwrap();
    has(&game.said(), "Letter: no");
}

#[test]
fn who_uses_a_file_is_known() {
    let game = Game::new("castle", "users");
    let mut kept = Kept::default();
    kept.renew(&game.0, None, "");
    let uses = kept.news().uses;
    assert_eq!(uses["assets/pictures/tiles.png"], ["Floor", "Walls"]);
    assert!(!uses.contains_key("assets/pictures/none.png"));
}

#[test]
fn a_deed_that_no_script_knows_is_told_with_its_line() {
    let game = Game::new("museum", "deeds");
    let mind = game.0.join("minds/guard.mind");
    let text = std::fs::read_to_string(&mind).unwrap();
    let own = deeds::Deeds::read(&game.0, &deeds::Deeds::default());
    assert_eq!(own.doubts, []);
    let at = own.origin("minds/guard.mind", "chase").unwrap();
    let script = std::fs::read_to_string(game.0.join(&at.file)).unwrap();
    assert_eq!(at.file, "scripts/guard.thrust");
    assert!(
        script
            .lines()
            .nth(at.line as usize - 1)
            .unwrap()
            .contains("function chase")
    );
    assert_eq!(own.origin("minds/guard.mind", "say"), None);

    let text = text
        .replace("        chase\n", "        chsae\n")
        .replace("        chase\r\n", "        chsae\r\n");
    std::fs::write(&mind, &text).unwrap();
    let line = text.lines().position(|line| line.contains("chsae")).unwrap() + 1;
    let own = deeds::Deeds::read(&game.0, &deeds::Deeds::default());
    let doubt = &own.doubts[0];
    assert_eq!((own.doubts.len(), doubt.line as usize), (1, line));
    assert_eq!(doubt.script.as_deref(), Some("scripts/guard.thrust"));
    has(
        &game.said(),
        &format!("minds/guard.mind:{line}: no script knows this deed: chase? chsae"),
    );

    std::fs::write(game.0.join("minds/spare.mind"), "mind spare { nap }").unwrap();
    assert_eq!(
        deeds::Deeds::read(&game.0, &deeds::Deeds::default()).doubts.len(),
        1
    );
    std::fs::write(
        game.0.join("scripts/more.lua"),
        "local A = part { n = 0 }\nfunction A:chsae() return true end\n",
    )
    .unwrap();
    assert_eq!(deeds::Deeds::read(&game.0, &deeds::Deeds::default()).doubts, []);
}

#[test]
fn mistakes_in_scripts_minds_and_rules_are_found_with_their_line() {
    let game = Game::new("castle", "code");
    std::fs::write(game.0.join("scripts/bad.thrust"), "speed = 1\nturn = 2\n").unwrap();
    std::fs::create_dir_all(game.0.join("minds")).unwrap();
    std::fs::write(game.0.join("minds/bad.mind"), "mind bad {\n  when {\n}\n").unwrap();
    std::fs::write(game.0.join("rules/bad.rules"), "% a note\nwet(X :- .\n").unwrap();
    let said = game.said();
    has(&said, "scripts/bad.thrust:2: `turn` is a command");
    has(&said, "minds/bad.mind:2: ");
    has(&said, "rules/bad.rules:2: ");
    let (report, clean) = report(&game.0);
    assert!(!clean && !report.contains("note"), "{report}");
    std::fs::remove_file(game.0.join("scripts/bad.thrust")).unwrap();
    std::fs::write(game.0.join("scripts/more.cs"), "class More { }").unwrap();
    assert!(report_of(&game).contains("only by a build: scripts in C# or Rust: 1"));
}

fn report_of(game: &Game) -> String {
    report(&game.0).0
}

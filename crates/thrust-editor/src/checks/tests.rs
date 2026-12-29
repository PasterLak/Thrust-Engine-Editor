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

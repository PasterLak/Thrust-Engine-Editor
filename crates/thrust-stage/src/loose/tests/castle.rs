use super::*;
use thrust_core::EventLog;
use thrust_play::core::math::Vec3;
use thrust_play::{Button, Controls, KEYS, Level, Name, Place, rules::Rulebook};

pub fn put(session: &mut Session, name: &str, x: f32, y: f32) {
    let (world, _) = session.parts();
    let entity = world
        .entities()
        .find(|entity| world.get::<Name>(*entity).is_some_and(|own| own.text == name));
    let mut place = world.get_mut::<Place>(entity.unwrap()).unwrap();
    (place.position.x, place.position.y) = (x, y);
}

pub fn at(session: &mut Session, name: &str) -> Vec3 {
    let (world, _) = session.parts();
    let entity = world
        .entities()
        .find(|entity| world.get::<Name>(*entity).is_some_and(|own| own.text == name));
    world.get::<Place>(entity.unwrap()).unwrap().position
}

pub fn hit(session: &mut Session, key: &str) {
    let number = KEYS.iter().position(|own| *own == key).unwrap();
    let mut down = [0; 4];
    down[number / 32] = 1 << (number % 32);
    let held = if key == "E" { 1 << Button::Use as u32 } else { 0 };
    for (keys, held) in [(down, held), ([0; 4], 0)] {
        let (world, _) = session.parts();
        let mut controls = world.resource_mut::<Controls>().unwrap();
        controls.feed_keys(keys);
        controls.feed(held, thrust_play::core::math::Vec2::ZERO);
        steps(session, 2);
    }
}

fn holds(session: &mut Session, question: &str) -> bool {
    let (world, _) = session.parts();
    let mut book = world.resource_mut::<Rulebook>().unwrap();
    book.is_true(question).unwrap()
}

#[track_caller]
pub fn expect(session: &mut Session, truths: &[&str], lies: &[&str]) {
    let wrong = |own: &&&str, session: &mut Session, wanted: bool| holds(session, own) != wanted;
    let mut found: Vec<_> = truths.iter().filter(|own| wrong(own, session, true)).collect();
    found.extend(lies.iter().filter(|own| wrong(own, session, false)));
    let (world, _) = session.parts();
    let log = world.resource::<EventLog>().unwrap();
    let told: Vec<_> = log.since(0).map(|event| &event.text).collect();
    let known = &world.resource::<Rulebook>().unwrap().known;
    assert!(
        found.is_empty() && told.is_empty(),
        "{found:?} {known:?} {told:#?}"
    );
}

pub fn know(session: &mut Session, fact: &str) {
    let (world, _) = session.parts();
    world.resource_mut::<Rulebook>().unwrap().know(fact).unwrap();
}

pub fn find(session: &mut Session, question: &str) -> Vec<String> {
    let (world, _) = session.parts();
    let mut book = world.resource_mut::<Rulebook>().unwrap();
    book.find(question).unwrap()
}

fn home() -> PathBuf {
    template("castle")
}

fn template(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../templates")
        .join(name)
}

fn castle(name: &str) -> (PathBuf, Session) {
    open("castle", name)
}

fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for file in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let goal = to.join(file.file_name());
        if file.path().is_dir() {
            copied(&file.path(), &goal);
        } else {
            std::fs::copy(file.path(), goal).unwrap();
        }
    }
}

pub fn open(game: &str, name: &str) -> (PathBuf, Session) {
    let from = template(game);
    let root = project(name, &[]);
    for folder in ["scripts", "rules", "minds"] {
        copied(&from.join(folder), &root.join(folder));
    }
    let scene = std::fs::read_to_string(from.join("scenes/main.scene.json")).unwrap();
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let scene = serde_json::from_str(&scene).unwrap();
    assert_eq!(session.load(&scene).unwrap(), Vec::<String>::new());
    steps(&mut session, 5);
    (root, session)
}

#[test]
fn the_castle_is_won_by_its_rules() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = castle("castle");
    let own = &mut own;

    put(own, "Player", 3.0, 1.8);
    steps(own, 3);
    hit(own, "E");
    expect(own, &["powered(pole_a)"], &["powered(pole_b)"]);
    put(own, "Crate A", 6.75, 3.0);
    steps(own, 3);
    expect(own, &["powered(pole_b)", "state(iron_gate, closed)"], &[]);
    put(own, "Crate B", 10.75, 1.75);
    steps(own, 3);
    expect(own, &["state(iron_gate, open)"], &[]);
    put(own, "Crate A", 5.0, -1.5);
    steps(own, 3);
    expect(own, &[], &["open(iron_gate)"]);
    put(own, "Crate A", 6.75, 3.0);

    put(own, "Player", 20.0, -1.5);
    steps(own, 3);
    expect(
        own,
        &["attacks(red_knight, player)"],
        &["offers(blue_cloak, take)"],
    );
    steps(own, 120);
    let back = at(own, "Player");
    assert!(back.x < 17.0 && back.y.abs() < 0.5, "{back}");
    expect(own, &[], &["attacks(_, _)"]);
    put(own, "Player", 18.0, 2.0);
    steps(own, 3);
    hit(own, "E");
    hit(own, "Q");
    put(own, "Player", 20.0, -2.0);
    steps(own, 60);
    expect(
        own,
        &["friend(red_knight, player)", "offers(blue_cloak, take)"],
        &[],
    );
    hit(own, "E");
    expect(own, &["has(player, blue_cloak)"], &["thing(blue_cloak)"]);
    put(own, "Player", 26.0, -1.0);
    steps(own, 60);
    hit(own, "Q");
    put(own, "Player", 28.5, 0.0);
    steps(own, 60);
    expect(own, &["open(blue_gate)"], &[]);

    put(own, "Player", 33.0, 0.0);
    steps(own, 3);
    hit(own, "E");
    put(own, "Player", 36.0, -2.0);
    steps(own, 3);
    hit(own, "E");
    expect(own, &["signed(blue_captain)", "war(red, blue)"], &[]);
    put(own, "Player", 33.0, 0.0);
    steps(own, 60);
    hit(own, "Q");
    put(own, "Player", 36.0, 2.0);
    steps(own, 3);
    hit(own, "E");
    expect(own, &["open(great_gate)"], &["enemy(_, _)"]);
    expect(own, &["friend(blue_captain, player)"], &[]);
    put(own, "Player", 47.4, -0.4);
    know(own, "lies(stone_of_water, left_altar)");
    know(own, "lies(stone_of_armour, right_altar)");
    steps(own, 3);
    expect(own, &["open(gold_gate)", "powered(old_knight)"], &[]);
    know(own, "lies(stone_of_war, right_altar)");
    steps(own, 3);
    expect(own, &["war(red, blue)"], &["open(great_gate)"]);
    let (world, _) = own.parts();
    let mut book = world.resource_mut::<Rulebook>().unwrap();
    book.forget("lies(stone_of_war, _)").unwrap();
    put(own, "Player", 57.2, 0.0);
    steps(own, 3);
    expect(own, &["won(player)"], &[]);

    let (world, registry) = own.parts();
    let whole = scene::resources(world, registry)["Rulebook"]["known"].clone();
    assert_eq!(whole.as_array().unwrap().len(), 8, "{whole}");
    hit(own, "R");
    let (world, _) = own.parts();
    assert_eq!(world.resource::<Level>().unwrap().next, "main");
    let scene = std::fs::read_to_string(home().join("scenes/main.scene.json")).unwrap();
    own.enter(&serde_json::from_str(&scene).unwrap(), "main").unwrap();
    steps(own, 5);
    let (world, _) = own.parts();
    let left = &world.resource::<Rulebook>().unwrap().known;
    assert!(left.is_empty(), "{left:?}");
    expect(own, &["war(red, blue)", "item(red_cloak)"], &["open(_)"]);
    std::fs::remove_dir_all(root).unwrap();
}

#[track_caller]
pub fn walk(session: &mut Session, way: &[(f32, f32)]) {
    for (x, y) in way {
        let mut left = 600;
        loop {
            let from = at(session, "Player");
            let far = Vec3::new(x - from.x, y - from.y, 0.0);
            let near = far.x.abs() < 0.07 && far.y.abs() < 0.07;
            let button = |on: bool, button: Button| if on && !near { 1 << button as u32 } else { 0 };
            let held = button(far.x > 0.07, Button::Right)
                | button(far.x < -0.07, Button::Left)
                | button(far.y > 0.07, Button::Forward)
                | button(far.y < -0.07, Button::Back);
            let (world, _) = session.parts();
            let mut controls = world.resource_mut::<Controls>().unwrap();
            controls.feed(held, thrust_play::core::math::Vec2::ZERO);
            steps(session, 1);
            if near {
                break;
            }
            left -= 1;
            assert!(left > 0, "the player is stuck at {from} on the way to {x}, {y}");
        }
    }
}

fn reach_the_laws(own: &mut Session) {
    walk(own, &[(2.0, 1.5)]);
    hit(own, "E");
    walk(
        own,
        &[(3.5, -1.5), (5.82, -1.5), (5.5, -2.9), (6.75, -2.9), (6.75, 2.05)],
    );
    walk(
        own,
        &[
            (6.75, -2.0),
            (9.82, -2.0),
            (9.5, -3.4),
            (10.75, -3.4),
            (10.75, 0.8),
        ],
    );
    expect(own, &["open(iron_gate)"], &[]);
    walk(own, &[(10.75, -1.0), (16.5, -0.8), (18.0, 2.0)]);
    hit(own, "E");
    hit(own, "Q");
    walk(own, &[(18.0, -2.8), (20.0, -2.8)]);
    expect(own, &["friend(red_knight, player)"], &["attacks(_, _)"]);
    hit(own, "E");
    hit(own, "Q");
    expect(own, &["attacks(red_knight, player)", "side(player, blue)"], &[]);
    walk(own, &[(20.0, 2.5), (26.0, 2.5), (26.0, 0.0), (32.0, 0.0)]);
    hit(own, "E");
    walk(own, &[(35.5, 0.0), (35.5, -1.5)]);
    hit(own, "E");
    expect(own, &["agreed(blue)"], &["agreed(red)"]);
    walk(own, &[(34.0, 0.0)]);
    hit(own, "Q");
    walk(own, &[(35.5, 1.5)]);
    hit(own, "E");
    walk(own, &[(35.5, 0.0), (46.5, 0.0)]);
    expect(own, &["agreed(red)"], &["war(_, _)", "open(gold_gate)"]);
}

fn lay(own: &mut Session, stone: (f32, f32), altar: (f32, f32)) {
    walk(own, &[(49.0, -0.3), stone]);
    hit(own, "E");
    walk(own, &[(49.0, stone.1), (49.0, altar.1), altar]);
    hit(own, "E");
    walk(own, &[(49.0, altar.1), (49.0, 0.0)]);
}

#[test]
fn the_castle_can_be_played_with_keys_alone_and_won_in_two_ways() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = castle("castle-keys");
    let own = &mut own;
    reach_the_laws(own);
    lay(own, (50.6, -1.0), (47.6, -1.0));
    expect(own, &["law(water)", "powered(pole_d)"], &["open(gold_gate)"]);
    lay(own, (53.9, -1.0), (47.6, -3.4));
    expect(own, &["law(armour)", "open(gold_gate)"], &[]);
    walk(own, &[(47.6, -3.4)]);
    hit(own, "E");
    walk(own, &[(49.0, -3.0), (52.2, -2.4)]);
    hit(own, "F");
    expect(
        own,
        &["law(water)"],
        &["law(armour)", "open(gold_gate)", "carries(_)"],
    );
    lay(own, (50.6, -3.4), (47.6, -3.4));
    expect(own, &["law(heroes)"], &["open(gold_gate)"]);
    walk(own, &[(54.5, -0.3), (54.9, 0.3), (57.6, 0.3)]);
    expect(own, &["won(player)"], &["law(armour)"]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_new_crate_and_a_new_knight_need_no_new_rules() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = castle("castle-parts");
    let own = &mut own;
    let text = std::fs::read_to_string(home().join("scenes/main.scene.json")).unwrap();
    let mut scene: Value = serde_json::from_str(&text).unwrap();
    let things = scene["things"].as_array_mut().unwrap();
    for (id, from, name, x, y) in [
        (901, "Crate A", "My Crate", 4.5, 0.5),
        (902, "Blue Knight", "My Knight", 5.0, -3.0),
    ] {
        let found = things.iter().find(|own| own["parts"]["Name"]["text"] == from);
        let mut copy = found.unwrap().clone();
        copy["id"] = id.into();
        copy["parts"]["Name"]["text"] = name.into();
        copy["parts"]["Place"]["position"] = json!([x, y, 0.0]);
        if id == 902 {
            copy["parts"]["Knight"]["guards"] = "My Crate".into();
        }
        things.push(copy);
    }
    own.load(&scene).unwrap();
    steps(own, 3);
    put(own, "Player", 3.0, 1.8);
    steps(own, 3);
    hit(own, "E");
    expect(own, &["powered(my_crate)", "side(my_knight, blue)"], &[]);
    put(own, "Player", 4.5, -1.5);
    steps(own, 3);
    expect(own, &["attacks(my_knight, player)"], &[]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_castle_obeys_new_rules_while_it_runs() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = castle("castle-news");
    let own = &mut own;
    put(own, "Player", 28.5, -0.5);
    steps(own, 3);
    expect(own, &["attacks(blue_knight, player)"], &["open(blue_gate)"]);
    let file = root.join("rules/castle.rules");
    let text = std::fs::read_to_string(&file).unwrap();
    let (laws, tries) = text.split_once("% TRY IT").unwrap();
    let (_, tries) = tries.split_once('\n').unwrap();
    assert_eq!(tries.lines().count(), 4);
    std::fs::write(&file, format!("{laws}{}", tries.replace("% ", ""))).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    own.poll().unwrap();
    steps(own, 3);
    expect(
        own,
        &[
            "open(blue_gate)",
            "friend(red_knight, player)",
            "leads_power(player)",
        ],
        &["attacks(_, player)"],
    );
    std::fs::remove_dir_all(root).unwrap();
}

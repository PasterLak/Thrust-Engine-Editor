use super::*;
use crate::{Body, Name, Thing};

const TEXT: &str = "can_open(P, D) :- has_key(P, K), fits(K, D), not enchanted(D).\nfits(red_key, red_door).\nenchanted(red_door).\nheavy(X) :- body_density(X, M), M >= 10.\ninside(X, Y) :- part_of(X, Y).\n";

fn world() -> (World, Registry) {
    let mut world = World::default();
    crate::begin(&mut world).unwrap();
    let mut registry = Registry::default();
    crate::engine_types(&mut registry);
    (world, registry)
}

fn ask(world: &mut World, question: &str) -> bool {
    let mut book = world.resource_mut::<Rulebook>().unwrap();
    book.is_true(question).unwrap()
}

fn thing(world: &mut World, id: u32, parent: u32, name: &str, mass: f32) {
    let name = Name { text: name.into() };
    let body = Body {
        density: mass,
        ..Body::default()
    };
    world.spawn((Thing { id, parent }, name, body)).unwrap();
}

#[test]
fn facts_of_scripts_change_what_follows_at_once() {
    let (mut world, registry) = world();
    refresh(&mut world, &registry, TEXT, 1).unwrap();
    let mut book = world.resource_mut::<Rulebook>().unwrap();
    book.know_as("player", "has_key(me, red_key)").unwrap();
    assert!(!book.is_true("can_open(player, red_door)").unwrap());
    book.forget("enchanted(_)").unwrap();
    assert!(book.is_true_as("red_door", "can_open(player, me)").unwrap());
    assert_eq!(book.find("can_open(Who, red_door)").unwrap(), ["player"]);
    assert!(book.why("can_open(player, red_door)").unwrap().contains("fits"));
    assert!(
        book.why("can_open(cat, red_door)")
            .unwrap()
            .starts_with("not true")
    );
    book.know("stage(quest, 1)").unwrap();
    book.change("stage(quest, 2)").unwrap();
    assert_eq!(book.find("stage(quest, Now)").unwrap(), ["2"]);
    assert!(book.know("can_open(cat, red_door)").is_err() && book.know("likes(X)").is_err());
    assert_eq!((book.known.len(), book.gone.len()), (2, 1));
}

#[test]
fn the_scene_brings_facts_and_names_come_back_as_written() {
    let (mut world, registry) = world();
    thing(&mut world, 1, 0, "Big Rock", 40.0);
    thing(&mut world, 2, 1, "Pebble", 1.0);
    refresh(&mut world, &registry, TEXT, 1).unwrap();
    assert!(ask(&mut world, "heavy(big_rock)") && !ask(&mut world, "heavy(pebble)"));
    assert!(ask(&mut world, "inside(pebble, big_rock)"));
    let mut book = world.resource_mut::<Rulebook>().unwrap();
    assert_eq!(book.find("heavy(What)").unwrap(), ["Big Rock"]);
    assert!(book.know("body_density(pebble, 50)").is_err());
}

#[test]
fn a_rewound_book_knows_what_it_knew() {
    let (mut world, registry) = world();
    refresh(&mut world, &registry, TEXT, 1).unwrap();
    let mut bytes = Vec::new();
    {
        let mut book = world.resource_mut::<Rulebook>().unwrap();
        book.know("has_key(player, red_key)").unwrap();
        book.forget("enchanted(red_door)").unwrap();
        book.encode(&mut bytes);
        book.forget("has_key(player, red_key)").unwrap();
    }
    assert!(!ask(&mut world, "can_open(player, red_door)"));
    world.insert_resource(Rulebook::decode(&mut bytes.as_slice()).unwrap());
    refresh(&mut world, &registry, TEXT, 1).unwrap();
    assert!(ask(&mut world, "can_open(player, red_door)"));
    let saved = world.resource::<Rulebook>().unwrap().show();
    let loaded = Rulebook::parse(&saved).unwrap();
    assert_eq!((loaded.known.len(), loaded.gone.len()), (1, 1));
}

#[test]
fn new_rules_keep_the_facts_and_wrong_ones_name_their_file() {
    let (mut world, registry) = world();
    refresh(&mut world, &registry, TEXT, 1).unwrap();
    {
        let mut book = world.resource_mut::<Rulebook>().unwrap();
        book.know("has_key(cat, red_key)").unwrap();
    }
    refresh(&mut world, &registry, "rich(X) :- has_key(X, _).", 2).unwrap();
    assert!(ask(&mut world, "rich(cat)"));
    assert!(refresh(&mut world, &registry, "rich(X :-", 3).is_err());
    let wrong = check(&["a(b).\nc(d).", "% fine\n\nrich(X :- a(X)."]).unwrap();
    assert_eq!((wrong.file, wrong.line), (1, 3));
    assert_eq!(check(&["a(b).", "c(X) :- a(X)."]), None);
}

#[test]
fn calm_rules_look_at_the_scene_less_often() {
    let (mut world, registry) = world();
    let text = "pace(rules, 10).\nheavy(X) :- body_density(X, M), M >= 10.\n";
    thing(&mut world, 1, 0, "Crate", 20.0);
    let step = |world: &mut World, number: u32| {
        world.resource_mut::<crate::Clock>().unwrap().step = number;
        refresh(world, &registry, text, 1).unwrap();
    };
    step(&mut world, 1);
    assert!(ask(&mut world, "heavy(crate)"));
    let own = world.entities().next().unwrap();
    world.get_mut::<Body>(own).unwrap().density = 1.0;
    step(&mut world, 5);
    assert!(ask(&mut world, "heavy(crate)"));
    step(&mut world, 6);
    assert!(!ask(&mut world, "heavy(crate)"));
    thing(&mut world, 2, 0, "Anvil", 20.0);
    step(&mut world, 7);
    assert!(ask(&mut world, "heavy(anvil)"));
}

const LAWED: &str = "% never open(X).\nfits(red_key, red_door).\nnever open(D),\n    not key_of(D). % a door\nalways lit(R) :- room(R).\nroom(hall). room('The .end').\nalways path(player, exit).\nalways lit(_).\nkeep(never). never(maybe).\n";

fn broken_after(world: &mut World, registry: &Registry, facts: &[&str], steps: usize) -> Vec<String> {
    let mut book = world.resource_mut::<Rulebook>().unwrap();
    facts.iter().for_each(|fact| book.know(fact).unwrap());
    let mut all = Vec::new();
    for _ in 0..steps {
        refresh(world, registry, LAWED, 1).unwrap();
        let told = super::broken(world).into_iter();
        all.extend(told.map(|(line, text)| format!("{line} {text}")));
    }
    all
}

#[test]
fn a_broken_law_is_told_once_with_the_reason() {
    let (mut world, registry) = world();
    refresh(&mut world, &registry, LAWED, 1).unwrap();
    let told = broken_after(&mut world, &registry, &["path(player, exit)", "lit(hall)"], 2);
    assert_eq!(told, Vec::<String>::new(), "a law has a moment to come true");
    let told = broken_after(&mut world, &registry, &["open(red_door)"], 9);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(
        told[0].starts_with("5 this law is broken: always lit(R) :- room(R), because room(The .end)"),
        "{told:?}"
    );
    assert!(
        told[1].starts_with("3 this law is broken: never open(D), not key_of(D), because open(red_door)"),
        "{told:?}"
    );
    let mut book = world.resource_mut::<Rulebook>().unwrap();
    book.forget("path(player, exit)").unwrap();
    let told = broken_after(&mut world, &registry, &["key_of(red_door)", "lit('The .end')"], 5);
    assert_eq!(told, ["7 this law is broken: always path(player, exit)"]);
}

#[test]
fn a_finished_game_has_no_laws_and_keeps_its_lines() {
    let bare = laws::without(LAWED);
    assert_eq!(bare.lines().count(), LAWED.lines().count());
    assert!(
        !bare.contains("always")
            && !bare.contains("not key_of")
            && bare.contains("keep(never). never(maybe).")
    );
    assert_eq!(bare.lines().nth(5), LAWED.lines().nth(5));
    let (with, all) = laws::with(LAWED);
    assert_eq!((with.lines().count(), all.len()), (LAWED.lines().count(), 4));
    assert!(check(&[LAWED]).is_none());
    let wrong = check(&["a(b).", "\nnever open(D), not key(E)."]).unwrap();
    assert_eq!((wrong.file, wrong.line), (1, 2));
}

#[test]
fn a_label_in_quotes_comes_back_as_written_even_if_a_thing_has_its_name() {
    let (mut world, registry) = world();
    thing(&mut world, 1, 0, "Portal", 1.0);
    let text = "unlocks(stick, \"portal\").\nunlocks(stone, \"North Gate\").\nopens(X) :- unlocks(_, X), thing(X).\n";
    refresh(&mut world, &registry, text, 1).unwrap();
    {
        let mut book = world.resource_mut::<Rulebook>().unwrap();
        assert_eq!(book.find("unlocks(stick, What)").unwrap(), ["portal"]);
        assert_eq!(book.find("unlocks(stone, What)").unwrap(), ["North Gate"]);
        assert!(book.is_true("unlocks(_, north_gate)").unwrap());
        assert!(book.is_true("opens(\"Portal\")").unwrap());
    }
    refresh(
        &mut world,
        &registry,
        &text.replace('"', "'").replace("North Gate", "north_gate"),
        2,
    )
    .unwrap();
    let mut book = world.resource_mut::<Rulebook>().unwrap();
    assert_eq!(book.find("unlocks(stick, What)").unwrap(), ["Portal"]);
}

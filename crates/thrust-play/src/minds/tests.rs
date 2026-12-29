use super::*;
use crate::{Bar, Name, Place, Rulebook, Thing, Walker, blocks};
use thrust_core::math::Vec3;

struct Hero {
    health: f32,
    spot: Vec3,
}
part!(Hero {
    health: 100.0,
    spot: Vec3::ZERO,
});

const GUARD: &str = "mind guard {
    when health < 20 { flee(player, health) }
    when near(big_player, 5) { say(\"Stop\", 1) know(angry(me)) hold }
    when angry(me) { set(spot.y, 7) forget(angry(me)) }
    walk_to(gate)
}";

fn stage() -> (World, Registry, [Entity; 3], Minds) {
    let mut world = World::default();
    crate::begin(&mut world).unwrap();
    let mut registry = Registry::default();
    crate::engine_types(&mut registry);
    registry.component::<Hero>();
    let mut made = Vec::new();
    for (id, name, x) in [(1, "Guard", 0.0), (2, "Big Player", 50.0), (3, "Gate", 9.0)] {
        let place = Place {
            position: Vec3::new(x, 0.0, 0.0),
            ..Place::default()
        };
        let name = Name { text: name.into() };
        made.push(world.spawn((Thing { id, parent: 0 }, name, place)).unwrap());
    }
    let mind = Mind {
        plan: "guard".into(),
        ..Mind::default()
    };
    world.insert(made[0], (mind, Hero::default())).unwrap();
    let mut minds = Minds::default();
    minds.take(&[GUARD]);
    (world, registry, [made[0], made[1], made[2]], minds)
}

fn said(world: &World) -> Vec<String> {
    let log = world.resource::<EventLog>().unwrap();
    log.since(0).map(|event| format!("{event:?}")).collect()
}

#[test]
fn a_guard_walks_stops_the_player_and_flees() {
    let (mut world, registry, [guard, player, _], mut minds) = stage();
    let mut step = |world: &mut World| {
        crate::rules::refresh(world, &registry, "angry(nobody).", 1).unwrap();
        minds.think(world, &registry).unwrap();
    };
    step(&mut world);
    assert_eq!(world.get::<Walker>(guard).unwrap().follow, "Gate");
    world.get_mut::<Place>(player).unwrap().position.x = 3.0;
    step(&mut world);
    assert_eq!(world.get::<Walker>(guard).unwrap().follow, "");
    let doing = |world: &World| world.get::<Mind>(guard).unwrap().doing.clone();
    assert_eq!(doing(&world), "hold");
    let known = world.resource_mut::<Rulebook>().unwrap().is_true("angry(guard)");
    assert!(known.unwrap());
    world.get_mut::<Hero>(guard).unwrap().health = 5.0;
    step(&mut world);
    let mind = world.get::<Mind>(guard).unwrap();
    assert!(mind.is_doing("flee"));
    assert_eq!(mind.given, ["player", "5"]);
    world.get_mut::<Hero>(guard).unwrap().health = 50.0;
    world.get_mut::<Place>(player).unwrap().position.x = 90.0;
    step(&mut world);
    assert_eq!(world.get::<Hero>(guard).unwrap().spot.y, 7.0);
    step(&mut world);
    assert_eq!(world.get::<Walker>(guard).unwrap().follow, "Gate");
    assert!(
        said(&world).iter().all(|line| !line.contains("error")),
        "{:?}",
        said(&world)
    );
}

#[test]
fn a_deed_ends_when_a_script_says_so() {
    let (mut world, registry, [guard, ..], mut minds) = stage();
    minds.take(&["mind guard { swing rest }"]);
    let mut step = |world: &mut World, answer: Option<bool>| {
        if let Some(answer) = answer {
            world.get_mut::<Mind>(guard).unwrap().end(answer);
        }
        minds.think(world, &registry).unwrap();
        world.get::<Mind>(guard).unwrap().doing.clone()
    };
    assert_eq!(step(&mut world, None), "swing");
    assert_eq!(step(&mut world, None), "swing");
    assert_eq!(step(&mut world, Some(true)), "rest");
    let bytes = world.save(registry.codecs()).unwrap();
    assert_eq!(step(&mut world, Some(false)), "");
    assert_eq!(step(&mut world, None), "swing");
    world.load(registry.codecs(), &bytes).unwrap();
    assert_eq!(step(&mut world, None), "rest");
}

#[test]
fn mistakes_are_told_once() {
    let (mut world, registry, [guard, ..], mut minds) = stage();
    minds.take(&["mind guard { when helth < 5 { flee } }"]);
    for _ in 0..5 {
        minds.think(&mut world, &registry).unwrap();
    }
    world.get_mut::<Mind>(guard).unwrap().think("nobody");
    minds.think(&mut world, &registry).unwrap();
    minds.think(&mut world, &registry).unwrap();
    let told = said(&world);
    assert_eq!(told.iter().filter(|line| line.contains("helth")).count(), 1);
    assert_eq!(told.iter().filter(|line| line.contains("no mind")).count(), 1);
    assert_eq!(
        check(&["mind a { }", "mind b {\n go(\n}"]).map(|wrong| (wrong.file, wrong.line)),
        Some((1, 3))
    );
}

struct Everyone {
    won: bool,
    coins: f32,
}
crate::resource!(Everyone {
    won: false,
    coins: 2.0,
});

#[test]
fn a_foreign_value_is_written_with_its_owner() {
    let (mut world, mut registry, [guard, ..], mut minds) = stage();
    registry.resource::<Everyone>();
    world.insert_resource(Everyone::default());
    minds.names_changed();
    minds.take(&["mind guard {
        when shared.coins > 4 and Hero.health > 50 { shared.won = true Hero.health = 7 }
        when coins > 1 and coins < 5 { set(shared.coins, coins + 3) }
    }"]);
    for _ in 0..6 {
        minds.think(&mut world, &registry).unwrap();
    }
    let all = world.resource::<Everyone>().unwrap();
    assert!(all.won && all.coins == 5.0);
    assert_eq!(world.get::<Hero>(guard).unwrap().health, 7.0);
    assert!(!said(&world).iter().any(|line| line.contains("minds.error")));
}

#[test]
fn formulas_keep_values_equal() {
    let (mut world, registry, [guard, player, _], mut minds) = stage();
    let lines = [
        "Bar.value = Guard.Hero.health / 2 + 1",
        "Place.position.y = distance(gate)",
        "Bar.value == 3",
        "Nothing.here = 1",
    ];
    let values = lines.map(str::to_owned).to_vec();
    world
        .insert(player, (Bar::default(), Formulas { values }))
        .unwrap();
    for health in [100.0, 30.0] {
        world.get_mut::<Hero>(guard).unwrap().health = health;
        world.get_mut::<Place>(player).unwrap().position.y = 0.0;
        minds.link(&mut world, &registry).unwrap();
        assert_eq!(world.get::<Bar>(player).unwrap().value, health / 2.0 + 1.0);
        assert_eq!(world.get::<Place>(player).unwrap().position.y, 41.0);
    }
    let told = said(&world);
    assert_eq!(
        told.iter().filter(|line| line.contains("minds.error")).count(),
        2,
        "{told:?}"
    );
    assert_eq!(blocks::text(1.5), "1.5");
}

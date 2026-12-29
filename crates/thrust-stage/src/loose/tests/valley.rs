use super::castle::{at, open, put};
use super::*;
use thrust_play::Thing;

fn traits(session: &mut Session, kind: &str) -> (usize, [f64; 5]) {
    let (world, registry) = session.parts();
    let all: Vec<_> = world
        .entities()
        .filter(|entity| world.get::<Thing>(*entity).is_some())
        .collect();
    let (mut count, mut sums) = (0, [0.0; 5]);
    for entity in all {
        let parts = scene::parts_of(world, registry, entity);
        let (own, legs) = (&parts["Living"], &parts["Legs"]);
        if own["species"] == kind {
            count += 1;
            for (sum, name) in sums
                .iter_mut()
                .zip(["speed", "sight", "courage", "generation", "hunger"])
            {
                *sum += own[name].as_f64().unwrap_or(legs["speed"].as_f64().unwrap());
            }
        }
    }
    (count, sums.map(|sum| sum / count.max(1) as f64))
}

#[test]
#[ignore]
fn the_valley_over_many_years() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let tag = std::env::var("VALLEY").unwrap_or_else(|_| "valley".into());
    let (root, mut own) = open(&tag, &tag.replace(['/', '.'], "_"));
    let mut line = String::new();
    for _ in 0..20 {
        steps(&mut own, 1800);
        let all = ["rabbit", "fox", "person"].map(|kind| traits(&mut own, kind));
        line += &format!("{}/{}/{} ", all[0].0, all[1].0, all[2].0);
        if all.iter().any(|kind| kind.0 == 0) {
            break;
        }
    }
    let speeds = ["rabbit", "fox"].map(|kind| traits(&mut own, kind).1[0]);
    let (world, _) = own.parts();
    let known = world
        .resource::<thrust_play::rules::Rulebook>()
        .unwrap()
        .known
        .clone();
    for name in ["married", "traded", "owes", "repaid", "cheated"] {
        let count = known.iter().filter(|own| own.starts_with(name)).count();
        line += &format!("{name} {count} ");
    }
    let mut ends = std::collections::BTreeMap::new();
    for own in known.iter().filter(|own| own.starts_with("died(")) {
        let short: Vec<_> = own.split(',').take(2).collect();
        *ends.entry(short.join(",")).or_insert(0) += 1;
    }
    let log = world.resource::<thrust_core::EventLog>().unwrap();
    let broken = log
        .since(0)
        .filter(|event| event.code == thrust_play::lua::BROKEN);
    broken.for_each(|event| println!("{}", event.text));
    println!("{tag}: {line} {speeds:.2?} {ends:?}");
    drop(std::fs::remove_dir_all(root));
}

#[test]
fn the_valley_lives_and_its_bridge_is_built_again() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = open("valley", "valley_lives");
    steps(&mut own, 60);
    let start = ["rabbit", "fox", "person"].map(|kind| traits(&mut own, kind).0);
    assert_eq!(start, [24, 6, 10]);
    let bridge = |own: &mut Session| {
        let (world, registry) = own.parts();
        let is_bridge = |entity: &thrust_ecs::Entity| {
            world
                .get::<thrust_play::Name>(*entity)
                .is_some_and(|name| name.text == "Bridge")
        };
        let entity = world.entities().find(is_bridge).unwrap();
        scene::parts_of(world, registry, entity)["Bridge"].take()
    };
    let send = |own: &mut Session, message: &str| {
        let (world, _) = own.parts();
        world.resource_mut::<thrust_play::Radio>().unwrap().send(message);
        steps(own, 3);
    };
    send(&mut own, "storm");
    assert_eq!(bridge(&mut own)["whole"], false);
    send(&mut own, "keeper builds");
    steps(&mut own, 240);
    assert!(bridge(&mut own)["work"].as_f64().unwrap() > 50.0);
    send(&mut own, "keeper builds");
    steps(&mut own, 3);
    assert_eq!(bridge(&mut own)["whole"], true);
    drop(std::fs::remove_dir_all(root));
}

#[test]
fn rabbits_fear_a_fox_that_is_not_hungry() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = open("valley", "valley_fear");
    steps(&mut own, 30);
    let named = |own: &mut Session, kind: &str| {
        let (world, _) = own.parts();
        let mut names = world
            .entities()
            .filter_map(|entity| world.get::<thrust_play::Name>(entity));
        names
            .find(|name| name.text.starts_with(kind))
            .unwrap()
            .text
            .clone()
    };
    let (rabbit, fox) = (named(&mut own, "Rabbit"), named(&mut own, "Fox"));
    put(&mut own, &rabbit, -9.0, 0.0);
    put(&mut own, &fox, -10.0, 0.0);
    steps(&mut own, 90);
    let away = at(&mut own, &rabbit).distance(at(&mut own, &fox));
    assert!(away > 1.8, "{away}");
    drop(std::fs::remove_dir_all(root));
}

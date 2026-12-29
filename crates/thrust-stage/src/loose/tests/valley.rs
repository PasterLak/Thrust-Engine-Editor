use super::castle::open;
use super::*;
use std::time::Instant;
use thrust_core::EventLog;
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
    let (root, mut own) = open("valley", "valley");
    for half in 0..24 {
        let start = Instant::now();
        steps(&mut own, 1800);
        let took = start.elapsed().as_secs_f64() * 1000.0 / 1800.0;
        print!("year {:.1}: {took:.2} ms a step", f64::from(half + 1) / 2.0);
        for kind in ["rabbit", "fox", "person"] {
            let (count, own) = traits(&mut own, kind);
            print!("  {kind} {count} {own:.1?}");
        }
        let (world, _) = own.parts();
        println!();
        let known = world.resource::<thrust_play::rules::Rulebook>().unwrap().known.clone();
        for name in ["married", "traded", "owes", "repaid", "cheated", "parent"] {
            let count = known.iter().filter(|own| own.starts_with(name)).count();
            print!(" {name} {count}");
        }
        println!();
        let log = world.resource::<EventLog>().unwrap();
        for event in log.since(0).take(3) {
            println!("   {}", event.text);
        }
    }
    drop(std::fs::remove_dir_all(root));
}

#[test]
#[ignore]
fn valley_watch() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (root, mut own) = open("valley", "valley");
    for _ in 0..3 {
        steps(&mut own, 150);
        let (world, registry) = own.parts();
        let all: Vec<_> = world.entities().collect();
        for entity in all {
            let parts = scene::parts_of(world, registry, entity);
            if parts["Living"]["species"] == "person" {
                let (life, own) = (&parts["Living"], &parts["Person"]);
                println!(
                    "{} age {} h {} {} | {} at {} carries {} | g {} f {} m {} l {} c {} w {}",
                    parts["Name"]["text"], life["age"], life["hunger"], parts["Mind"]["doing"], own["home"], own["place"],
                    own["carried"], own["wants_grain"], own["wants_fish"], own["wants_meat"], own["wants_love"],
                    own["wants_child"], own["wants_walk"]
                );
            }
            if !parts["House"].is_null() {
                let own = &parts["House"];
                print!("{} g{} m{} p{}  ", parts["Name"]["text"], own["grain"], own["meat"], own["people"]);
            }
        }
        for ask in ["has_food(X)", "lives(X, H)", "house_total(X, N)", "may_trade(X, H)", "deal(A, B, C, D)"] {
            let mut book = world.resource_mut::<thrust_play::rules::Rulebook>().unwrap();
            println!("{ask}: {:?}", book.find(ask).unwrap());
        }
        println!("{:?}", world.resource::<EventLog>().unwrap().since(0).map(|event| event.text.to_string()).collect::<Vec<_>>());
    }
    drop(std::fs::remove_dir_all(root));
}

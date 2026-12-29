use super::castle::open;
use super::*;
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
    println!("{tag}: {line} {speeds:.2?} {ends:?}");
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
                    parts["Name"]["text"],
                    life["age"],
                    life["hunger"],
                    parts["Mind"]["doing"],
                    own["home"],
                    own["place"],
                    own["carried"],
                    own["wants_grain"],
                    own["wants_fish"],
                    own["wants_meat"],
                    own["wants_love"],
                    own["wants_child"],
                    own["wants_walk"]
                );
            }
            if !parts["House"].is_null() {
                let own = &parts["House"];
                print!(
                    "{} g{} m{} p{}  ",
                    parts["Name"]["text"], own["grain"], own["meat"], own["people"]
                );
            }
        }
        for ask in [
            "at_hand(X)",
            "hand(X)",
            "near(hand, X)",
            "house_total(X, N)",
            "deal(A, B, C, D)",
            "distrusts(A, B)",
        ] {
            let mut book = world.resource_mut::<thrust_play::rules::Rulebook>().unwrap();
            println!("{ask}: {:?}", book.find(ask).unwrap());
        }
        println!(
            "{:?}",
            world
                .resource::<EventLog>()
                .unwrap()
                .since(0)
                .map(|event| event.text.to_string())
                .collect::<Vec<_>>()
        );
    }
    drop(std::fs::remove_dir_all(root));
}

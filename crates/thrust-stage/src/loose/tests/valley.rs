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
    for half in 0..12 {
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
        let log = world.resource::<EventLog>().unwrap();
        for event in log.since(0).take(3) {
            println!("   {}", event.text);
        }
    }
    drop(std::fs::remove_dir_all(root));
}

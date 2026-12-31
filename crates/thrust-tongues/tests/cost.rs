#![allow(clippy::unwrap_used)]

use serde_json::json;
use std::time::Instant;
use thrust_jobs::{Jobs, JobsConfig};
use thrust_play::blocks::{Program, run};
use thrust_play::ecs::World;
use thrust_play::prelude::*;
use thrust_play::reflect::Registry;
use thrust_play::{Bar, Name, Text};

const THINGS: usize = 1000;
const STEPS: u32 = 40;
const LINES: f64 = 10.0;

fn cost<T: Program>(name: &str) {
    let mut world = World::default();
    thrust_play::begin(&mut world).unwrap();
    world.insert_resource(T::Shared::default());
    let ball = Name { text: "Ball".into() };
    world.spawn((ball, Place::default())).unwrap();
    for _ in 0..THINGS {
        let parts = (T::default(), Place::default(), Bar::default(), Text::default());
        world.spawn(parts).unwrap();
    }
    let mut best = f64::MAX;
    for _ in 0..7 {
        let start = Instant::now();
        (0..STEPS).for_each(|_| run::<T>(&mut world, &[]).unwrap());
        best = best.min(start.elapsed().as_secs_f64() * 1e9 / f64::from(STEPS) / THINGS as f64);
    }
    println!("{name}: {best:.0} ns a thing, {:.1} ns a block", best / LINES);
}

#[test]
#[ignore]
fn what_blocks_cost() {
    cost::<thrust_tongues::cost_change::CostChange>("change");
    cost::<thrust_tongues::cost_math::CostMath>("math");
    cost::<thrust_tongues::cost_less::CostLess>("less");
    cost::<thrust_tongues::cost_same::CostSame>("same");
    cost::<thrust_tongues::cost_same_two::CostSameTwo>("same_two");
    cost::<thrust_tongues::cost_same_text::CostSameText>("same_text");
    cost::<thrust_tongues::cost_set_text::CostSetText>("set_text");
    cost::<thrust_tongues::cost_join::CostJoin>("join");
    cost::<thrust_tongues::cost_write::CostWrite>("write");
    cost::<thrust_tongues::cost_item::CostItem>("item");
    cost::<thrust_tongues::cost_turn::CostTurn>("turn");
    cost::<thrust_tongues::cost_around::CostAround>("around");
    cost::<thrust_tongues::cost_shift::CostShift>("shift");
    cost::<thrust_tongues::cost_distance::CostDistance>("distance");
    cost::<thrust_tongues::cost_random::CostRandom>("random");
    cost::<thrust_tongues::cost_key::CostKey>("key");
    cost::<thrust_tongues::cost_value::CostValue>("value");
    cost::<thrust_tongues::cost_put::CostPut>("put");
}

const SHARP: [&str; 16] = [
    "empty",
    "a += delta",
    "place.Rotation",
    "100 sums",
    "me.X",
    "me.X = 1",
    "me.Turn",
    "me.DistanceTo",
    "me.Random",
    "me.IsDoing",
    "me.Pressed",
    "me.Position",
    "controls.Held",
    "game.Heard",
    "me.Follow",
    "game.Random",
];

#[test]
#[ignore]
fn what_sharp_costs() {
    let mut registry = Registry::default();
    (thrust_tongues::PROJECT.types)(&mut registry);
    let Ok(part) = registry.find_component("SharpCost") else {
        return println!("no .NET here");
    };
    let mut world = World::default();
    let mut schedule = thrust_tongues::PROJECT.begin(&mut world).unwrap();
    let jobs = Jobs::new(JobsConfig::default()).unwrap();
    let ball = Name { text: "Ball".into() };
    world.spawn((ball, Place::default())).unwrap();
    let things: Vec<_> = (0..THINGS)
        .map(|_| world.spawn((Place::default(),)).unwrap())
        .collect();
    let mut empty = 0.0;
    for (kind, name) in SHARP.iter().enumerate() {
        for thing in &things {
            (part.patch)(&mut world, *thing, &json!({ "kind": kind })).unwrap();
        }
        (0..60).for_each(|_| schedule.run(&mut world, &jobs).unwrap());
        let mut best = f64::MAX;
        for _ in 0..5 {
            let start = Instant::now();
            (0..STEPS).for_each(|_| schedule.run(&mut world, &jobs).unwrap());
            best = best.min(start.elapsed().as_secs_f64() * 1e9 / f64::from(STEPS) / THINGS as f64);
        }
        if kind == 0 {
            empty = best;
            println!("{name}: {best:.0} ns a thing");
        } else {
            println!("{name}: {:.1} ns", (best - empty) / LINES);
        }
    }
}

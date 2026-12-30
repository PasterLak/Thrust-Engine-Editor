use crate::session::{STEP, Session};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use thrust_play::blocks::Me;

const THINGS: u32 = 10_000;
const STEPS: u32 = 120;

fn scene() -> Value {
    let name = |id: u32| json!({ "text": format!("Tree {id}") });
    let signal = |id: u32| {
        let of = format!("Tree {id}.Bar.value > 0.5");
        json!({ "list": [{ "when": "Becomes", "of": of, "does": "Tell", "what": "full" }] })
    };
    let things = (1..=THINGS).map(|id| {
        let place = json!({ "position": [id % 100, id / 100, 0] });
        let mut parts = json!({ "Name": name(id), "Place": place });
        let parent = if id > 100 && id % 2 == 0 { id % 100 + 1 } else { 0 };
        if id % 50 == 0 {
            parts["Signals"] = signal(THINGS - id + 1);
            parts["Bar"] = json!({ "value": 0.2 });
        }
        if id % 500 == 0 {
            parts["Text"] = json!({ "words": format!("{{Tree {id}.Bar.value}}") });
        }
        json!({ "id": id, "parent": parent, "parts": parts })
    });
    json!({ "world": { "Space": { "flat": true } }, "things": things.collect::<Vec<_>>() })
}

fn timed(what: &str, mut work: impl FnMut()) {
    (0..10).for_each(|_| work());
    let mut times: Vec<Duration> = (0..STEPS)
        .map(|_| {
            let start = Instant::now();
            work();
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    println!(
        "{what}: {:.3} ms",
        times[STEPS as usize / 2].as_secs_f64() * 1000.0
    );
}

#[test]
#[ignore]
fn what_ten_thousand_things_cost() {
    let root = std::env::temp_dir().join(format!("thrust-crowd-{}", std::process::id()));
    let mut session = Session::built(&thrust_play::lua::slots::PROJECT, &root).unwrap();
    assert_eq!(session.load(&scene()).unwrap(), Vec::<String>::new());
    timed("a whole step", || session.step().unwrap());
    timed("200 conditions on other things", || {
        let (world, registry) = session.parts();
        thrust_play::play_signals(world, registry, STEP, false).unwrap();
    });
    timed("the texts with values", || session.answer().unwrap());
    timed("all numbers of things", || {
        assert!(crate::eye::places(&mut session.world).unwrap().len() >= THINGS as usize);
    });
    let one = session.world.entities().next().unwrap();
    timed("100 distances to a nested thing", || {
        let me = Me::outside(&mut session.world, one);
        assert!((0..100).all(|_| me.distance("Tree 9998") < 1e6));
    });
    timed("1000 commands from outside", || {
        (0..1000).for_each(|_| Me::outside(&mut session.world, one).set_size(1.0));
    });
    timed("1000 values written by path", || {
        let mut me = Me::outside(&mut session.world, one);
        (0..1000).for_each(|_| me.put_value("Place.scale.x", "1"));
    });
}

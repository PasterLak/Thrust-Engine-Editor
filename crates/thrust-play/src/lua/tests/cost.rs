use super::told::kit;
use super::*;
use std::time::Instant;

const THINGS: usize = 200;
const STEPS: u32 = 60;

fn cost(world: &mut World, body: &str) -> f64 {
    let kit = kit(body);
    let step = |world: &mut World| {
        if let Err(error) = run::<Hero>(world, kit) {
            panic!("{}", error.message);
        }
    };
    (0..5).for_each(|_| step(world));
    let mut best = f64::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        (0..STEPS).for_each(|_| step(world));
        best = best.min(start.elapsed().as_secs_f64() * 1e9 / f64::from(STEPS) / THINGS as f64);
    }
    best
}

#[test]
#[ignore]
fn what_words_cost() {
    let mut world = world_with(THINGS);
    world
        .spawn((crate::Name { text: "Ball".into() }, Place::default()))
        .unwrap();
    let whole = |line: &str| format!("every step {{\n{}}}", format!("    {line}\n").repeat(10));
    let empty = cost(&mut world, "every step {\n    a = 1\n}");
    println!("a thing with an almost empty step: {empty:.0} ns");
    for body in [
        "",
        "when key(\"space\") { a = 1 }",
        "when hear(\"go\") { a = 1 }",
        "when speed < 0 { a = 1 }",
        "when touch(\"Ball\") { a = 1 }",
        "every 5 { a = 1 }",
        "when changes(speed) { a = 1 }",
    ] {
        println!("{body}: {:.0} ns", cost(&mut world, body) - empty);
    }
    for line in [
        "speed = speed + 1",
        "a = speed * 2 + 1",
        "a = coins",
        "coins = 1",
        "a = x",
        "x = 1",
        "a = Body.mass",
        "Body.mass = 2",
        "a = min(1, max(speed, 3))",
        "a = random(1, 6)",
        "a = is_doing(\"run\")",
        "a = thing(\"Ball\")",
        "a = thing(\"Ball\").x",
        "a = vec(1, 2, 3)",
        "aim = vec(1, 2, 3)",
        "a = length(aim)",
        "seen = \"n {speed}\"",
        "if speed < 0 { a = 1 }",
        "turn(1 per second)",
        "a = distance_to(\"Ball\")",
    ] {
        let took = cost(&mut world, &whole(line)) - empty;
        println!("{line}: {:.0} ns", took / 10.0);
    }
}

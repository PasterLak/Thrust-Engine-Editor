use super::*;
use std::time::Instant;

include!("../../../../thrust-tongues/cost.rs");

const THINGS: u32 = 1000;
const LINES: f64 = 10.0;

fn step_of(script: &str) -> f64 {
    let root = project("cost", &[("cost.blocks", script)]);
    let mut session = Session::live(Path::new(""), &root).unwrap();
    let place = json!({ "position": [0.0, 0.0, 0.0] });
    let mut things: Vec<_> = (2..THINGS + 2)
        .map(|id| json!({ "id": id, "parts": { "Place": place, "Bar": {}, "Text": {}, "Cost": {} } }))
        .collect();
    things.push(json!({ "id": 1, "parts": { "Place": place, "Name": { "text": "Ball" } } }));
    assert!(session.load(&json!({ "things": things })).unwrap().is_empty());
    let mut best = f64::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        steps(&mut session, 20);
        best = best.min(start.elapsed().as_secs_f64() * 1e9 / 20.0 / f64::from(THINGS));
    }
    std::fs::remove_dir_all(root).unwrap();
    best
}

#[test]
#[ignore]
fn what_blocks_cost() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let empty = step_of(r#"{"variables":[],"stacks":[{"blocks":[{"is":"when_step"}]}]}"#);
    println!("empty: {empty:.0} ns a thing");
    for (name, line) in COST {
        let own = step_of(&cost_script(line)) - empty;
        println!("{}: {:.1} ns a block", &name[5..], own / LINES);
    }
}

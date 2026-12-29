use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;
use thrust_play::core::math::Vec3;
use thrust_play::core::{Error, Random, Result};
use thrust_play::ecs::World;
use thrust_play::reflect::Registry;
use thrust_play::{Graph, Rulebook, Ways, begin, engine_types, rules};

const SIDE: usize = 100;
const LINKS: usize = 40_000;
const ASKED: usize = 200;

fn mean(name: &str, times: usize, mut work: impl FnMut(usize) -> Result<()>) -> Result<()> {
    let mut all = Vec::new();
    for turn in 0..times {
        let start = Instant::now();
        work(turn)?;
        all.push(start.elapsed().as_secs_f64() * 1e6);
    }
    all.sort_by(f64::total_cmp);
    let sum: f64 = all.iter().sum();
    let slowest = all.last().copied().unwrap_or_default();
    println!("{name}: {:.1} us, slowest {slowest:.1} us", sum / times as f64);
    Ok(())
}

fn links(random: &mut Random) -> Vec<(usize, usize, f32)> {
    let mut all = Vec::new();
    for from in 0..SIDE * SIDE {
        let (x, y) = (from % SIDE, from / SIDE);
        let sides = [(x + 1, y), (x + SIDE - 1, y), (x, y + 1), (x, y + SIDE - 1)];
        for (x, y) in sides {
            let to = (y % SIDE) * SIDE + x % SIDE;
            all.push((from, to, (1 + random.index(9)) as f32));
        }
    }
    all.truncate(LINKS);
    all
}

fn ask(name: &str, graph: &mut dyn Ways) -> Result<()> {
    let mut random = Random::new(2);
    let names: Vec<_> = (0..SIDE * SIDE).map(|node| format!("p{node}")).collect();
    let pairs: Vec<_> = (0..ASKED)
        .map(|_| [random.index(names.len()), random.index(names.len())])
        .collect();
    let pair = |turn: usize| pairs[turn].map(|node| names[node].as_str());
    black_box(graph.reach(&names[0], f32::MAX));
    mean(&format!("{name}, one path"), ASKED, |turn| {
        let [from, to] = pair(turn);
        black_box(graph.way(from, to));
        Ok(())
    })?;
    mean(&format!("{name}, reach within 20"), ASKED, |turn| {
        black_box(graph.reach(pair(turn)[0], 20.0));
        Ok(())
    })?;
    let mut found = 0;
    mean(&format!("{name}, reach of everything"), ASKED, |turn| {
        found = graph.reach(pair(turn)[0], f32::MAX).len();
        Ok(())
    })?;
    println!("  everything is {found} places");
    Ok(())
}

fn main() -> Result<()> {
    let all = links(&mut Random::new(1));
    println!("{} places, {} links", SIDE * SIDE, all.len());
    let mut graph = Graph::new("made");
    for (from, to, cost) in &all {
        graph.link(&format!("p{from}"), &format!("p{to}"), *cost)?;
    }
    ask("made by a script", &mut graph)?;
    mean("made by a script, one link changed and a rebuild", 50, |turn| {
        graph.link("p0", "p1", 1.0 + (turn % 2) as f32)?;
        black_box(graph.cost("p0", "p0"));
        Ok(())
    })?;
    for node in 0..SIDE * SIDE {
        let spot = Vec3::new((node % SIDE) as f32, (node / SIDE) as f32, 0.0);
        graph.put(&format!("p{node}"), spot)?;
    }
    ask("with places in space", &mut graph)?;

    let mut text = String::new();
    for (from, to, cost) in &all {
        writeln!(text, "road(p{from}, p{to}, {cost}).").map_err(|error| Error::new("bench", error))?;
    }
    let mut world = World::default();
    begin(&mut world)?;
    let mut registry = Registry::default();
    engine_types(&mut registry);
    rules::refresh(&mut world, &registry, &text, 1)?;
    let Some(mut book) = world.resource_mut::<Rulebook>() else {
        return Ok(());
    };
    if let Some(mut road) = book.graph("road")? {
        ask("from rules", &mut road)?;
    }
    mean("from rules, one fact changed and a rebuild", 50, |turn| {
        if turn % 2 == 0 {
            book.forget("road(p0, p1, _)")?;
        } else {
            book.know("road(p0, p1, 3)")?;
        }
        black_box(book.graph("road")?.is_some());
        Ok(())
    })?;
    mean("from rules, another fact changed, no rebuild", 50, |turn| {
        book.change(&format!("stage(quest, {turn})"))?;
        black_box(book.graph("road")?.is_some());
        Ok(())
    })
}

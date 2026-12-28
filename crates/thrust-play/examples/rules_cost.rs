use std::hint::black_box;
use std::time::Instant;
use thrust_play::core::Result;
use thrust_play::core::math::Vec3;
use thrust_play::ecs::World;
use thrust_play::reflect::Registry;
use thrust_play::{Body, Name, Place, Rulebook, Thing, begin, engine_types, rules};

const THINGS: u32 = 500;
const STEPS: u32 = 300;
const ASKED: u32 = 1000;
const RULES: &str = "heavy(X) :- body_density(X, M), M >= 700.
close(X, Y) :- near(X, Y), heavy(X), not heavy(Y).
can_open(P, D) :- has_key(P, K), fits(K, D).
fits(red_key, red_door).
";

fn world() -> Result<(World, Registry)> {
    let mut world = World::default();
    begin(&mut world)?;
    let mut registry = Registry::default();
    engine_types(&mut registry);
    for id in 1..=THINGS {
        let text = format!("Crate {id}");
        let place = Place {
            position: Vec3::new((id % 25) as f32 * 2.5, 0.0, (id / 25) as f32 * 2.5),
            ..Place::default()
        };
        let body = Body {
            density: (id * 37 % 1000) as f32,
            ..Body::default()
        };
        world.spawn((Thing { id, parent: 0 }, Name { text }, place, body))?;
    }
    Ok((world, registry))
}

fn best(mut work: impl FnMut() -> Result<()>) -> Result<f64> {
    let mut best = f64::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        for _ in 0..STEPS {
            work()?;
        }
        best = best.min(start.elapsed().as_secs_f64() * 1e6 / f64::from(STEPS));
    }
    Ok(best)
}

fn main() -> Result<()> {
    let (mut world, registry) = world()?;
    let none = best(|| rules::refresh(&mut world, &registry, "", 1))?;
    println!("no rules: {:.0} ns a step", none * 1000.0);
    let plain = "can_open(P, D) :- has_key(P, K), fits(K, D).";
    let told = best(|| rules::refresh(&mut world, &registry, plain, 2))?;
    println!("rules that do not read the scene, {THINGS} things: {told:.1} us a step");
    let still = best(|| rules::refresh(&mut world, &registry, RULES, 3))?;
    println!("rules that read {THINGS} bodies and who is near whom: {still:.1} us a step");
    let bodies: Vec<_> = world.entities().collect();
    let mut step = 0.0_f32;
    let moving = best(|| {
        step += 0.02;
        for (index, entity) in bodies.iter().enumerate() {
            if let Some(mut place) = world.get_mut::<Place>(*entity) {
                place.position.x += (step + index as f32).sin() * 0.05;
            }
        }
        rules::refresh(&mut world, &registry, RULES, 3)
    })?;
    println!("the same while all of them move: {moving:.1} us a step");
    let mut book = world.resource_mut::<Rulebook>();
    let Some(book) = book.as_mut() else {
        return Ok(());
    };
    for id in 1..=THINGS {
        book.know(&format!("has_key(crate_{id}, red_key)"))?;
    }
    let mut ask = |name: &str, work: &mut dyn FnMut(&mut Rulebook) -> Result<()>| -> Result<()> {
        work(book)?;
        let mut best = f64::MAX;
        for _ in 0..5 {
            let start = Instant::now();
            for _ in 0..ASKED {
                work(book)?;
            }
            best = best.min(start.elapsed().as_secs_f64() * 1e9 / f64::from(ASKED));
        }
        println!("{name}: {best:.0} ns");
        Ok(())
    };
    ask("is it true, among 500 answers", &mut |book| {
        book.is_true_as("crate_400", black_box("can_open(me, red_door)"))
            .map(|_| ())
    })?;
    ask("who fits, 1 of 500", &mut |book| {
        book.first_as("crate_400", black_box("can_open(me, What)"))
            .map(|_| ())
    })?;
    ask("tell the same fact again", &mut |book| {
        book.know_as("crate_400", black_box("has_key(me, red_key)"))
    })?;
    let mut stage = 0;
    ask("a new value and the question after it", &mut |book| {
        stage += 1;
        book.change(&format!("stage(quest, {})", stage % 7))?;
        book.is_true(black_box("can_open(crate_400, red_door)"))
            .map(|_| ())
    })
}

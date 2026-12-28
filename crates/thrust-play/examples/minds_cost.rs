use std::time::Instant;
use thrust_play::core::Result;
use thrust_play::core::math::Vec3;
use thrust_play::ecs::World;
use thrust_play::minds::Minds;
use thrust_play::reflect::Registry;
use thrust_play::{Formulas, Mind, Name, Place, Thing, begin, engine_types, part};

const GUARDS: u32 = 1000;
const STEPS: u32 = 200;
const TEXT: &str = "mind guard {
    when health < 20 until health > 80 { flee }
    when near(player, 6) and not heard(peace) { chase hit }
    choose { want 100 - food { eat } want tired * 2 { sleep } want 5 { rest wait 1 } }
}";

struct Guard {
    health: f32,
    food: f32,
    tired: f32,
}
part!(Guard {
    health: 100.0,
    food: 50.0,
    tired: 10.0,
});

fn main() -> Result<()> {
    let mut world = World::default();
    begin(&mut world)?;
    let mut registry = Registry::default();
    engine_types(&mut registry);
    registry.component::<Guard>();
    let place = |x: f32| Place {
        position: Vec3::new(x, 0.0, 0.0),
        ..Place::default()
    };
    let name = |text: String| Name { text };
    world.spawn((Thing { id: 1, parent: 0 }, name("Player".into()), place(0.0)))?;
    let mut guards = Vec::new();
    for id in 0..GUARDS {
        let mind = Mind {
            plan: "guard".into(),
            ..Mind::default()
        };
        let own = (
            Thing {
                id: id + 2,
                parent: 0,
            },
            name(format!("Guard {id}")),
            place(id as f32 * 0.1),
        );
        let guard = world.spawn(own)?;
        world.insert(guard, (mind, Guard::default()))?;
        guards.push(guard);
    }
    let mut minds = Minds::default();
    minds.take(&[TEXT]);
    let mut times = Vec::new();
    for step in 0..STEPS {
        for (index, guard) in guards.iter().enumerate() {
            if let Some(mut own) = world.get_mut::<Guard>(*guard) {
                own.health = ((step as usize + index) % 100) as f32;
            }
        }
        let start = Instant::now();
        minds.think(&mut world, &registry)?;
        times.push(start.elapsed().as_secs_f64() * 1e6);
    }
    times.sort_unstable_by(f64::total_cmp);
    println!(
        "{GUARDS} guards who think: median {:.0} us a step",
        times[times.len() / 2]
    );
    for guard in &guards {
        let values = vec!["Place.position.y = Guard.health / 10".to_owned()];
        world.insert(*guard, (Formulas { values },))?;
    }
    let mut times = Vec::new();
    for step in 0..STEPS {
        for guard in &guards {
            if let Some(mut own) = world.get_mut::<Guard>(*guard) {
                own.health = (step % 100) as f32;
            }
        }
        let start = Instant::now();
        minds.link(&mut world, &registry)?;
        times.push(start.elapsed().as_secs_f64() * 1e6);
    }
    times.sort_unstable_by(f64::total_cmp);
    println!(
        "{GUARDS} linked values that change: median {:.0} us a step",
        times[times.len() / 2]
    );
    Ok(())
}

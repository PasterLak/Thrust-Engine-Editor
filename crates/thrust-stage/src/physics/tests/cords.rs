use super::super::*;
use super::*;
use thrust_ecs::WorldLimits;
use thrust_play::{Joint, Touches};

const DELTA: f32 = 1.0 / 60.0;

fn world() -> World {
    let mut world = World::new(WorldLimits::default());
    world.insert_resource(Gravity::default());
    world.insert_resource(Touches::default());
    world
}

fn block(world: &mut World, motion: Motion, place: Vec3, size: Vec3) -> Entity {
    let place = Place {
        scale: size,
        ..Place::at(place)
    };
    let body = Body {
        motion,
        ..Body::default()
    };
    world.spawn((place, body, Look::default())).unwrap()
}

fn weight(world: &mut World, place: Vec3, joint: Joint) -> Entity {
    let own = block(world, Motion::Free, place, Vec3::splat(0.4));
    world.insert(own, joint).unwrap();
    own
}

fn rope(there: Vec3, length: f32) -> Joint {
    Joint {
        kind: Bond::Rope,
        lies: true,
        here: Vec3::Y * 0.5,
        there,
        length,
        ..Joint::default()
    }
}

fn run(physics: &mut Physics, world: &mut World, steps: u32) {
    for _ in 0..steps {
        physics.step(world, DELTA).unwrap();
    }
}

fn place(world: &World, own: Entity) -> Vec3 {
    world.get::<Place>(own).unwrap().position
}

#[test]
fn a_rope_lies_over_a_beam_and_holds_its_weight() {
    for lies in [true, false] {
        let mut world = world();
        block(&mut world, Motion::Fixed, Vec3::Y * 3.0, Vec3::new(0.3, 0.3, 4.0));
        let joint = Joint {
            lies,
            ..rope(Vec3::new(-2.0, -0.2, 0.0), 2.1)
        };
        let own = weight(&mut world, Vec3::new(1.0, 3.3, 0.0), joint);
        let mut physics = Physics::default();
        run(&mut physics, &mut world, 1);
        world.get_mut::<Joint>(own).unwrap().length = 3.3;
        run(&mut physics, &mut world, 300);
        let shown = world.resource::<RopeLines>();
        assert_eq!(shown.is_some(), lies);
        if let Some(lines) = shown {
            let line = &lines.0[&own];
            let highest = line.points.iter().map(|point| point.y).fold(f32::MIN, f32::max);
            assert!(highest > 3.13 && highest < 3.4, "{highest}");
            assert!(place(&world, own).x > 0.1, "{}", place(&world, own));
            let joint = world.get::<Joint>(own).unwrap();
            assert!(joint.load > 0.4 && !joint.broken, "{}", joint.load);
        }
    }
}

#[test]
fn a_rope_tears_when_told_hangs_on_and_is_mended() {
    let mut world = world();
    let own = weight(&mut world, Vec3::Y * 2.0, rope(Vec3::Y * 2.0, 1.8));
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 120);
    let stood = place(&world, own).y;
    assert!((stood - 2.0).abs() < 0.05, "{stood}");
    world.get_mut::<Joint>(own).unwrap().length = 1.0;
    run(&mut physics, &mut world, 120);
    let lifted = place(&world, own).y;
    assert!((lifted - 2.8).abs() < 0.1, "{lifted}");
    world.get_mut::<Joint>(own).unwrap().strength = 0.1;
    run(&mut physics, &mut world, 60);
    assert!(world.get::<Joint>(own).unwrap().broken);
    let fell = place(&world, own).y;
    assert!(fell < 0.0, "{fell}");
    let line = world.resource::<RopeLines>().unwrap().0[&own].clone();
    assert_eq!(line.joined.iter().filter(|joined| !**joined).count(), 1);
    assert!((line.points[line.points.len() - 1].y - 4.0).abs() < 0.01);
    let mut joint = world.get_mut::<Joint>(own).unwrap();
    (joint.broken, joint.strength) = (false, 0.0);
    run(&mut physics, &mut world, 1);
    assert!(
        world.resource::<RopeLines>().unwrap().0[&own]
            .joined
            .iter()
            .all(|joined| *joined)
    );
    world.despawn(own);
    run(&mut physics, &mut world, 2);
    assert!(world.resource::<RopeLines>().is_none() && physics.cords.cordage.is_empty());
}

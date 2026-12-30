#![allow(clippy::unwrap_used)]
use super::*;
use thrust_ecs::WorldLimits;
use thrust_play::{Body, Gravity, Look, Motion, Place, Shape, Thing};

const STEP: f32 = 1.0 / 60.0;

fn room() -> World {
    let mut world = World::new(WorldLimits::default());
    world.insert_resource(Gravity::default());
    let floor = Place {
        position: Vec3::new(0.0, -0.5, 0.0),
        scale: Vec3::new(10.0, 1.0, 10.0),
        ..Place::default()
    };
    let still = Body {
        motion: Motion::Fixed,
        ..Body::default()
    };
    world
        .spawn((Thing { id: 1, parent: 0 }, floor, Look::default(), still))
        .unwrap();
    world
}

fn ball(world: &mut World, at: Vec3, motion: Motion) -> Entity {
    let place = Place {
        position: at,
        scale: Vec3::splat(0.4),
        ..Place::default()
    };
    let look = Look {
        shape: Shape::Ball,
        ..Look::default()
    };
    let body = Body {
        motion,
        ..Body::default()
    };
    world
        .spawn((Thing { id: 9, parent: 0 }, place, look, body))
        .unwrap()
}

fn sheet(world: &mut World, height: f32, hung: Hung) -> Entity {
    let cloth = Cloth {
        hoist: Vec3::new(-0.5, 0.0, -0.5),
        edge: Vec3::Z,
        fly: Vec3::X,
        cells_out: 16,
        cells_along: 16,
        wind: Vec3::ZERO,
        turbulence: 0.0,
        hung,
        touches: true,
        ..Cloth::default()
    };
    let place = Place::at(Vec3::Y * height);
    world
        .spawn((Thing { id: 20, parent: 0 }, place, cloth, Look::default()))
        .unwrap()
}

fn run(world: &mut World, physics: &mut Physics, cloths: &mut Cloths, steps: usize) {
    for _ in 0..steps {
        physics.step(world, STEP).unwrap();
        cloths.step(world, physics, STEP).unwrap();
    }
}

fn heights(world: &World, cloth: Entity) -> [f32; 2] {
    let folds = &world.resource::<Weaves>().unwrap().0[&cloth];
    let up = world.get::<Place>(cloth).unwrap().position.y;
    let heights = || folds.positions.iter().map(|place| place.y + up);
    [
        heights().fold(f32::MAX, f32::min),
        heights().fold(f32::MIN, f32::max),
    ]
}

#[test]
fn a_loose_sheet_falls_over_a_ball_and_lies_on_the_floor() {
    let (mut world, mut physics, mut cloths) = (room(), Physics::default(), Cloths::default());
    ball(&mut world, Vec3::Y * 0.2, Motion::Fixed);
    let cloth = sheet(&mut world, 0.6, Hung::Loose);
    run(&mut world, &mut physics, &mut cloths, 180);
    let [low, high] = heights(&world, cloth);
    assert!((0.36..0.5).contains(&high), "{high}");
    assert!((-0.02..0.15).contains(&low), "{low}");
    world.get_mut::<Cloth>(cloth).unwrap().renew = true;
    run(&mut world, &mut physics, &mut cloths, 2);
    assert!(heights(&world, cloth)[0] > 0.55);
}

#[test]
fn a_net_at_its_corners_catches_a_ball() {
    let (mut world, mut physics, mut cloths) = (room(), Physics::default(), Cloths::default());
    let ball = ball(&mut world, Vec3::Y * 1.6, Motion::Free);
    world.get_mut::<Body>(ball).unwrap().mass = 0.3;
    let net = sheet(&mut world, 1.0, Hung::Corners);
    run(&mut world, &mut physics, &mut cloths, 240);
    let height = world.get::<Place>(ball).unwrap().position.y;
    assert!((0.6..1.25).contains(&height), "{height}");
    assert!(heights(&world, net)[1] > 0.99);
}

#[test]
fn fingers_lift_a_sheet_and_drop_it() {
    let (mut world, mut physics, mut cloths) = (room(), Physics::default(), Cloths::default());
    let cloth = sheet(&mut world, 0.05, Hung::Loose);
    let finger = world
        .spawn((
            Thing { id: 30, parent: 0 },
            Place::at(Vec3::Y * 0.02),
            Pinch::default(),
        ))
        .unwrap();
    run(&mut world, &mut physics, &mut cloths, 60);
    world.get_mut::<Pinch>(finger).unwrap().on = true;
    for _ in 0..60 {
        world.get_mut::<Place>(finger).unwrap().position.y += 0.01;
        run(&mut world, &mut physics, &mut cloths, 1);
    }
    assert!(world.get::<Pinch>(finger).unwrap().holds);
    assert!(heights(&world, cloth)[1] > 0.55);
    world.get_mut::<Pinch>(finger).unwrap().on = false;
    run(&mut world, &mut physics, &mut cloths, 120);
    assert!(heights(&world, cloth)[1] < 0.5);
}

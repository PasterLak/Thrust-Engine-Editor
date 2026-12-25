use super::*;
use thrust_ecs::WorldLimits;

const DELTA: f32 = 1.0 / 60.0;

fn world() -> World {
    let mut world = World::new(WorldLimits::default());
    world.insert_resource(Gravity::default());
    world.insert_resource(Touches::default());
    let ground = Body {
        motion: Motion::Fixed,
        ..Body::default()
    };
    let place = Place {
        scale: Vec3::new(20.0, 1.0, 20.0),
        ..Place::default()
    };
    let look = Look {
        shape: Shape::Plane,
        ..Look::default()
    };
    world.spawn((place, ground, look)).unwrap();
    world
}

fn run(physics: &mut Physics, world: &mut World, steps: u32) -> usize {
    let mut touches = 0;
    for _ in 0..steps {
        physics.step(world, DELTA).unwrap();
        touches += world.resource::<Touches>().unwrap().list.len();
    }
    touches
}

#[test]
fn a_box_falls_lands_once_and_rests_on_the_ground() {
    let mut world = world();
    let falling = world
        .spawn((Place::at(Vec3::Y * 3.0), Body::default(), Look::default()))
        .unwrap();
    let mut physics = Physics::default();
    let touches = run(&mut physics, &mut world, 240);
    let height = world.get::<Place>(falling).unwrap().position.y;
    assert!((height - 0.5).abs() < 0.02, "{height}");
    assert!((1..=3).contains(&touches), "{touches}");
    assert!(world.get::<Body>(falling).unwrap().grounded);
}

#[test]
fn scripts_can_push_move_and_remove_bodies() {
    let mut world = world();
    let ball = world
        .spawn((Place::at(Vec3::Y * 0.5), Body::default(), Look::default()))
        .unwrap();
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 5);
    world.get_mut::<Body>(ball).unwrap().velocity = Vec3::Y * 5.0;
    run(&mut physics, &mut world, 10);
    assert!(world.get::<Place>(ball).unwrap().position.y > 1.0);
    world.get_mut::<Place>(ball).unwrap().position = Vec3::new(4.0, 9.0, 0.0);
    run(&mut physics, &mut world, 1);
    assert!(world.get::<Place>(ball).unwrap().position.y > 8.0);
    world.despawn(ball);
    run(&mut physics, &mut world, 1);
    assert_eq!((physics.kept.len(), physics.owners.len()), (1, 1));
}

#[test]
fn a_child_body_falls_in_the_world_and_keeps_its_parent() {
    let mut world = world();
    let parent = Place {
        position: Vec3::new(2.0, 5.0, 0.0),
        rotation: Vec3::new(0.0, 90.0, 0.0),
        ..Place::default()
    };
    world.spawn((parent, Thing { id: 1, parent: 0 })).unwrap();
    let child = Thing { id: 2, parent: 1 };
    let child = world
        .spawn((Place::default(), child, Body::default(), Look::default()))
        .unwrap();
    run(&mut Physics::default(), &mut world, 240);
    let height = world.get::<Place>(child).unwrap().position.y;
    assert!((height + 4.5).abs() < 0.02, "{height}");
}

#[test]
fn flat_things_stay_flat_and_stand_on_tiles() {
    let mut world = World::new(WorldLimits::default());
    world.insert_resource(Gravity::default());
    world.insert_resource(Touches::default());
    let still = Body {
        motion: Motion::Fixed,
        ..Body::default()
    };
    let map = Tiles {
        map: "000000\n000000".into(),
        ..Tiles::default()
    };
    world
        .spawn((Place::at(Vec3::new(-3.0, 0.0, 0.0)), still, map))
        .unwrap();
    let ball = Sprite {
        figure: Figure::Circle,
        ..Sprite::default()
    };
    let ball = world
        .spawn((Place::at(Vec3::new(0.2, 3.0, 4.0)), Body::default(), ball))
        .unwrap();
    run(&mut Physics::default(), &mut world, 240);
    let place = world.get::<Place>(ball).unwrap();
    assert!((place.position.y - 0.5).abs() < 0.02, "{}", place.position.y);
    assert_eq!(
        (place.position.z, place.rotation.x, place.rotation.y),
        (4.0, 0.0, 0.0)
    );
    assert!(world.get::<Body>(ball).unwrap().grounded);
}

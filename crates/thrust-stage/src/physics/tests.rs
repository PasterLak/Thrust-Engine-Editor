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

fn flat_world(tiles: Tiles) -> World {
    let mut world = World::new(WorldLimits::default());
    world.insert_resource(Gravity::default());
    world.insert_resource(Touches::default());
    let still = Body {
        motion: Motion::Fixed,
        ..Body::default()
    };
    world.spawn((Place::default(), still, tiles)).unwrap();
    world
}

fn hero(world: &mut World, at: Vec3, speed: Vec3, figure: Figure) -> Entity {
    let body = Body {
        velocity: speed,
        upright: true,
        friction: 0.0,
        bounce: 0.0,
        ..Body::default()
    };
    let sprite = Sprite {
        figure,
        ..Sprite::default()
    };
    world.spawn((Place::at(at), body, sprite)).unwrap()
}

#[test]
fn a_platform_open_from_below_lets_a_jump_in_and_carries_it() {
    for figure in [Figure::Square, Figure::Circle] {
        let mut world = flat_world(Tiles {
            map: "....\n1111\n....\n....\n....\n0000".into(),
            kinds: "#-".into(),
            ..Tiles::default()
        });
        let hero = hero(&mut world, Vec3::new(2.0, -4.4, 0.0), Vec3::Y * 12.0, figure);
        let mut physics = Physics::default();
        run(&mut physics, &mut world, 180);
        let height = |world: &World| world.get::<Place>(hero).unwrap().position.y;
        assert!((height(&world) + 0.5).abs() < 0.05, "{}", height(&world));
        assert!(world.get::<Body>(hero).unwrap().grounded);
        world.get_mut::<Body>(hero).unwrap().through = true;
        run(&mut physics, &mut world, 20);
        world.get_mut::<Body>(hero).unwrap().through = false;
        run(&mut physics, &mut world, 160);
        assert!((height(&world) + 4.5).abs() < 0.05, "{}", height(&world));
    }
}

#[test]
fn a_hero_runs_up_a_slope_of_tiles_without_getting_stuck() {
    for figure in [Figure::Square, Figure::Circle] {
        let mut world = flat_world(Tiles {
            map: "......1000\n.....10000\n....100000\n0000000000".into(),
            kinds: "#/".into(),
            ..Tiles::default()
        });
        let hero = hero(&mut world, Vec3::new(1.0, -2.45, 0.0), Vec3::ZERO, figure);
        let mut physics = Physics::default();
        for _ in 0..150 {
            world.get_mut::<Body>(hero).unwrap().velocity.x = 4.0;
            physics.step(&mut world, DELTA).unwrap();
        }
        let place = world.get::<Place>(hero).unwrap().position;
        assert!(place.x > 6.0 && place.y > -0.6, "{figure:?} {place}");
    }
}

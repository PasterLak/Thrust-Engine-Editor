use super::*;
use thrust_ecs::WorldLimits;
use thrust_play::{Bond, Joint, Wheel};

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
fn a_solid_child_goes_along_with_a_parent_that_turns_or_moves_away() {
    let mut world = World::new(WorldLimits::default());
    world.insert_resource(Touches::default());
    let parent = world
        .spawn((Place::default(), Thing { id: 1, parent: 0 }))
        .unwrap();
    let carried = Body {
        motion: Motion::Carried,
        ..Body::default()
    };
    let place = Place {
        scale: Vec3::new(4.0, 1.0, 1.0),
        ..Place::at(Vec3::Y)
    };
    let child = world
        .spawn((place, carried, Look::default(), Thing { id: 2, parent: 1 }))
        .unwrap();
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 1);
    let handle = physics.kept[&child].handle;
    for step in 1..=90 {
        *world.get_mut::<Place>(parent).unwrap() = Place {
            position: Vec3::Z * step as f32 * 0.1,
            rotation: Vec3::Y * step as f32,
            ..Place::default()
        };
        run(&mut physics, &mut world, 1);
    }
    assert!(physics.kept[&child].handle == handle);
    let body = physics.world.bodies.get(handle).unwrap();
    let way = Quat::from_array(body.position().rotation.to_array()) * Vec3::X;
    assert!((way - Vec3::NEG_Z).length() < 0.01, "{way}");
    assert!((plain(body.translation()) - Vec3::new(0.0, 1.0, 9.0)).length() < 0.01);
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

fn joined(world: &mut World, place: Vec3, joint: Joint) -> Entity {
    let small = Place {
        scale: Vec3::splat(0.5),
        ..Place::at(place)
    };
    world
        .spawn((small, Body::default(), Look::default(), joint))
        .unwrap()
}

#[test]
fn a_rope_holds_a_weight_at_its_length_and_feels_it() {
    let mut world = world();
    let joint = Joint {
        kind: Bond::Rope,
        there: Vec3::Y * 2.0,
        length: 2.5,
        ..Joint::default()
    };
    let weight = joined(&mut world, Vec3::Y * 4.0, joint);
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 400);
    let height = world.get::<Place>(weight).unwrap().position.y;
    assert!((height - 3.5).abs() < 0.05, "{height}");
    let joint = world.get::<Joint>(weight).unwrap();
    let pull = 9.81 * 0.125;
    assert!((joint.load - pull).abs() < pull * 0.1, "{} {pull}", joint.load);
    assert!((joint.turned - 2.5).abs() < 0.05);
    world.get_mut::<Joint>(weight).unwrap().strength = 1.0;
    run(&mut physics, &mut world, 1);
    world.get_mut::<Body>(weight).unwrap().velocity = Vec3::NEG_Y;
    run(&mut physics, &mut world, 200);
    assert!(world.get::<Joint>(weight).unwrap().broken);
    assert!(world.get::<Place>(weight).unwrap().position.y < 0.3);
}

#[test]
fn a_hinge_turns_with_its_motor_and_stops_at_its_end() {
    let mut world = world();
    let joint = Joint {
        here: Vec3::X * -0.5,
        motor: true,
        speed: 90.0,
        limited: true,
        low: 0.0,
        high: 60.0,
        ..Joint::default()
    };
    let door = joined(&mut world, Vec3::Y * 2.0, joint);
    world.insert(door, Thing { id: 3, parent: 0 }).unwrap();
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 30);
    let turned = world.get::<Joint>(door).unwrap().turned;
    assert!((turned - 45.0).abs() < 4.0, "{turned}");
    physics.clear();
    run(&mut physics, &mut world, 90);
    let turned = world.get::<Joint>(door).unwrap().turned;
    let place = world.get::<Place>(door).unwrap();
    assert!((place.position.y - 2.0).abs() < 0.05);
    assert!(
        (place.rotation.y - turned).abs() < 0.5,
        "{turned} {}",
        place.rotation
    );
    world.get_mut::<Joint>(door).unwrap().speed = -90.0;
    run(&mut physics, &mut world, 120);
    assert!(world.get::<Joint>(door).unwrap().turned.abs() < 2.0);
}

#[test]
fn a_cleared_physics_ties_named_things_as_before() {
    let mut world = world();
    let post = Body {
        motion: Motion::Fixed,
        ..Body::default()
    };
    let named = |id: u32| (Thing { id, parent: 0 }, thrust_play::Name { text: "Post".into() });
    let far = Place::at(Vec3::new(0.0, 5.0, 0.0));
    let (thing, name) = named(7);
    world.spawn((far, post, Look::default(), thing, name)).unwrap();
    let joint = Joint {
        kind: Bond::Hinge,
        to: "Post".into(),
        here: Vec3::X * -2.0,
        axis: Vec3::Z,
        limited: true,
        low: -30.0,
        high: 30.0,
        ..Joint::default()
    };
    let arm = joined(&mut world, Vec3::new(1.0, 5.0, 0.0), joint);
    let mut thing = Some(Thing { id: 9, parent: 0 });
    world.insert(arm, thing.take().unwrap()).unwrap();
    let mut physics = Physics::default();
    for _ in 0..4 {
        run(&mut physics, &mut world, 60);
        physics.clear();
    }
    run(&mut physics, &mut world, 60);
    let joint = world.get::<Joint>(arm).unwrap();
    assert_eq!((joint.partner, joint.owner), (7, 9));
    assert!((joint.turned + 30.0).abs() < 2.0, "{}", joint.turned);
    let place = world.get::<Place>(arm).unwrap().position;
    assert!((place.distance(Vec3::Y * 5.0) - 1.0).abs() < 0.05, "{place}");
}

fn car(world: &mut World, at: Vec3, flat: bool) -> (Entity, Vec<Entity>) {
    world.insert_resource(thrust_play::Space {
        flat,
        ..Default::default()
    });
    let named = |id, parent| Thing { id, parent };
    let own = Car {
        keys: false,
        size: if flat {
            Vec3::new(4.0, 0.6, 1.0)
        } else {
            Vec3::new(1.8, 0.6, 4.0)
        },
        ..Car::default()
    };
    let car = world
        .spawn((Place::at(at), Body::default(), own, named(1, 0)))
        .unwrap();
    let mut wheels = Vec::new();
    let places: &[(f32, f32)] = if flat {
        &[(1.4, 0.0), (-1.4, 0.0)]
    } else {
        &[(-0.8, -1.3), (0.8, -1.3), (-0.8, 1.3), (0.8, 1.3)]
    };
    for (index, (x, z)) in places.iter().enumerate() {
        let wheel = Wheel {
            steers: !flat && *z < 0.0,
            ..Wheel::default()
        };
        let place = Place::at(Vec3::new(*x, -0.3, *z));
        wheels.push(world.spawn((place, wheel, named(index as u32 + 2, 1))).unwrap());
    }
    (car, wheels)
}

fn ground_of(world: &mut World) -> Entity {
    let mut query = world.query::<(Entity, &Look), ()>().unwrap();
    query.on(world).unwrap().iter().next().unwrap().0
}

fn wide_world() -> World {
    let mut world = world();
    let ground = ground_of(&mut world);
    world.get_mut::<Place>(ground).unwrap().scale = Vec3::new(400.0, 1.0, 400.0);
    world
}

#[test]
fn a_car_rests_on_its_springs_where_it_was_drawn() {
    for flat in [false, true] {
        let mut world = wide_world();
        let (car, wheels) = car(&mut world, Vec3::Y * 0.65, flat);
        let mut physics = Physics::default();
        run(&mut physics, &mut world, 240);
        let place = world.get::<Place>(car).unwrap();
        assert!(
            (place.position - Vec3::Y * 0.65).length() < 0.02,
            "{flat} {}",
            place.position
        );
        assert!(place.rotation.length() < 0.5, "{}", place.rotation);
        for wheel in wheels {
            let wheel = world.get::<Wheel>(wheel).unwrap();
            assert!(wheel.on_ground && wheel.lift.abs() < 0.02, "{}", wheel.lift);
        }
    }
}

#[test]
fn a_car_drives_steers_and_brakes() {
    let mut world = wide_world();
    let (car, wheels) = car(&mut world, Vec3::Y * 0.65, false);
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 30);
    world.get_mut::<Car>(car).unwrap().drive = 1.0;
    run(&mut physics, &mut world, 180);
    let speed = world.get::<Car>(car).unwrap().speed;
    assert!((10.0..21.0).contains(&speed), "{speed}");
    let place = world.get::<Place>(car).unwrap();
    assert!(
        place.position.z < -15.0 && place.position.x.abs() < 0.2,
        "{}",
        place.position
    );
    assert!(world.get::<Wheel>(wheels[0]).unwrap().angle != 0.0);
    world.get_mut::<Car>(car).unwrap().turn = 1.0;
    run(&mut physics, &mut world, 60);
    let place = world.get::<Place>(car).unwrap();
    assert!(
        place.rotation.y < -15.0 && place.rotation.z.abs() < 15.0,
        "{}",
        place.rotation
    );
    let from = {
        let mut own = world.get_mut::<Car>(car).unwrap();
        (own.drive, own.turn, own.stop) = (0.0, 0.0, true);
        own.speed
    };
    run(&mut physics, &mut world, 300);
    let speed = world.get::<Car>(car).unwrap().speed;
    assert!(speed.abs() < 0.05 && from > 5.0, "{from} {speed}");
}

#[test]
fn a_parked_car_stays_on_a_slope() {
    let mut world = wide_world();
    let ground = ground_of(&mut world);
    world.get_mut::<Place>(ground).unwrap().rotation = Vec3::new(12.0, 0.0, 8.0);
    let (car, _) = car(&mut world, Vec3::Y * 0.9, false);
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 120);
    let from = world.get::<Place>(car).unwrap().position;
    run(&mut physics, &mut world, 300);
    let to = world.get::<Place>(car).unwrap().position;
    assert!(from.distance(to) < 0.05, "{from} {to}");
}

#[test]
fn a_flat_car_climbs_over_a_step() {
    let mut world = wide_world();
    let (car, _) = car(&mut world, Vec3::Y * 0.65, true);
    let step = Body {
        motion: Motion::Fixed,
        ..Body::default()
    };
    let place = Place {
        position: Vec3::new(8.0, 0.0, 0.0),
        scale: Vec3::new(4.0, 0.3, 1.0),
        ..Place::default()
    };
    world.spawn((place, step, Sprite::default())).unwrap();
    world.get_mut::<Car>(car).unwrap().drive = 0.6;
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 240);
    let place = world.get::<Place>(car).unwrap();
    assert!(
        place.position.x > 14.0 && place.rotation.z.abs() < 10.0,
        "{} {}",
        place.position,
        place.rotation
    );
    assert_eq!(place.position.z, 0.0);
}

#[test]
fn bodies_pass_through_the_groups_they_name() {
    let mut world = world();
    let boxed = |y: f32, group: &str, passes: &[&str]| {
        let body = Body {
            group: group.into(),
            passes: passes.iter().map(|name| (*name).to_owned()).collect(),
            ..Body::default()
        };
        (Place::at(Vec3::Y * y), body, Look::default())
    };
    let ghost = world.spawn(boxed(4.0, "Ghosts", &["Walls"])).unwrap();
    let mut wall = boxed(2.0, "walls ", &[]);
    wall.1.motion = Motion::Fixed;
    world.spawn(wall).unwrap();
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 240);
    let height = |world: &World| world.get::<Place>(ghost).unwrap().position.y;
    assert!((height(&world) - 0.5).abs() < 0.02, "{}", height(&world));
    world.get_mut::<Body>(ghost).unwrap().passes.clear();
    world.get_mut::<Place>(ghost).unwrap().position.y = 4.0;
    run(&mut physics, &mut world, 240);
    assert!((height(&world) - 3.0).abs() < 0.02, "{}", height(&world));
    world.get_mut::<Place>(ghost).unwrap().position.y = 9.0;
    run(&mut physics, &mut world, 2);
    assert_eq!(world.resource::<Touches>().unwrap().ended.len(), 0);
}

#[test]
fn the_end_of_a_touch_is_told_once() {
    let mut world = world();
    let falling = world
        .spawn((Place::at(Vec3::Y * 0.5), Body::default(), Look::default()))
        .unwrap();
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 30);
    world.get_mut::<Place>(falling).unwrap().position.y = 9.0;
    let mut ended = 0;
    for _ in 0..10 {
        run(&mut physics, &mut world, 1);
        ended += world.resource::<Touches>().unwrap().ended.len();
    }
    assert_eq!(ended, 1);
}

#[test]
fn a_click_finds_the_body_it_points_at() {
    let mut world = world();
    let far = world
        .spawn((
            Place::at(Vec3::new(0.0, 1.5, -6.0)),
            Body::default(),
            Look::default(),
        ))
        .unwrap();
    let around = Place::at(Vec3::new(0.0, 1.5, 0.0));
    world.spawn((around, Body::default(), Look::default())).unwrap();
    let mut physics = Physics::default();
    run(&mut physics, &mut world, 1);
    let eye = Vec3::new(0.0, 1.5, 0.0);
    assert_eq!(physics.aimed(eye, Vec3::NEG_Z), Some(far));
    assert_eq!(physics.aimed(eye, Vec3::Y), None);
}

fn rested(world: &mut World, thing: Entity) -> f32 {
    let mut physics = Physics::default();
    run(&mut physics, world, 240);
    world.get::<Place>(thing).unwrap().position.y
}

#[test]
fn an_own_shape_replaces_the_one_of_the_look() {
    let mut world = world();
    let shape = Collider {
        offset: Vec3::Y,
        size: Vec3::new(1.0, 3.0, 1.0),
        ..Collider::default()
    };
    let body = Body {
        upright: true,
        ..Body::default()
    };
    let thing = world
        .spawn((Place::at(Vec3::Y * 3.0), body, Look::default(), shape))
        .unwrap();
    let height = rested(&mut world, thing);
    assert!((height - 0.5).abs() < 0.02, "{height}");
    world.get_mut::<Collider>(thing).unwrap().offset = Vec3::ZERO;
    world.get_mut::<Place>(thing).unwrap().position = Vec3::Y * 3.0;
    let height = rested(&mut world, thing);
    assert!((height - 1.5).abs() < 0.02, "{height}");
}

#[test]
fn a_shape_without_a_body_stands_still_and_a_look_alone_stops_nothing() {
    let mut world = world();
    let falling = |world: &mut World, x: f32| {
        world
            .spawn((
                Place::at(Vec3::new(x, 4.0, 0.0)),
                Body::default(),
                Look::default(),
            ))
            .unwrap()
    };
    let [on_shape, on_look] = [0.0, 5.0].map(|x| falling(&mut world, x));
    let wide = |x: f32| Place {
        scale: Vec3::new(3.0, 1.0, 3.0),
        ..Place::at(Vec3::new(x, 1.0, 0.0))
    };
    let shelf = world.spawn((wide(0.0), Collider::default())).unwrap();
    world.spawn((wide(5.0), Look::default())).unwrap();
    let height = rested(&mut world, on_shape);
    assert!((height - 2.0).abs() < 0.02, "{height}");
    let height = world.get::<Place>(on_look).unwrap().position.y;
    assert!((height - 0.5).abs() < 0.02, "{height}");
    assert_eq!(world.get::<Place>(shelf).unwrap().position.y, 1.0);
}

mod pieces;

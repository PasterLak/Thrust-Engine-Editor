use super::*;
use thrust_ecs::WorldLimits;
use thrust_play::{Body, CharacterController, Gravity, Look, Motion, Thing, Touches};

const DELTA: f32 = 1.0 / 60.0;

#[test]
fn a_wall_pulls_the_camera_closer_and_it_eases_back() {
    let mut world = World::new(WorldLimits::default());
    world.insert_resource(Gravity::default());
    world.insert_resource(Touches::default());
    let fixed = || Body {
        motion: Motion::Fixed,
        ..Body::default()
    };
    let floor = Place {
        position: Vec3::NEG_Y * 0.5,
        scale: Vec3::new(40.0, 1.0, 40.0),
        ..Place::default()
    };
    world.spawn((floor, fixed(), Look::default())).unwrap();
    let wall = Place {
        position: Vec3::new(0.0, 2.0, 2.5),
        scale: Vec3::new(10.0, 4.0, 1.0),
        ..Place::default()
    };
    let wall = world.spawn((wall, fixed(), Look::default())).unwrap();
    let name = Name { text: "Hero".into() };
    let thing = |id| Thing { id, parent: 0 };
    world
        .spawn((
            thing(1),
            name,
            Place::default(),
            Body::default(),
            CharacterController::default(),
        ))
        .unwrap();
    let arm = CameraArm {
        target: "Hero".into(),
        ..CameraArm::default()
    };
    let camera = world.spawn((thing(2), Place::default(), arm)).unwrap();
    let mut physics = Physics::default();
    let mut run = |world: &mut World, steps: usize| {
        for _ in 0..steps {
            physics.step(world, DELTA).unwrap();
            step(world, &physics, DELTA).unwrap();
        }
        world.get::<Place>(camera).unwrap().position
    };
    let near = run(&mut world, 5);
    assert!((near - Vec3::new(0.35, 1.5, 1.84)).length() < 0.05, "{near}");
    world.get_mut::<Place>(wall).unwrap().position.z = 20.0;
    let soon = run(&mut world, 2);
    assert!(soon.z > near.z && soon.z < 2.6, "{soon}");
    let far = run(&mut world, 120);
    assert!((far.z - 3.3).abs() < 0.05, "{far}");
}

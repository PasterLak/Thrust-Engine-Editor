use super::*;
use thrust_ecs::WorldLimits;
use thrust_play::{Gravity, Look, Shape};

const STEP: f32 = 1.0 / 60.0;

struct Room {
    world: World,
    physics: Physics,
    grasps: Grasps,
    hand: Entity,
    cube: Entity,
}

fn room(tool: bool) -> Room {
    let mut world = World::new(WorldLimits::default());
    world.insert_resource(Gravity::default());
    let look = || Look {
        shape: Shape::Box,
        ..Look::default()
    };
    let floor = Place {
        position: Vec3::new(0.0, -0.5, 0.0),
        scale: Vec3::new(20.0, 1.0, 20.0),
        ..Place::default()
    };
    let still = Body {
        motion: Motion::Fixed,
        ..Body::default()
    };
    world
        .spawn((Thing { id: 1, parent: 0 }, floor, look(), still))
        .unwrap();
    let place = Place {
        position: Vec3::new(0.0, 0.05, -2.0),
        scale: Vec3::splat(0.1),
        ..Place::default()
    };
    let own = Handheld {
        tool,
        ..Handheld::default()
    };
    let cube = world
        .spawn((Thing { id: 2, parent: 0 }, place, look(), Body::default(), own))
        .unwrap();
    let hand = Place::at(Vec3::new(0.0, 0.05, 0.0));
    let hand = world
        .spawn((
            Thing { id: 3, parent: 0 },
            hand,
            Grasp::default(),
            Tracked::default(),
        ))
        .unwrap();
    Room {
        world,
        physics: Physics::default(),
        grasps: Grasps::default(),
        hand,
        cube,
    }
}

impl Room {
    fn run(&mut self, steps: usize, mut guide: impl FnMut(&mut Place)) {
        for _ in 0..steps {
            guide(&mut self.world.get_mut::<Place>(self.hand).unwrap());
            self.grasps.step(&mut self.world, &self.physics, STEP).unwrap();
            self.physics.step(&mut self.world, STEP).unwrap();
        }
    }

    fn squeeze(&mut self, squeeze: f32) {
        self.world.get_mut::<Tracked>(self.hand).unwrap().squeeze = squeeze;
    }

    fn cube(&self) -> Place {
        let place = self.world.get::<Place>(self.cube).unwrap();
        let mut own = Place::at(place.position);
        own.set_turn(place.turn());
        own
    }
}

#[test]
fn a_far_thing_flies_into_the_hand_and_turns_with_it() {
    let mut room = room(false);
    room.run(3, |_| {});
    assert_eq!(room.world.get::<Grasp>(room.hand).unwrap().near, 2);
    room.squeeze(1.0);
    room.run(1, |_| {});
    room.run(60, |hand| hand.position.y = 1.0);
    let at = room.cube().position;
    assert!(at.abs_diff_eq(Vec3::Y, 0.03), "{at}");
    assert_eq!(room.world.get::<Handheld>(room.cube).unwrap().hand, 3);
    let mut turned = 0.0;
    room.run(60, |hand| {
        turned += 1.0;
        hand.set_turn(Quat::from_rotation_y(f32::to_radians(turned)));
    });
    room.run(10, |_| {});
    let turn = room.cube().turn();
    assert!(
        turn.angle_between(Quat::from_rotation_y(f32::to_radians(60.0))) < 0.05,
        "{turn}"
    );
}

#[test]
fn a_thing_let_go_in_motion_is_thrown() {
    let mut room = room(false);
    room.run(3, |_| {});
    room.squeeze(1.0);
    room.run(1, |_| {});
    room.run(60, |hand| hand.position.y = 1.0);
    room.run(20, |hand| hand.position.x += 3.0 * STEP);
    room.squeeze(0.0);
    room.run(2, |_| {});
    let velocity = room.world.get::<Body>(room.cube).unwrap().velocity;
    assert!((velocity.x - 3.0).abs() < 0.3, "{velocity}");
    assert_eq!(room.world.get::<Grasp>(room.hand).unwrap().holds, 0);
    assert_eq!(room.world.get::<Handheld>(room.cube).unwrap().hand, 0);
}

#[test]
fn a_tool_points_where_the_hand_points_and_goes_along_when_it_leaps() {
    let mut room = room(true);
    room.world
        .get_mut::<Place>(room.cube)
        .unwrap()
        .set_turn(Quat::from_rotation_y(1.0));
    room.run(3, |_| {});
    room.squeeze(1.0);
    room.run(1, |_| {});
    room.run(60, |hand| hand.position.y = 1.0);
    assert!(room.cube().turn().angle_between(Quat::IDENTITY) < 0.03);
    room.run(1, |hand| hand.position = Vec3::new(8.0, 1.0, 5.0));
    room.run(10, |_| {});
    let at = room.cube().position;
    assert!(at.abs_diff_eq(Vec3::new(8.0, 1.0, 5.0), 0.05), "{at}");
}

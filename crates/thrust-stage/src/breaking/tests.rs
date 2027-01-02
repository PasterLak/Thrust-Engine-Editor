use super::*;
use thrust_ecs::WorldLimits;
use thrust_play::{Gravity, Touches};

const DELTA: f32 = 1.0 / 60.0;

struct Yard {
    world: World,
    physics: Physics,
}

impl Yard {
    fn new() -> Self {
        let mut world = World::new(WorldLimits::default());
        world.insert_resource(Gravity::default());
        world.insert_resource(Touches::default());
        let mut own = Self {
            world,
            physics: Physics::default(),
        };
        own.put(
            1,
            Motion::Fixed,
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(40.0, 1.0, 40.0),
        );
        own
    }

    fn put(&mut self, id: u32, motion: Motion, place: Vec3, size: Vec3) -> Entity {
        let place = Place {
            scale: size,
            ..Place::at(place)
        };
        let body = Body {
            motion,
            density: 1.0,
            ..Body::default()
        };
        let thing = Thing { id, parent: 0 };
        self.world.spawn((place, body, Look::default(), thing)).unwrap()
    }

    fn run(&mut self, steps: u32) {
        for _ in 0..steps {
            self.physics.step(&mut self.world, DELTA).unwrap();
            step(&mut self.world, &mut self.physics, DELTA).unwrap();
        }
    }

    fn throw(&mut self, id: u32, size: f32, density: f32, speed: f32) -> Entity {
        let ball = self.put(id, Motion::Free, Vec3::new(0.0, 1.5, 1.5), Vec3::splat(size));
        let mut body = self.world.get_mut::<Body>(ball).unwrap();
        (body.density, body.velocity) = (density, Vec3::Z * -speed);
        ball
    }

    fn pieces(&mut self) -> Vec<(bool, Vec3)> {
        let mut query = self.world.query::<(&ShatterPiece, &Place), ()>().unwrap();
        let found = query.on(&mut self.world).unwrap();
        found
            .iter()
            .map(|(own, place)| (own.stands, place.position))
            .collect()
    }
}

fn wall(yard: &mut Yard, around: f32) -> Entity {
    let wall = yard.put(2, Motion::Fixed, Vec3::Y * 1.5, Vec3::new(4.0, 3.0, 0.2));
    let own = Shatters {
        pieces: 40,
        around,
        ..Shatters::default()
    };
    yard.world.insert(wall, own).unwrap();
    wall
}

#[test]
fn a_hard_blow_makes_a_hole_and_the_ball_goes_through() {
    let mut yard = Yard::new();
    let wall = wall(&mut yard, 1.2);
    yard.throw(3, 0.4, 2.0, 3.0);
    yard.run(60);
    assert!(!yard.world.get::<Shatters>(wall).unwrap().done);
    let ball = yard.throw(4, 0.5, 20.0, 15.0);
    yard.run(40);
    assert!(yard.world.get::<Shatters>(wall).unwrap().done);
    assert!(yard.world.get::<Look>(wall).unwrap().hidden);
    let through = yard.world.get::<Place>(ball).unwrap().position;
    assert!(through.z < -1.0, "{through}");
    let pieces = yard.pieces();
    let standing = pieces.iter().filter(|(stands, _)| *stands).count();
    assert!(
        standing > 10 && standing < pieces.len() - 2,
        "{standing} {}",
        pieces.len()
    );
    yard.run(180);
    let fallen = yard.pieces().into_iter().filter(|(stands, _)| !stands);
    assert!(fallen.into_iter().all(|(_, place)| place.y < 1.5));
    yard.throw(900, 0.5, 20.0, 15.0);
    yard.run(40);
    let later = yard.pieces().iter().filter(|(stands, _)| *stands).count();
    assert!(later <= standing);
}

#[test]
fn a_crate_breaks_when_it_falls_far_and_its_pieces_go_away() {
    for (height, breaks) in [(0.8, false), (8.0, true)] {
        let mut yard = Yard::new();
        let own = yard.put(2, Motion::Free, Vec3::Y * height, Vec3::ONE);
        let weak = Shatters {
            strength: 5.0,
            stays: 1.0,
            ..Shatters::default()
        };
        yard.world.insert(own, weak).unwrap();
        yard.run(100);
        assert_eq!(yard.world.get::<Shatters>(own).unwrap().done, breaks);
        assert_eq!(yard.pieces().len() > 8, breaks);
        yard.run(80);
        assert!(yard.pieces().is_empty());
    }
}

#[test]
fn a_script_breaks_a_thing_and_things_on_it_go_too() {
    let mut yard = Yard::new();
    let wall = wall(&mut yard, 1.0);
    let sign = yard.put(3, Motion::Fixed, Vec3::ZERO, Vec3::splat(0.2));
    yard.world.get_mut::<Thing>(sign).unwrap().parent = 2;
    yard.run(5);
    assert!(yard.pieces().is_empty());
    let mut own = yard.world.get_mut::<Shatters>(wall).unwrap();
    (own.broken, own.burst) = (true, 3.0);
    yard.run(2);
    let pieces = yard.pieces();
    assert!(pieces.len() > 25 && pieces.iter().all(|(stands, _)| !stands));
    assert!(yard.world.get::<Look>(sign).unwrap().hidden);
    yard.run(200);
    assert!(yard.pieces().iter().all(|(_, place)| place.y < 1.0));
    yard.physics.clear();
    yard.run(2);
    assert_eq!(yard.pieces().len(), pieces.len());
}

#[test]
fn what_hangs_in_the_air_falls_and_a_pane_is_held_by_its_frame() {
    let whole = Whole {
        shape: Shape::Box,
        model: String::new(),
        size: Vec3::new(4.0, 3.0, 0.2),
        count: 40,
        seed: 1,
    };
    let shards = whole.of_surface(None).unwrap();
    let held = |holds| {
        let pins = pinned(&shards, holds, whole.size, Quat::IDENTITY);
        let mut parts: Vec<_> = (shards.iter().zip(pins).enumerate())
            .map(|(index, (shard, pinned))| Part {
                index,
                place: shard.center,
                mass: 1.0,
                pinned,
                loose: shard.center.y.abs() < 0.6,
                speed: Vec3::ZERO,
            })
            .collect();
        drop_unheld(&mut parts, &shards);
        parts
            .iter()
            .filter(|part| !part.loose && part.place.y > 0.6)
            .count()
    };
    assert_eq!(held(ShatterHold::Bottom), 0);
    assert!(held(ShatterHold::Edges) > 5);
}

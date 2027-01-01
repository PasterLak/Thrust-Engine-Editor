use super::*;
use thrust_ecs::WorldLimits;
use thrust_play::{Gravity, Look, Place, Shape, Touches};

const DELTA: f32 = 1.0 / 60.0;

struct Trial {
    world: World,
    physics: Physics,
    own: Entity,
    touched: usize,
}

fn solid(world: &mut World, position: Vec3, scale: Vec3, tilt: f32, motion: Motion) -> Entity {
    let place = Place {
        position,
        scale,
        rotation: Vec3::X * tilt,
    };
    let body = Body {
        motion,
        ..Body::default()
    };
    let look = Look {
        shape: Shape::Box,
        ..Look::default()
    };
    world.spawn((place, body, look)).unwrap()
}

impl Trial {
    fn new(height: f32, controller: CharacterController) -> Self {
        let mut world = World::new(WorldLimits::default());
        world.insert_resource(Gravity::default());
        world.insert_resource(Touches::default());
        solid(
            &mut world,
            Vec3::NEG_Y * 0.5,
            Vec3::new(60.0, 1.0, 60.0),
            0.0,
            Motion::Fixed,
        );
        let place = Place {
            position: Vec3::Y * height,
            ..Place::default()
        };
        let own = world.spawn((place, Body::default(), controller)).unwrap();
        Self {
            world,
            physics: Physics::default(),
            own,
            touched: 0,
        }
    }

    fn wall(&mut self, position: Vec3, scale: Vec3, tilt: f32) {
        solid(&mut self.world, position, scale, tilt, Motion::Fixed);
    }

    fn go(&mut self, way: Vec3, steps: usize) {
        for _ in 0..steps {
            let mut body = self.world.get_mut::<Body>(self.own).unwrap();
            (body.velocity.x, body.velocity.z) = (way.x, way.z);
            self.step();
        }
    }

    fn step(&mut self) {
        self.physics.step(&mut self.world, DELTA).unwrap();
        self.touched += self.world.resource::<Touches>().unwrap().list.len();
    }

    fn jump(&mut self, speed: f32) {
        self.world.get_mut::<Body>(self.own).unwrap().velocity.y = speed;
    }

    fn at(&self) -> Vec3 {
        self.world.get::<Place>(self.own).unwrap().position
    }

    fn stands(&self) -> bool {
        self.world.get::<Body>(self.own).unwrap().grounded
    }

    fn state(&self) -> &CharacterController {
        self.world.get::<CharacterController>(self.own).unwrap()
    }
}

#[test]
fn it_lands_stands_still_and_walks_at_the_wanted_speed() {
    let mut trial = Trial::new(1.0, CharacterController::default());
    let mut landed: f32 = 0.0;
    for _ in 0..60 {
        trial.step();
        landed = landed.max(trial.state().landed);
    }
    assert!(trial.stands() && trial.at().length() < 0.015, "{}", trial.at());
    assert!((landed - 4.4).abs() < 0.3, "{landed}");
    trial.go(Vec3::NEG_Z * 3.0, 60);
    assert!((trial.at().z + 3.0).abs() < 0.05, "{}", trial.at());
    trial.go(Vec3::ZERO, 30);
    assert!((trial.at().z + 3.0).abs() < 0.05 && trial.stands());
}

#[test]
fn walls_stop_it_and_it_slides_along_them() {
    let mut trial = Trial::new(0.0, CharacterController::default());
    trial.wall(Vec3::new(0.0, 1.5, -2.0), Vec3::new(20.0, 3.0, 1.0), 0.0);
    trial.go(Vec3::NEG_Z * 4.0, 60);
    let at = trial.at();
    assert!((at.z + 1.2).abs() < 0.03, "{at}");
    assert!(trial.state().wall.z > 0.9, "{}", trial.state().wall);
    trial.go(Vec3::new(4.0, 0.0, -4.0), 60);
    let at = trial.at();
    assert!((at.x - 4.0).abs() < 0.2 && (at.z + 1.2).abs() < 0.03, "{at}");
}

#[test]
fn a_corner_holds_it_without_shaking() {
    let mut trial = Trial::new(0.0, CharacterController::default());
    trial.wall(Vec3::new(0.0, 1.5, -2.0), Vec3::new(20.0, 3.0, 1.0), 0.0);
    trial.wall(Vec3::new(2.0, 1.5, 0.0), Vec3::new(1.0, 3.0, 20.0), 0.0);
    trial.go(Vec3::new(4.0, 0.0, -4.0), 90);
    let before = trial.at();
    trial.go(Vec3::new(4.0, 0.0, -4.0), 30);
    assert!(before.distance(trial.at()) < 0.005 && trial.stands());
}

#[test]
fn it_climbs_stairs_but_not_a_tall_ledge() {
    let mut trial = Trial::new(0.0, CharacterController::default());
    for step in 0..6 {
        let height = 0.2 * (step + 1) as f32;
        let place = Vec3::new(0.0, height * 0.5, -1.2 - 0.35 * step as f32);
        trial.wall(place, Vec3::new(4.0, height, 0.35), 0.0);
    }
    trial.wall(Vec3::new(0.0, 0.6, -5.0), Vec3::new(4.0, 1.2, 4.2), 0.0);
    trial.wall(Vec3::new(0.0, 1.0, -6.0), Vec3::new(4.0, 2.0, 1.0), 0.0);
    trial.go(Vec3::NEG_Z * 3.0, 150);
    let at = trial.at();
    assert!((at.y - 1.2).abs() < 0.03 && (at.z + 5.2).abs() < 0.05, "{at}");
    let mut loose = 0;
    for _ in 0..100 {
        trial.go(Vec3::Z * 3.0, 1);
        loose += usize::from(!trial.stands());
    }
    assert!(loose < 3 && trial.at().y < 0.03, "{loose} {}", trial.at());
}

#[test]
fn a_round_body_does_not_roll_onto_what_is_taller_than_its_step() {
    for (tall, climbs) in [(0.25, true), (0.35, false), (0.45, false), (0.8, false)] {
        let controller = CharacterController {
            radius: 0.2,
            step_up: 0.3,
            slope: 55.0,
            ..CharacterController::default()
        };
        let mut trial = Trial::new(0.0, controller);
        trial.wall(Vec3::new(0.0, tall * 0.5, -2.0), Vec3::new(4.0, tall, 2.0), 0.0);
        trial.go(Vec3::NEG_Z * 1.8, 70);
        let at = trial.at();
        assert_eq!(at.y > tall - 0.02, climbs, "{tall}: {at}");
        assert!(climbs || at.y < 0.02, "{tall}: {at}");
    }
}

#[test]
fn it_walks_up_a_gentle_slope_and_slips_off_a_steep_one() {
    for (tilt, climbs) in [(30.0_f32, true), (60.0, false)] {
        let mut trial = Trial::new(0.0, CharacterController::default());
        let (sin, cos) = tilt.to_radians().sin_cos();
        let long = 10.0;
        let place = Vec3::new(
            0.0,
            sin * long * 0.5 - cos * 0.5,
            -1.5 - cos * long * 0.5 - sin * 0.5,
        );
        trial.wall(place, Vec3::new(6.0, 1.0, long), tilt);
        trial.go(Vec3::NEG_Z * 3.0, 120);
        let at = trial.at();
        assert_eq!(at.y > 1.0, climbs, "{tilt} {at}");
        assert!(trial.stands(), "{tilt}");
        if climbs {
            assert!(trial.state().floor.z > 0.4, "{}", trial.state().floor);
            trial.go(Vec3::ZERO, 60);
            assert!(trial.at().distance(at) < 0.06, "{} {at}", trial.at());
        }
    }
}

#[test]
fn a_jump_reaches_its_height_and_a_ceiling_ends_it() {
    let mut trial = Trial::new(0.0, CharacterController::default());
    trial.go(Vec3::ZERO, 5);
    trial.jump(5.0);
    let mut top: f32 = 0.0;
    for _ in 0..90 {
        trial.step();
        top = top.max(trial.at().y);
    }
    assert!((top - 1.27).abs() < 0.1 && trial.stands(), "{top}");
    trial.wall(Vec3::new(0.0, 2.5, 0.0), Vec3::new(4.0, 1.0, 4.0), 0.0);
    trial.jump(5.0);
    let (mut high, mut roof) = (0.0_f32, false);
    for _ in 0..40 {
        trial.step();
        high = high.max(trial.at().y);
        roof |= trial.state().roof;
    }
    assert!(high < 0.22 && roof && trial.stands(), "{high}");
}

#[test]
fn moving_floors_carry_it() {
    let mut trial = Trial::new(0.3, CharacterController::default());
    let lift = solid(
        &mut trial.world,
        Vec3::Y * 0.2,
        Vec3::new(3.0, 0.2, 3.0),
        0.0,
        Motion::Carried,
    );
    trial.go(Vec3::ZERO, 20);
    for way in [
        Vec3::new(0.02, 0.03, 0.0),
        Vec3::new(0.0, -0.02, 0.02),
        Vec3::X * -0.03,
    ] {
        for _ in 0..60 {
            trial.world.get_mut::<Place>(lift).unwrap().position += way;
            trial.step();
            assert!(trial.stands());
        }
    }
    let gap = trial.at() - trial.world.get::<Place>(lift).unwrap().position;
    assert!(
        (gap.y - 0.1).abs() < 0.05 && gap.x.abs() < 0.1 && gap.z.abs() < 0.1,
        "{gap}"
    );
}

#[test]
fn it_pushes_loose_things_and_moving_walls_push_it() {
    let mut trial = Trial::new(0.0, CharacterController::default());
    let crate_ = solid(
        &mut trial.world,
        Vec3::new(0.0, 0.4, -2.0),
        Vec3::splat(0.8),
        0.0,
        Motion::Free,
    );
    trial.go(Vec3::NEG_Z * 3.0, 120);
    let pushed = trial.world.get::<Place>(crate_).unwrap().position;
    assert!(
        pushed.z < -4.0 && trial.at().z > pushed.z,
        "{pushed} {}",
        trial.at()
    );
    let at = trial.at();
    let wall = solid(
        &mut trial.world,
        at + Vec3::new(-2.0, 1.0, 0.0),
        Vec3::new(1.0, 2.0, 6.0),
        0.0,
        Motion::Carried,
    );
    for _ in 0..100 {
        trial.world.get_mut::<Place>(wall).unwrap().position.x += 0.03;
        trial.go(Vec3::ZERO, 1);
    }
    let gap = trial.at().x - trial.world.get::<Place>(wall).unwrap().position.x;
    assert!((gap - 0.8).abs() < 0.08, "{gap}");
}

#[test]
fn size_follows_the_scale_and_touches_come_once() {
    let mut trial = Trial::new(0.0, CharacterController::default());
    trial.world.get_mut::<Place>(trial.own).unwrap().scale = Vec3::splat(2.0);
    trial.wall(Vec3::new(0.0, 1.5, -2.0), Vec3::new(20.0, 3.0, 1.0), 0.0);
    trial.go(Vec3::NEG_Z * 4.0, 90);
    assert!((trial.at().z + 0.9).abs() < 0.03, "{}", trial.at());
    assert_eq!(trial.touched, 2);
}

#[test]
fn a_flat_scene_works_with_floors_open_from_below() {
    let mut trial = Trial::new(0.0, CharacterController::default());
    trial.world.insert_resource(Space {
        flat: true,
        ..Space::default()
    });
    let shelf = solid(
        &mut trial.world,
        Vec3::Y * 1.0,
        Vec3::new(3.0, 0.2, 1.0),
        0.0,
        Motion::Fixed,
    );
    trial.world.get_mut::<Body>(shelf).unwrap().one_way = true;
    trial.go(Vec3::ZERO, 5);
    trial.jump(6.5);
    trial.go(Vec3::ZERO, 120);
    let at = trial.at();
    assert!((at.y - 1.1).abs() < 0.03 && trial.stands(), "{at}");
    trial.go(Vec3::new(3.0, 0.0, 2.0), 90);
    let at = trial.at();
    assert!(at.y < 0.03 && at.x > 3.5 && at.z == 0.0, "{at}");
    trial.world.get_mut::<Body>(trial.own).unwrap().through = true;
}

#[test]
fn nothing_but_its_parts_is_needed_to_go_on() {
    let mut trial = Trial::new(0.0, CharacterController::default());
    trial.wall(Vec3::new(1.0, 0.1, -2.0), Vec3::new(3.0, 0.2, 1.0), 0.0);
    trial.go(Vec3::new(0.5, 0.0, -2.0), 40);
    let copy = |trial: &Trial| {
        let place = trial.world.get::<Place>(trial.own).unwrap();
        (place.position, trial.stands())
    };
    let velocity = trial.world.get::<Body>(trial.own).unwrap().velocity;
    let (kept, floor) = (copy(&trial), trial.state().floor);
    trial.go(Vec3::new(0.5, 0.0, -2.0), 40);
    let wanted = copy(&trial);
    trial.world.get_mut::<Place>(trial.own).unwrap().position = kept.0;
    let mut body = trial.world.get_mut::<Body>(trial.own).unwrap();
    (body.velocity, body.grounded) = (velocity, kept.1);
    trial
        .world
        .get_mut::<CharacterController>(trial.own)
        .unwrap()
        .floor = floor;
    trial.physics.clear();
    trial.go(Vec3::new(0.5, 0.0, -2.0), 40);
    assert!(
        copy(&trial).0.distance(wanted.0) < 1e-3,
        "{wanted:?} {:?}",
        copy(&trial)
    );
}

#[test]
fn a_kicking_character_is_not_stopped_and_sends_things_flying() {
    let kicks = CharacterController {
        kicks: true,
        ..CharacterController::default()
    };
    let mut trial = Trial::new(0.0, kicks);
    let ball = solid(
        &mut trial.world,
        Vec3::new(0.0, 0.12, -2.0),
        Vec3::splat(0.24),
        0.0,
        Motion::Free,
    );
    trial.wall(Vec3::new(0.0, 1.0, -9.0), Vec3::new(6.0, 2.0, 1.0), 0.0);
    trial.go(Vec3::NEG_Z * 4.0, 45);
    let kicked = trial.world.get::<Place>(ball).unwrap().position;
    assert!(
        kicked.z < trial.at().z && trial.at().z < -2.7,
        "{kicked} {}",
        trial.at()
    );
    assert!(trial.at().y < 0.05, "it does not climb the thing");
}

#[test]
fn a_character_that_pushes_against_a_wall_stays_on_the_floor() {
    for way in [Vec3::NEG_Z, Vec3::new(1.0, 0.0, -1.0), Vec3::new(1.0, 0.0, -0.2)] {
        let mut trial = Trial::new(0.0, CharacterController::default());
        trial.wall(Vec3::new(0.0, 1.0, -1.5), Vec3::new(20.0, 4.0, 1.0), 0.0);
        trial.wall(Vec3::new(3.0, 1.0, 0.0), Vec3::new(1.0, 4.0, 20.0), 0.0);
        trial.go(way * 3.0, 30);
        for step in 0..120 {
            trial.go(way * 3.0, 1);
            let body = trial.world.get::<Body>(trial.own).unwrap();
            assert!(body.grounded, "{way} step {step}");
        }
    }
}

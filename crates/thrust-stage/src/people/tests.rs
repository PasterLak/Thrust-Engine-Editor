use super::*;
use thrust_play::{Look, Motion, Shape};

struct Trial {
    world: World,
    people: People,
    physics: Physics,
    own: Entity,
}

fn solid(world: &mut World, position: Vec3, scale: Vec3) {
    let place = Place {
        position,
        scale,
        ..Place::default()
    };
    let look = Look {
        shape: Shape::Box,
        ..Look::default()
    };
    let body = Body {
        motion: Motion::Fixed,
        ..Body::default()
    };
    world.spawn((place, look, body)).unwrap();
}

impl Trial {
    fn new(height: f32) -> Self {
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        solid(&mut world, Vec3::NEG_Y * 0.5, vec3(40.0, 1.0, 40.0));
        world.insert_resource(Controls::default());
        world.insert_resource(thrust_play::Gravity::default());
        let place = Place {
            position: Vec3::Y * height,
            ..Place::default()
        };
        let own = world.spawn((place, Body::default(), Person::default())).unwrap();
        Self {
            world,
            people: People::default(),
            physics: Physics::default(),
            own,
        }
    }

    fn run(&mut self, steps: usize) {
        for _ in 0..steps {
            self.people.step(&mut self.world, &mut self.physics).unwrap();
            self.physics.step(&mut self.world, STEP).unwrap();
            self.people.after(&mut self.world, &self.physics);
        }
    }

    fn feet(&self) -> Vec3 {
        self.world.get::<Place>(self.own).unwrap().position
    }

    fn is_down(&self) -> bool {
        self.world.get::<Person>(self.own).unwrap().fallen
    }

    fn hold(&mut self, buttons: &[Button]) {
        let mut controls = self.world.resource_mut::<Controls>().unwrap();
        *controls = Controls::default();
        let held = buttons.iter().fold(0, |held, button| held | 1 << *button as u32);
        controls.feed(held, Vec2::ZERO);
    }
}

#[test]
fn a_person_stands_still_and_walks_ahead() {
    let mut trial = Trial::new(0.0);
    trial.run(120);
    assert!(trial.feet().length() < 0.02, "{}", trial.feet());
    trial.hold(&[Button::Forward]);
    trial.run(120);
    let feet = trial.feet();
    assert!(
        feet.z < -2.0 && feet.x.abs() < 0.1 && feet.y.abs() < 0.03,
        "{feet}"
    );
}

#[test]
fn a_script_moves_and_turns_a_person_without_keys() {
    let mut trial = Trial::new(0.0);
    let own = trial.own;
    trial.world.get_mut::<Person>(own).unwrap().keys = false;
    trial.hold(&[Button::Forward]);
    trial.run(60);
    assert!(trial.feet().length() < 0.02, "{}", trial.feet());
    let mut far = Vec::new();
    for hurry in [false, true] {
        let from = trial.feet();
        for _ in 0..120 {
            let mut person = trial.world.get_mut::<Person>(own).unwrap();
            (person.way, person.hurry) = (Vec3::NEG_Z, hurry);
            trial.run(1);
        }
        far.push(from.z - trial.feet().z);
    }
    assert!(far[0] > 2.0 && far[1] > far[0] * 1.5, "{far:?}");
    trial.run(120);
    trial.world.get_mut::<Person>(own).unwrap().leap = true;
    trial.run(12);
    assert!(trial.feet().y > 0.2, "{}", trial.feet());
}

#[test]
fn a_person_climbs_steps_and_stops_at_walls() {
    let mut trial = Trial::new(0.0);
    for step in 0..5 {
        let height = 0.2 * (step + 1) as f32;
        let place = vec3(0.0, height * 0.5, -1.0 - 0.4 * step as f32);
        solid(&mut trial.world, place, vec3(4.0, height, 0.4));
    }
    solid(&mut trial.world, vec3(0.0, 1.5, -5.0), vec3(4.0, 3.0, 1.0));
    solid(&mut trial.world, vec3(0.0, 0.5, -3.8), vec3(4.0, 1.0, 2.0));
    trial.hold(&[Button::Forward]);
    trial.run(400);
    let feet = trial.feet();
    assert!(
        (feet.y - 1.0).abs() < 0.05 && feet.z > -4.4 && feet.z < -4.0,
        "{feet}"
    );
}

#[test]
fn a_person_falls_over_and_stands_up() {
    let mut trial = Trial::new(0.0);
    trial.run(10);
    let own = trial.own;
    trial
        .world
        .get_mut::<Person>(own)
        .unwrap()
        .fall(vec3(3.0, 1.0, 0.0));
    trial.run(30);
    assert!(trial.is_down());
    trial.run(600);
    assert!(!trial.is_down());
    assert!(trial.feet().y.abs() < 0.05, "{}", trial.feet());
}

#[test]
fn a_hard_landing_knocks_a_person_down() {
    let mut soft = Trial::new(2.0);
    soft.run(70);
    assert!(!soft.is_down() && soft.feet().y.abs() < 0.05);
    let mut hard = Trial::new(7.0);
    hard.run(80);
    assert!(hard.is_down());
}

#[test]
fn a_kept_person_goes_on_as_it_was() {
    let mut trial = Trial::new(0.0);
    trial.hold(&[Button::Forward, Button::Run]);
    trial.run(50);
    let kept = trial.world.get::<Person>(trial.own).unwrap().memory.clone();
    trial.people.clear();
    trial.people.settle(&mut trial.world, &mut trial.physics).unwrap();
    let one = &trial.people.crowd[&trial.own];
    let mut again = Vec::new();
    one.character.memory.encode(&mut again);
    assert_eq!(kept, again);
}

#[test]
fn a_fall_goes_on_after_going_back() {
    let mut trial = Trial::new(0.0);
    trial.run(10);
    let own = trial.own;
    trial
        .world
        .get_mut::<Person>(own)
        .unwrap()
        .fall(vec3(3.0, 1.0, 0.0));
    trial.run(40);
    let (kept, feet) = (
        trial.world.get::<Person>(own).unwrap().memory.clone(),
        trial.feet(),
    );
    trial.run(60);
    let later = trial.feet();
    trial.run(400);
    assert!(!trial.is_down());
    for clean in [false, true] {
        if clean {
            trial.people.clear();
            trial.physics.clear();
        }
        trial
            .world
            .get_mut::<Person>(own)
            .unwrap()
            .memory
            .clone_from(&kept);
        trial.world.get_mut::<Place>(own).unwrap().position = feet;
        trial.people.settle(&mut trial.world, &mut trial.physics).unwrap();
        let hips = trial.people.crowd[&own].joints[HIPS].1;
        assert!(hips.distance(feet) < 1.2, "{hips} {feet}");
        trial.run(60);
        assert!(trial.is_down());
        assert!(trial.feet().distance(later) < 0.1, "{} {later}", trial.feet());
    }
}

#[test]
fn going_back_before_a_fall_puts_the_ragdoll_away() {
    let mut trial = Trial::new(0.0);
    trial.run(10);
    let own = trial.own;
    let kept = trial.world.get::<Person>(own).unwrap().memory.clone();
    trial
        .world
        .get_mut::<Person>(own)
        .unwrap()
        .fall(vec3(3.0, 1.0, 0.0));
    trial.run(30);
    trial.world.get_mut::<Person>(own).unwrap().memory = kept;
    trial.run(5);
    assert!(!trial.is_down());
    assert!(!trial.people.crowd[&own].doll.as_ref().unwrap().is_awake());
}

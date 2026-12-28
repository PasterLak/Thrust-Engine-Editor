use super::{Physics, vector};
use rapier3d::prelude::RigidBodyHandle;
use thrust_core::math::Vec3;
use thrust_ecs::World;
use thrust_play::{Gravity, Motion};

const WATER_DRAG: f32 = 2.2;
const SMALLEST: f32 = 0.01;

impl Physics {
    pub(super) fn reach(&self, handle: RigidBodyHandle) -> f32 {
        let body = self.world.bodies.get(handle);
        let colliders = body.into_iter().flat_map(|body| body.colliders());
        let reach = colliders
            .filter_map(|collider| self.world.colliders.get(*collider))
            .map(|collider| collider.shape().compute_local_bounding_sphere().radius);
        reach.fold(SMALLEST, f32::max)
    }

    pub(super) fn hush(&mut self) {
        for handle in std::mem::take(&mut self.dozing) {
            if let Some(body) = self.world.bodies.get_mut(handle) {
                body.set_linvel(vector(Vec3::ZERO), false);
                body.set_angvel(vector(Vec3::ZERO), false);
                body.sleep();
            }
        }
    }

    pub(super) fn float(&mut self, world: &World, pull: Vec3, delta: f32) {
        let water = world.resource::<Gravity>().map_or(0.0, |own| own.water_level);
        let swims = |kept: &&super::Kept| kept.buoyancy > 0.0 && kept.key.motion == Motion::Free;
        for kept in self.kept.values().filter(swims) {
            let Some(body) = self.world.bodies.get_mut(kept.handle) else {
                continue;
            };
            if body.is_sleeping() {
                continue;
            }
            let middle = body.center_of_mass().y;
            let deep = ((kept.reach + water - middle) / (2.0 * kept.reach)).clamp(0.0, 1.0);
            if deep > 0.0 {
                let slow = 1.0 - (WATER_DRAG * deep * delta).min(1.0);
                body.apply_impulse(
                    vector(pull * -(body.mass() * kept.buoyancy * deep * delta)),
                    false,
                );
                body.set_linvel(body.linvel() * slow, false);
                body.set_angvel(body.angvel() * slow, false);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use thrust_ecs::{Entity, WorldLimits};
    use thrust_play::{Body, Look, Place, Shape};

    fn drop(world: &mut World, x: f32, buoyancy: f32, asleep: bool) -> Entity {
        let body = Body {
            mass: 0.43,
            buoyancy,
            asleep,
            ..Body::default()
        };
        let look = Look {
            shape: Shape::Ball,
            ..Look::default()
        };
        world
            .spawn((Place::at(Vec3::new(x, 1.0, 0.0)), body, look))
            .unwrap()
    }

    #[test]
    fn a_crooked_sleeper_on_the_ground_waits_until_something_hits_it() {
        let mut world = World::new(WorldLimits::default());
        world.insert_resource(Gravity::default());
        let ground = Body {
            motion: Motion::Fixed,
            ..Body::default()
        };
        let wide = Place {
            position: Vec3::NEG_Y * 0.5,
            scale: Vec3::new(20.0, 1.0, 20.0),
            ..Place::default()
        };
        world.spawn((wide, ground, Look::default())).unwrap();
        let crooked = Place {
            position: Vec3::Y * 0.5,
            rotation: Vec3::Z * 20.0,
            ..Place::default()
        };
        let body = Body {
            asleep: true,
            ..Body::default()
        };
        let own = world.spawn((crooked, body, Look::default())).unwrap();
        let mut physics = Physics::default();
        for _ in 0..60 {
            physics.step(&mut world, 1.0 / 60.0).unwrap();
        }
        let place = world.get::<Place>(own).unwrap();
        assert_eq!((place.position, place.rotation), (Vec3::Y * 0.5, Vec3::Z * 20.0));
        let falling = Place::at(Vec3::new(0.2, 3.0, 0.0));
        world.spawn((falling, Body::default(), Look::default())).unwrap();
        for _ in 0..90 {
            physics.step(&mut world, 1.0 / 60.0).unwrap();
        }
        assert_ne!(world.get::<Place>(own).unwrap().rotation, Vec3::Z * 20.0);
    }

    #[test]
    fn light_things_swim_heavy_ones_sink_and_sleepers_wait() {
        let mut world = World::new(WorldLimits::default());
        world.insert_resource(Gravity::default());
        let things = [(0.0, 2.0, false), (5.0, 0.5, false), (10.0, 2.0, true)];
        let things = things.map(|(x, buoyancy, asleep)| drop(&mut world, x, buoyancy, asleep));
        let mut physics = Physics::default();
        for _ in 0..900 {
            physics.step(&mut world, 1.0 / 60.0).unwrap();
        }
        let [swims, sinks, sleeps] = things.map(|thing| world.get::<Place>(thing).unwrap().position.y);
        assert!(swims.abs() < 0.05, "{swims}");
        assert!(sinks < -5.0, "{sinks}");
        assert_eq!(sleeps, 1.0);
        let kept = physics.kept.get(&things[0]).unwrap();
        assert!((physics.world.bodies.get(kept.handle).unwrap().mass() - 0.43).abs() < 1e-4);
        world.get_mut::<Body>(things[2]).unwrap().velocity = Vec3::X;
        physics.step(&mut world, 1.0 / 60.0).unwrap();
        assert!(world.get::<Place>(things[2]).unwrap().position.x > 10.0);
    }
}

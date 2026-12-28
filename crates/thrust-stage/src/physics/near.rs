use super::{Physics, pose, vector};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::{Ball, Collider, ColliderHandle, QueryFilter, Ray};
use thrust_core::math::{Quat, Vec3};
use thrust_ecs::Entity;

const FAR: f32 = 1000.0;
const AROUND_EYE: usize = 4;

impl Physics {
    pub fn free_way(&self, own: Entity, radius: f32, [from, to]: [Vec3; 2]) -> f32 {
        let own = self.kept.get(&own).map(|kept| kept.handle);
        let others = |_: ColliderHandle, collider: &Collider| {
            let handle = collider.parent();
            let body = handle.and_then(|handle| self.world.bodies.get(handle));
            handle.is_none() || handle != own && body.is_none_or(|body| !body.is_dynamic())
        };
        let filter = QueryFilter::default().exclude_sensors().predicate(&others);
        let options = ShapeCastOptions {
            max_time_of_impact: 1.0,
            ..ShapeCastOptions::default()
        };
        let place = pose((from, Quat::IDENTITY));
        let ball = Ball::new(radius);
        let hit = self
            .world
            .cast_shape(&place, vector(to - from), &ball, options, filter);
        hit.map_or(1.0, |(_, hit)| hit.time_of_impact.clamp(0.0, 1.0))
    }

    pub fn aimed(&self, from: Vec3, way: Vec3) -> Option<Entity> {
        let ray = Ray::new(vector(from), vector(way.normalize_or_zero()));
        let around: std::cell::RefCell<Vec<ColliderHandle>> = Vec::new().into();
        for _ in 0..AROUND_EYE {
            let others = |handle: ColliderHandle, _: &Collider| !around.borrow().contains(&handle);
            let filter = QueryFilter::default().exclude_sensors().predicate(&others);
            let (collider, hit) = self.world.cast_ray_and_get_normal(&ray, FAR, true, filter)?;
            if hit.time_of_impact > 0.0 {
                return self.owners.get(&collider).copied();
            }
            around.borrow_mut().push(collider);
        }
        None
    }
}

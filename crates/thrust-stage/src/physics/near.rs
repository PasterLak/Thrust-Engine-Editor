use super::{Physics, pose, vector};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::{Ball, Collider, ColliderHandle, QueryFilter, Ray};
use std::sync::Arc;
use thrust_core::math::{Quat, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::blocks::{Eyes, Sight};
use thrust_play::{CharacterController, Mind, Thing, Walker};

const FAR: f32 = 1000.0;
const KIN: u32 = 16;
const AROUND_EYE: usize = 4;
const SKIN: f32 = 0.03;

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

    pub fn hides(&self, from: Vec3, way: Vec3, away: f32) -> bool {
        let ray = Ray::new(vector(from), vector(way.normalize_or_zero()));
        let filter = QueryFilter::only_fixed().exclude_sensors();
        let hit = self
            .world
            .cast_ray_and_get_normal(&ray, away - SKIN, true, filter);
        hit.is_some_and(|(_, hit)| hit.time_of_impact > 0.0)
    }

    pub fn echo(&self, from: Vec3, way: Vec3, limit: f32) -> Option<f32> {
        let ray = Ray::new(vector(from), vector(way));
        let others = |handle: ColliderHandle, _: &Collider| {
            let owner = self.owners.get(&handle).and_then(|owner| self.kept.get(owner));
            owner.is_none_or(|kept| !kept.key.upright)
        };
        let filter = QueryFilter::exclude_dynamic()
            .exclude_sensors()
            .predicate(&others);
        let (_, hit) = self.world.cast_ray_and_get_normal(&ray, limit, true, filter)?;
        Some(hit.time_of_impact)
    }

    pub fn loose_near(&self, spot: Vec3, reach: f32) -> Option<Entity> {
        let point = vector(spot);
        let away = |handle: &ColliderHandle| {
            let collider = self.world.colliders.get(*handle)?;
            let shape = collider.shape();
            Some(shape.distance_to_point(collider.position(), point, true))
        };
        let free = self.kept.iter().filter_map(|(entity, kept)| {
            let body = self.world.bodies.get(kept.handle)?;
            if !body.is_dynamic() || kept.key.trigger || kept.key.upright {
                return None;
            }
            let near = body.colliders().iter().filter_map(away).min_by(f32::total_cmp)?;
            (near <= reach).then_some((*entity, near))
        });
        free.min_by(|one, two| one.1.total_cmp(&two.1))
            .map(|(entity, _)| entity)
    }

    pub fn loose_ahead(&self, from: Vec3, way: Vec3, reach: f32) -> Option<Entity> {
        let ray = Ray::new(vector(from), vector(way.normalize_or_zero()));
        let others = |handle: ColliderHandle, _: &Collider| {
            let owner = self.owners.get(&handle).and_then(|owner| self.kept.get(owner));
            owner.is_none_or(|kept| !kept.key.upright)
        };
        let filter = QueryFilter::default().exclude_sensors().predicate(&others);
        let (collider, _) = self.world.cast_ray_and_get_normal(&ray, reach, true, filter)?;
        self.owners.get(&collider).copied()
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

impl Physics {
    pub fn lend(&mut self, world: &mut World) -> Arc<Self> {
        let lent = Arc::new(std::mem::take(self));
        world.insert_resource(Sight(Arc::<Self>::clone(&lent)));
        lent
    }

    pub fn take_back(&mut self, world: &mut World, lent: Arc<Self>) {
        world.insert_resource(Sight::default());
        *self = Arc::into_inner(lent).unwrap_or_default();
    }

    fn middle(&self, entity: Entity, spot: Vec3) -> Vec3 {
        let body = self.kept.get(&entity);
        let body = body.and_then(|kept| self.world.bodies.get(kept.handle));
        let first = body.and_then(|body| body.colliders().first());
        let found = first.and_then(|handle| self.world.colliders.get(*handle));
        found.map_or(spot, |found| super::plain(found.compute_aabb().center()))
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Kin {
    family: (u32, u32),
    walks: bool,
}

impl Kin {
    pub fn of(world: &World, entity: Entity) -> Self {
        let thing = world.get::<Thing>(entity);
        Self {
            family: thing.map_or((0, 0), |thing| (thing.id, thing.parent)),
            walks: world.get::<Walker>(entity).is_some()
                || world.get::<Mind>(entity).is_some()
                || world.get::<CharacterController>(entity).is_some(),
        }
    }
}

impl Physics {
    pub(super) fn know_kin(&mut self, world: &World) {
        self.flat = world
            .resource::<thrust_play::Space>()
            .is_some_and(|space| space.flat);
        for (place, (entity, kept)) in self.kept.iter_mut().enumerate() {
            if !kept.known || (place as u32).wrapping_add(self.round).is_multiple_of(KIN) {
                (kept.kin, kept.known) = (Kin::of(world, *entity), true);
            }
        }
    }
}

impl Eyes for Physics {
    fn meets(&self, world: &World, from: (Entity, Vec3), way: Vec3) -> Option<(Entity, f32)> {
        let far = way.length();
        if self.round == 0 || far <= 0.0 {
            return None;
        }
        let (id, above) = Kin::of(world, from.0).family;
        let others = |handle: ColliderHandle, _: &Collider| {
            let owner = self.owners.get(&handle).copied();
            owner.is_some_and(|owner| {
                let (own, parent) = Kin::of(world, owner).family;
                owner != from.0 && (id == 0 || parent != id) && (above == 0 || own != above)
            })
        };
        let begin = self.middle(from.0, from.1);
        let begin = if self.flat { begin.with_z(0.0) } else { begin };
        let ray = Ray::new(vector(begin), vector(way / far));
        let filter = QueryFilter::default().exclude_sensors().predicate(&others);
        let (collider, hit) = self.world.cast_ray_and_get_normal(&ray, far, true, filter)?;
        let owner = self.owners.get(&collider).copied()?;
        Some((owner, hit.time_of_impact))
    }

    fn is_free(&self, world: Option<&World>, from: (Entity, Vec3), to: (Entity, Vec3)) -> bool {
        if self.round == 0 {
            return false;
        }
        let kin = |entity: Entity| match world {
            Some(world) => Kin::of(world, entity),
            None => self.kept.get(&entity).map_or(Kin::default(), |kept| kept.kin),
        };
        let family = |entity: Entity| kin(entity).family;
        let ends = [from.0, to.0].map(|end| (end, family(end)));
        let stops = |handle: ColliderHandle, _: &Collider| {
            let Some(owner) = self.owners.get(&handle).copied() else {
                return true;
            };
            let own = kin(owner);
            let (id, above) = own.family;
            let belongs = |(end, (own, parent)): &(Entity, (u32, u32))| {
                *end == owner || *own != 0 && *own == above || *parent != 0 && *parent == id
            };
            !own.walks && !ends.iter().any(belongs)
        };
        let ends = [from, to].map(|(entity, spot)| {
            let spot = self.middle(entity, spot);
            if self.flat { spot.with_z(0.0) } else { spot }
        });
        let ray = Ray::new(vector(ends[0]), vector(ends[1] - ends[0]));
        let filter = QueryFilter::default().exclude_sensors().predicate(&stops);
        self.world
            .cast_ray_and_get_normal(&ray, 1.0, true, filter)
            .is_none()
    }
}

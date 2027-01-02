use super::{Form, Physics, oneway, plain, pose, vector};
use rapier3d::parry::query::{self, ShapeCastOptions};
use rapier3d::prelude::{
    Capsule, Collider, ColliderHandle, QueryPipeline, Ray, RigidBody, RigidBodyHandle, Shape,
};
use thrust_core::Result;
use thrust_core::math::{Quat, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::{Body, CharacterController, Elsewhere, Motion, Space};

pub(super) const SKIN: f32 = 0.01;
const NUDGE: f32 = 1e-4;
const TINY: f32 = 1e-5;
const ROUNDS: usize = 6;
const ESCAPES: usize = 4;
const UNDER: f32 = 0.05;
const INWARD: f32 = 0.02;
const RISING: f32 = 0.01;
const ROOF: f32 = -0.3;

pub(super) struct Met {
    pub pair: (Entity, Entity),
    pub speed: f32,
}

#[derive(Clone, Copy)]
struct Hit {
    collider: ColliderHandle,
    far: f32,
    normal: Vec3,
    point: Vec3,
}

struct Mover<'a> {
    queries: QueryPipeline<'a>,
    shape: &'a dyn Shape,
    turn: Quat,
    level: f32,
    flat: bool,
}

struct Moved {
    at: Vec3,
    velocity: Vec3,
    controller: CharacterController,
    grounded: bool,
    hits: Vec<Hit>,
}

fn sideways(value: Vec3) -> Vec3 {
    value.with_y(0.0)
}

fn against(value: Vec3, normal: Vec3) -> Vec3 {
    value - normal * value.dot(normal).min(0.0)
}

fn carried(body: &RigidBody, at: Vec3) -> Vec3 {
    if !body.is_kinematic() {
        return Vec3::ZERO;
    }
    let point = body.position().inverse_transform_point(vector(at));
    plain(body.next_position().transform_point(point)) - at
}

impl Mover<'_> {
    fn cast(&self, from: Vec3, way: Vec3) -> Option<Hit> {
        let far = way.length();
        if far < TINY {
            return None;
        }
        let options = ShapeCastOptions {
            max_time_of_impact: far,
            target_distance: SKIN,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: true,
        };
        let place = pose((from, self.turn));
        let (collider, hit) = self
            .queries
            .cast_shape(&place, vector(way / far), self.shape, options)?;
        let mut normal = plain(hit.normal1);
        if self.flat {
            normal.z = 0.0;
        }
        Some(Hit {
            collider,
            far: hit.time_of_impact,
            normal: normal.normalize_or_zero(),
            point: plain(hit.witness1),
        })
    }

    fn slide(&self, from: Vec3, way: Vec3, stands: bool, hits: &mut Vec<Hit>) -> Vec3 {
        let (mut at, mut rest) = (from, way);
        let mut planes: Vec<Vec3> = Vec::new();
        for _ in 0..ROUNDS {
            let Some(hit) = self.cast(at, rest) else {
                return at + rest;
            };
            let gone = rest.normalize_or_zero() * hit.far;
            at += gone;
            rest -= gone;
            hits.push(hit);
            let steep = stands && hit.normal.y < self.level;
            let normal = if steep {
                sideways(hit.normal).normalize_or(hit.normal)
            } else {
                hit.normal
            };
            rest = against(rest, normal);
            for plane in &planes {
                if rest.dot(*plane) < -TINY {
                    let edge = plane.cross(normal).normalize_or_zero();
                    rest = edge * rest.dot(edge);
                }
            }
            planes.push(normal);
            let stuck = planes.iter().any(|plane| rest.dot(*plane) < -TINY);
            if stuck || rest.dot(way) <= 0.0 {
                return at;
            }
            rest += normal * NUDGE;
        }
        at
    }

    fn holds(&self, hit: &Hit) -> bool {
        if hit.normal.y >= self.level {
            return true;
        }
        let from = hit.point - sideways(hit.normal).normalize_or_zero() * INWARD + Vec3::Y * UNDER;
        let ray = Ray::new(vector(from), vector(Vec3::NEG_Y));
        let below = self.queries.cast_ray_and_get_normal(&ray, UNDER * 2.0, true);
        below.is_some_and(|(_, below)| below.time_of_impact > 0.0 && below.normal.y >= self.level)
    }

    fn below(&self, at: Vec3, reach: f32) -> Option<Hit> {
        let mut from = at;
        for _ in 0..ESCAPES {
            let hit = self.cast(from, Vec3::NEG_Y * reach)?;
            if self.holds(&hit) {
                return Some(hit);
            }
            let aside = sideways(hit.normal);
            if hit.far > SKIN || aside.length() < self.level {
                return None;
            }
            from += aside.normalize() * SKIN;
        }
        None
    }

    fn walk(&self, from: Vec3, way: Vec3, [floor, high]: [Vec3; 2], hits: &mut Vec<Hit>) -> (Vec3, bool) {
        let ahead = way.normalize_or_zero();
        let along = if floor.y >= self.level {
            way.with_y(-way.dot(sideways(floor)) / floor.y)
        } else {
            way
        };
        let known = hits.len();
        let plain = self.slide(from, along, true, hits);
        let gone = (plain - from).dot(ahead);
        let blocked = hits[known..].iter().any(|hit| hit.normal.y < self.level);
        if !blocked || high.y < SKIN || gone > way.length() - NUDGE {
            return (plain, false);
        }
        let up = self.cast(from, high).map_or(high.y, |hit| hit.far);
        let over = self.slide(from + Vec3::Y * up, way, true, &mut Vec::new());
        let Some(landing) = self.below(over, up + SKIN) else {
            return (plain, false);
        };
        let feet = self.shape.compute_aabb(&pose((from, self.turn))).mins.y;
        if landing.point.y - feet > high.y + SKIN {
            return (plain, false);
        }
        let stepped = over - Vec3::Y * landing.far;
        if (stepped - from).dot(ahead) > gone + NUDGE * 2.0 {
            hits.truncate(known);
            return (stepped, true);
        }
        (plain, false)
    }

    fn escape(&self, from: Vec3, bodies: &rapier3d::prelude::RigidBodySet) -> Vec3 {
        let mut at = from;
        for _ in 0..ESCAPES {
            let place = pose((at, self.turn));
            let mut out = Vec3::ZERO;
            for (_, other) in self.queries.intersect_shape(place, self.shape) {
                let body = other.parent().and_then(|body| bodies.get(body));
                if body.is_some_and(|body| body.is_dynamic()) {
                    continue;
                }
                let contact = query::contact(&place, self.shape, other.position(), other.shape(), 0.0);
                if let Ok(Some(contact)) = contact
                    && contact.dist < -TINY
                {
                    let mut way = plain(contact.normal2);
                    if self.flat {
                        way.z = 0.0;
                    }
                    let deep = SKIN - contact.dist;
                    out += way * (deep - out.dot(way)).max(0.0);
                }
            }
            if out == Vec3::ZERO {
                break;
            }
            at += out;
        }
        at
    }
}

impl Physics {
    pub(super) fn stride(&mut self, world: &mut World, pull: Vec3, delta: f32) -> Result<()> {
        self.met.clear();
        let mut query =
            world.query::<(Entity, &CharacterController, &Body), thrust_ecs::Without<Elsewhere>>()?;
        let found = query.on(world)?;
        let moving = found
            .iter()
            .filter(|(_, _, body)| body.motion != Motion::Fixed && body.velocity.is_finite());
        let moving: Vec<_> = moving
            .map(|(entity, controller, body)| {
                let controller = CharacterController { ..*controller };
                (entity, controller, body.velocity, body.grounded)
            })
            .collect();
        if moving.is_empty() {
            return Ok(());
        }
        if self.round == 1 {
            self.world.detect_collisions(&oneway::Hooks, &());
        }
        let flat = world.resource::<Space>().is_some_and(|space| space.flat);
        for (entity, controller, mut velocity, grounded) in moving {
            let Some(handle) = self.kept.get(&entity).map(|kept| kept.handle) else {
                continue;
            };
            if flat {
                velocity.z = 0.0;
            }
            let pull = pull * controller.gravity;
            let Some(moved) = self.stride_one(handle, controller, (velocity, grounded), pull, flat, delta)
            else {
                continue;
            };
            self.meet(entity, handle, velocity);
            self.shove(handle, &moved, velocity, delta);
            if let Some(body) = self.world.bodies.get_mut(handle) {
                let turn = body.position().rotation;
                body.set_next_kinematic_position(rapier3d::prelude::Pose::from_parts(vector(moved.at), turn));
            }
            if let Some(kept) = self.kept.get_mut(&entity) {
                kept.state.velocity = moved.velocity;
            }
            if let Some(mut body) = world.get_mut::<Body>(entity) {
                body.grounded = moved.grounded;
            }
            if let Some(mut own) = world.get_mut::<CharacterController>(entity) {
                *own = moved.controller;
            }
        }
        Ok(())
    }

    fn stride_one(
        &self,
        own: RigidBodyHandle,
        mut controller: CharacterController,
        (mut velocity, grounded): (Vec3, bool),
        pull: Vec3,
        flat: bool,
        delta: f32,
    ) -> Option<Moved> {
        let bodies = &self.world.bodies;
        let body = bodies.get(own)?;
        let collider = self.world.colliders.get(*body.colliders().first()?)?;
        let shape = collider.shape();
        let place = *body.position();
        let from = plain(place.translation);
        let bottom = shape.compute_aabb(&place).mins.y;
        let (through, rises) = (oneway::is_let_through(body), velocity.y > RISING);
        let solid = |_: ColliderHandle, other: &Collider| {
            if other.parent() == Some(own) {
                return false;
            }
            let loose = |body: RigidBodyHandle| bodies.get(body).is_some_and(RigidBody::is_dynamic);
            if controller.kicks && other.parent().is_some_and(loose) {
                return false;
            }
            if !oneway::is_open(other) {
                return true;
            }
            let over = || other.compute_aabb().maxs.y <= bottom + UNDER;
            let whole = other.shape().as_composite_shape().is_none();
            let inside = || query::intersection_test(&place, shape, other.position(), other.shape());
            !through && !rises && (over() || !whole && inside().is_ok_and(|met| !met.intersecting))
        };
        let filter = self.met_by(Some(own)).predicate(&solid);
        let mover = Mover {
            queries: self.world.query_pipeline_with_filter(filter),
            shape,
            turn: Quat::from_array(place.rotation.to_array()),
            level: controller.slope.clamp(0.0, 89.0).to_radians().cos(),
            flat,
        };
        let beneath = |hit: &Hit| {
            let other = self.world.colliders.get(hit.collider)?;
            bodies.get(other.parent()?)
        };
        let (mut at, mut hits) = (mover.escape(from, bodies), Vec::new());
        let snap = controller.snap.max(SKIN * 2.0);
        let stands = grounded && velocity.y <= RISING;
        if grounded && !stands {
            let floor = mover.below(at, snap);
            let carry = floor.as_ref().and_then(beneath).map(|body| carried(body, at));
            velocity += carry.unwrap_or_default() / delta;
        }
        let before = velocity;
        let mut stepped = false;
        if stands {
            velocity.y = 0.0;
            let way = sideways(velocity) * delta;
            let high = Vec3::Y * controller.step_up.max(0.0);
            (at, stepped) = mover.walk(at, way, [controller.floor, high], &mut hits);
        } else {
            velocity += pull * delta;
            at = mover.slide(at, velocity * delta, false, &mut hits);
        }
        let reach = if stands { snap } else { SKIN * 2.0 };
        let falls = velocity.y <= RISING;
        let floor = mover.below(at, reach).filter(|_| falls);
        controller.landed = 0.0;
        controller.floor = Vec3::ZERO;
        if let Some(hit) = &floor {
            at.y -= hit.far;
            controller.floor = if hit.normal.y >= mover.level {
                hit.normal
            } else {
                Vec3::Y
            };
            if !stands {
                controller.landed = -velocity.y;
            }
            velocity.y = 0.0;
        }
        controller.wall = Vec3::ZERO;
        controller.roof = false;
        for hit in &hits {
            let loose = beneath(hit).is_some_and(RigidBody::is_dynamic);
            controller.roof |= hit.normal.y < ROOF;
            if hit.normal.y.abs() < mover.level && !mover.holds(hit) {
                controller.wall = hit.normal;
            }
            if loose || stepped {
                continue;
            }
            let normal = if floor.is_some() && hit.normal.y < mover.level {
                sideways(hit.normal).normalize_or_zero()
            } else {
                hit.normal
            };
            if floor.is_none() || hit.normal.y < mover.level {
                velocity = against(velocity, normal);
            }
        }
        let carry = floor.as_ref().and_then(beneath).map(|body| carried(body, at));
        let carry = carry.filter(|carry| carry.length() > TINY);
        if let Some(carry) = carry {
            at = mover.slide(at, carry, false, &mut Vec::new());
        }
        if !before.is_finite() || !at.is_finite() || !velocity.is_finite() {
            return None;
        }
        if flat {
            at.z = 0.0;
        }
        Some(Moved {
            at,
            velocity,
            controller,
            grounded: floor.is_some(),
            hits,
        })
    }

    fn meet(&mut self, entity: Entity, own: RigidBodyHandle, velocity: Vec3) {
        let world = &self.world;
        let Some(body) = world.bodies.get(own) else { return };
        let collider = body.colliders().first();
        let Some(collider) = collider.and_then(|own| world.colliders.get(*own)) else {
            return;
        };
        let Some(capsule) = collider.shape().as_capsule() else {
            return;
        };
        let wide = Capsule {
            radius: capsule.radius + SKIN * 2.0,
            ..*capsule
        };
        let place = *body.position();
        let filter = self.met_by(Some(own)).exclude_rigid_body(own);
        let queries = world.query_pipeline_with_filter(filter);
        let mut met = Vec::new();
        for (handle, other) in queries.intersect_shape(place, &wide) {
            let Some(second) = self.owners.get(&handle) else {
                continue;
            };
            let contact = query::contact(&place, &wide, other.position(), other.shape(), 0.0);
            let normal = contact.ok().flatten().map_or(Vec3::Y, |hit| plain(hit.normal1));
            let speed = other
                .parent()
                .and_then(|body| world.bodies.get(body))
                .map_or(Vec3::ZERO, |body| plain(body.linvel()));
            met.push(Met {
                pair: (entity, *second),
                speed: (velocity - speed).dot(normal).abs(),
            });
        }
        self.met.extend(met);
    }

    fn shove(&mut self, own: RigidBodyHandle, moved: &Moved, velocity: Vec3, delta: f32) {
        let most = moved.controller.push_force.max(0.0) * delta;
        for hit in &moved.hits {
            let other = self.world.colliders.get(hit.collider);
            let other = other.and_then(Collider::parent).filter(|other| *other != own);
            let Some(body) = other.and_then(|other| self.world.bodies.get_mut(other)) else {
                continue;
            };
            let way = -sideways(hit.normal);
            if !body.is_dynamic() || way.length() < 0.3 {
                continue;
            }
            let way = way.normalize();
            let point = vector(hit.point);
            let faster = way.dot(velocity - plain(body.velocity_at_point(point)));
            if faster > 0.0 {
                let push = (faster * body.mass()).min(most);
                body.apply_impulse_at_point(vector(way * push), point, true);
            }
        }
    }

    pub(super) fn is_character(&self, entity: Entity) -> bool {
        let kept = self.kept.get(&entity);
        kept.is_some_and(|kept| matches!(kept.key.form, Form::Character { .. }))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

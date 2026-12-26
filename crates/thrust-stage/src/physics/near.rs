use super::{Physics, plain, pose, vector};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::{
    Ball, ColliderHandle, InteractionGroups, QueryFilter, Ray, RayIntersection, RigidBodyHandle, Vector,
};
use thrust_character::{Bone, Ground, Place as Joint};
use thrust_core::math::{Quat, Vec3, vec3};
use thrust_ecs::Entity;
use thrust_physics::{BoneState, Doll, Sets};

const ABOVE: f32 = 0.6;
const DEEP: f32 = 1.6;
const AROUND: f32 = 0.17;
const HIGHEST_STEP: f32 = 0.45;
const LEVEL: f32 = 0.6;
const LENS: f32 = 0.16;
const FAR: f32 = 1000.0;
const AROUND_EYE: usize = 4;

pub struct Near<'a> {
    physics: &'a Physics,
    own: Option<RigidBodyHandle>,
    doll: &'a [RigidBodyHandle],
}

#[derive(Clone, Copy, Debug)]
pub struct Floor {
    pub height: f32,
    pub velocity: Vec3,
}

impl Near<'_> {
    pub fn is_new(&self) -> bool {
        self.physics.round == 0
    }

    fn down(&self, from: Vec3, deep: f32) -> Option<(ColliderHandle, RayIntersection)> {
        let bodies = &self.physics.world.colliders;
        let others = |handle: ColliderHandle, _: &rapier3d::prelude::Collider| {
            let body = bodies.get(handle).and_then(|collider| collider.parent());
            body.is_none_or(|body| Some(body) != self.own && !self.doll.contains(&body))
        };
        let filter = self.physics.met_by(self.own).predicate(&others);
        let ray = Ray::new(vector(from), vector(Vec3::NEG_Y));
        self.physics
            .world
            .cast_ray_and_get_normal(&ray, deep, true, filter)
    }

    pub fn ground(&self, place: Vec3) -> Option<Ground> {
        let (_, hit) = self.down(place + Vec3::Y * ABOVE, DEEP)?;
        (hit.time_of_impact > 0.0).then(|| Ground {
            height: place.y + ABOVE - hit.time_of_impact,
            normal: plain(hit.normal),
        })
    }

    pub fn floor(&self, feet: Vec3) -> Option<Floor> {
        let sides = [
            (0.0, 0.0),
            (AROUND, 0.0),
            (-AROUND, 0.0),
            (0.0, AROUND),
            (0.0, -AROUND),
        ];
        let hits = sides.into_iter().filter_map(|(x, z)| {
            let from = feet + vec3(x, ABOVE, z);
            let (collider, hit) = self.down(from, DEEP)?;
            let height = from.y - hit.time_of_impact;
            let good = hit.time_of_impact > 0.0 && hit.normal.y > LEVEL && height <= feet.y + HIGHEST_STEP;
            good.then_some((collider, height))
        });
        let (collider, height) = hits.max_by(|one, two| one.1.total_cmp(&two.1))?;
        let world = &self.physics.world;
        let body = world
            .colliders
            .get(collider)
            .and_then(|collider| collider.parent());
        let body = body.and_then(|body| world.bodies.get(body));
        let velocity = body.filter(|body| body.is_kinematic());
        let velocity = velocity.map_or(Vec3::ZERO, |body| {
            plain(body.velocity_at_point(vector(feet.with_y(height))))
        });
        Some(Floor { height, velocity })
    }

    pub fn free_way(&self, from: Vec3, to: Vec3) -> f32 {
        let bodies = &self.physics.world.colliders;
        let others = |handle: ColliderHandle, _: &rapier3d::prelude::Collider| {
            let body = bodies.get(handle).and_then(|collider| collider.parent());
            let body = body.and_then(|body| self.physics.world.bodies.get(body));
            body.is_none_or(|body| !body.is_dynamic())
        };
        let filter = QueryFilter::default().exclude_sensors().predicate(&others);
        let options = ShapeCastOptions {
            max_time_of_impact: 1.0,
            ..ShapeCastOptions::default()
        };
        let world = &self.physics.world;
        let place = pose((from, Quat::IDENTITY));
        let hit = world.cast_shape(&place, vector(to - from), &Ball::new(LENS), options, filter);
        hit.map_or(1.0, |(_, hit)| hit.time_of_impact.clamp(0.0, 1.0))
    }
}

impl Physics {
    pub fn near<'a>(&'a self, own: Entity, doll: Option<&'a Doll>) -> Near<'a> {
        Near {
            physics: self,
            own: self.kept.get(&own).map(|kept| kept.handle),
            doll: doll.map_or(&[], Doll::handles),
        }
    }

    pub fn aimed(&self, from: Vec3, way: Vec3) -> Option<Entity> {
        let ray = Ray::new(vector(from), vector(way.normalize_or_zero()));
        let around: std::cell::RefCell<Vec<ColliderHandle>> = Vec::new().into();
        for _ in 0..AROUND_EYE {
            let others =
                |handle: ColliderHandle, _: &rapier3d::prelude::Collider| !around.borrow().contains(&handle);
            let filter = QueryFilter::default().exclude_sensors().predicate(&others);
            let (collider, hit) = self.world.cast_ray_and_get_normal(&ray, FAR, true, filter)?;
            if hit.time_of_impact > 0.0 {
                return self.owners.get(&collider).copied();
            }
            around.borrow_mut().push(collider);
        }
        None
    }

    pub fn doll(&mut self, bones: &[Bone]) -> Doll {
        let sets = Sets {
            bodies: &mut self.world.bodies,
            colliders: &mut self.world.colliders,
            joints: &mut self.world.impulse_joints,
        };
        Doll::new(sets, bones, InteractionGroups::default())
    }

    pub fn throw(&mut self, doll: &mut Doll, [now, before]: [&[Joint]; 2], push: Vec3) {
        let bodies = &mut self.world.bodies;
        doll.fall(bodies, now, before, crate::session::STEP);
        for handle in doll.handles() {
            if let Some(body) = bodies.get_mut(*handle) {
                let height = body.translation().y - now[0].1.y;
                let share = (0.8 + height).clamp(0.2, 1.6);
                body.set_linvel(body.linvel() + vector(push * share), true);
            }
        }
    }

    pub fn settle(&mut self, doll: &mut Doll, turns: &[Quat], strength: f32, joints: &mut [Joint]) -> f32 {
        doll.places(&self.world.bodies, joints);
        doll.flex(&mut self.world.impulse_joints, turns, strength);
        doll.brake(&mut self.world.bodies);
        let hips = doll
            .handles()
            .first()
            .and_then(|hips| self.world.bodies.get(*hips));
        hips.map_or(0.0, |hips: &rapier3d::prelude::RigidBody| {
            let speed: Vector = hips.linvel();
            speed.length()
        })
    }

    pub fn states(&self, doll: &Doll) -> Vec<f32> {
        let numbers = |state: BoneState| {
            let turn = state.place.0.to_array().into_iter();
            let rest = [state.place.1, state.velocity, state.spin];
            turn.chain(rest.into_iter().flat_map(|part| part.to_array()))
        };
        doll.states(&self.world.bodies).flat_map(numbers).collect()
    }

    pub fn lay(&mut self, doll: &mut Doll, numbers: &[f32], limp: bool, joints: &mut [Joint]) {
        let part = |from: &[f32]| vec3(from[0], from[1], from[2]);
        let states = numbers.as_chunks::<13>().0.iter().map(|bone| BoneState {
            place: (Quat::from_slice(bone), part(&bone[4..])),
            velocity: part(&bone[7..]),
            spin: part(&bone[10..]),
        });
        let states: Vec<_> = states.collect();
        doll.restore(&mut self.world.bodies, &states, limp);
        doll.places(&self.world.bodies, joints);
    }

    pub fn stow(&mut self, doll: &mut Doll) {
        doll.stow(&mut self.world.bodies);
    }

    pub fn forget(&mut self, doll: &Doll) {
        for handle in doll.handles() {
            self.world.remove_body(*handle);
        }
    }
}

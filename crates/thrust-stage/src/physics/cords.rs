use super::joints::{Names, Shape, moved, shape_of};
use super::{Form, Physics};
use rapier3d::prelude::{PhysicsWorld, RigidBodyHandle};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::Arc;
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
use thrust_physics::{Cordage, Hold, RopeDesc, TiedRope};
use thrust_play::{Bond, Joint, RopeLine, RopeLines};

const SPACING: f32 = 0.1;
const FEWEST: f32 = 8.0;
const MOST: f32 = 96.0;
const THINNEST: f32 = 0.008;
const WEIGHT: f32 = 800.0;
const SHARE: f32 = 0.1;
const LIGHTEST: f32 = 0.002;
const DAMPING: f32 = 0.6;
const GIVES: f32 = 0.001;

struct Laid {
    rope: TiedRope,
    shape: Shape,
    bodies: [Option<RigidBodyHandle>; 2],
    width: f32,
    length: f32,
    torn: bool,
    shown: bool,
    round: u32,
}

#[derive(Default)]
pub(super) struct Cords {
    cordage: Cordage,
    laid: HashMap<Entity, Laid>,
}

pub(super) fn lies(joint: &Joint) -> bool {
    joint.lies && joint.kind == Bond::Rope
}

impl Cords {
    pub fn stir(&mut self) {
        self.cordage.wake();
    }

    pub fn step(&mut self, world: &mut PhysicsWorld, delta: f32) {
        self.cordage.step(world, delta);
    }

    fn drop_one(&mut self, world: &mut PhysicsWorld, entity: Entity) {
        if let Some(old) = self.laid.remove(&entity) {
            self.cordage.remove(&mut world.bodies, old.rope);
        }
    }

    fn middle(&self, rope: TiedRope) -> Vec3 {
        let points = self.cordage.points(rope);
        points.get(points.len() / 2).copied().unwrap_or_default()
    }
}

impl Physics {
    #[cfg(feature = "live")]
    pub fn hang_anew(&mut self) {
        self.cords = Cords::default();
    }

    pub(super) fn lay(&mut self, world: &mut World) -> Result<()> {
        let mut query = world.query::<(Entity, &Joint), ()>()?;
        let found = query.on(world)?;
        let found = found.iter().filter(|(_, joint)| !self.flat && lies(joint));
        let found: Vec<_> = found.map(|(entity, _)| entity).collect();
        if found.is_empty() && self.cords.laid.is_empty() {
            return Ok(());
        }
        let mut names = None;
        for entity in found {
            let Some(kept) = self.kept.get(&entity) else {
                continue;
            };
            let (own, character) = (kept.handle, matches!(kept.key.form, Form::Character { .. }));
            let Some(joint) = world.get::<Joint>(entity).filter(|_| !character) else {
                continue;
            };
            let shape = shape_of(joint, false);
            let (broken, width, length) = (joint.broken, joint.width, joint.length);
            let bodies = &self.world.bodies;
            let stands = |laid: &&mut Laid| {
                let ends = [Some(own), laid.bodies[1]];
                laid.shape == shape
                    && laid.width == width
                    && laid.bodies[0] == ends[0]
                    && ends.iter().flatten().all(|body| bodies.contains(*body))
                    && (broken || !laid.torn)
            };
            let known = self.cords.laid.get_mut(&entity);
            let renewed = known.as_ref().is_some_and(|laid| laid.shape != shape);
            if let Some(laid) = known.filter(stands) {
                laid.round = self.round;
                let changed = std::mem::replace(&mut laid.length, length) != length;
                let (rope, cuts) = (laid.rope, broken && !std::mem::replace(&mut laid.torn, broken));
                if changed && length > 0.0 {
                    self.cords.cordage.set_length(rope, length);
                    if let Some(mut joint) = world.get_mut::<Joint>(entity) {
                        joint.reach = length;
                    }
                }
                if cuts {
                    let middle = self.cords.middle(rope);
                    self.cords.cordage.cut(&mut self.world.bodies, rope, middle);
                }
                continue;
            }
            self.cords.drop_one(&mut self.world, entity);
            if broken {
                continue;
            }
            if names.is_none() {
                names = Some(Names::of(world)?);
            }
            if let Some(names) = &names {
                self.hang(world, names, entity, renewed);
            }
        }
        let round = self.round;
        let gone = self.cords.laid.iter().filter(|(_, laid)| laid.round != round);
        for entity in gone.map(|(entity, _)| *entity).collect::<Vec<_>>() {
            self.cords.drop_one(&mut self.world, entity);
        }
        Ok(())
    }

    fn hang(&mut self, world: &mut World, names: &Names, entity: Entity, renewed: bool) {
        let Some(tying) = self.ready(world, names, entity, renewed) else {
            return;
        };
        let (Some(joint), Some(kept)) = (world.get::<Joint>(entity), self.kept.get(&entity)) else {
            return;
        };
        let (width, length) = (joint.width, joint.length);
        let [far, near] = tying.points;
        let long = tying.reach.max(far.distance(near));
        let radius = width.max(THINNEST) * 0.5;
        let ends = [Some(tying.own), tying.partner];
        let masses = ends.into_iter().flatten().filter_map(|own| {
            let body = self.world.bodies.get(own)?;
            body.is_dynamic().then(|| body.mass())
        });
        let load = masses.fold(0.0, f32::max);
        let heavy = PI * radius * radius * long * WEIGHT;
        let mass = heavy
            .min(if load > 0.0 { load * SHARE } else { heavy })
            .max(LIGHTEST);
        let weight = (load + mass) * super::plain(self.world.gravity).length().max(1.0);
        let desc = RopeDesc {
            ends: [near, far],
            holds: [Hold::Free, Hold::Place],
            length: tying.reach,
            pieces: (long / SPACING).clamp(FEWEST, MOST) as usize,
            radius,
            mass,
            stretch: GIVES / weight,
            damping: DAMPING,
            strength: f32::MAX,
            ..RopeDesc::default()
        };
        let bodies = ends;
        let layers = kept.key.layers;
        let cordage = &mut self.cords.cordage;
        let rope = cordage.add(&mut self.world.bodies, &desc, bodies, layers);
        let laid = Laid {
            rope,
            shape: tying.shape,
            bodies,
            width,
            length,
            torn: false,
            shown: false,
            round: self.round,
        };
        self.cords.laid.insert(entity, laid);
    }

    pub(super) fn show_cords(&mut self, world: &mut World) {
        let lines = world.remove_resource::<RopeLines>();
        if self.cords.laid.is_empty() {
            return;
        }
        let mut lines = lines.unwrap_or_default();
        lines.0.retain(|entity, _| self.cords.laid.contains_key(entity));
        for (entity, laid) in &mut self.cords.laid {
            let cordage = &mut self.cords.cordage;
            let Some(mut joint) = world.get_mut::<Joint>(*entity) else {
                continue;
            };
            let load = if laid.torn {
                0.0
            } else {
                cordage.tension(laid.rope)
            };
            let points = cordage.points(laid.rope);
            let ends = points.first().zip(points.last());
            let far = ends.map_or(0.0, |(first, last)| first.distance(*last));
            let breaks = !laid.torn && joint.strength > 0.0 && load > joint.strength;
            if breaks {
                let near = points[points.len() / 2];
                cordage.cut(&mut self.world.bodies, laid.rope, near);
                laid.torn = true;
            }
            if breaks || moved(&mut joint, load, far) {
                (joint.load, joint.turned, joint.broken) = (load, far, joint.broken || breaks);
            }
            if laid.shown && lines.0.contains_key(entity) && !breaks && !cordage.moves(laid.rope) {
                continue;
            }
            laid.shown = true;
            let line = RopeLine {
                points: cordage.points(laid.rope).to_vec(),
                joined: cordage.joined(laid.rope).to_vec(),
            };
            lines.0.insert(*entity, Arc::new(line));
        }
        world.insert_resource(lines);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "tests/cords.rs"]
mod tests;

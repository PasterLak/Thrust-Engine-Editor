use crate::eye::{Known, matrix_of, places};
use crate::physics::Physics;
use crate::physics::draping::Near;
use crate::picture::drapes::{Drape, describe, same};
use std::collections::HashMap;
use std::sync::Arc;
use thrust_core::Result;
use thrust_core::math::{Affine3A, Quat, Vec3};
use thrust_ecs::{Entity, World};
use thrust_physics::{BodyDesc, Cloth as Weave, ClothDesc, RigidBodies};
use thrust_play::{Camera, Cloth, Folds, Hung, Pinch, Weaves};

const HANDFUL: f32 = 0.05;
const MOST: usize = 12;
const TORN: f32 = 0.25;
const AROUND: f32 = 0.3;
const FASTEST: f32 = 0.05;
const ROUNDS: usize = 2;
const LEAP: f32 = 0.35;
const HASTE: f32 = 6.0;
const FAR: Vec3 = Vec3::new(0.0, -900.0, 0.0);

struct Woven {
    desc: ClothDesc,
    hung: Hung,
    from: Vec3,
    weave: Weave,
    room: RigidBodies,
    known: HashMap<Entity, (usize, Vec3)>,
    led: Vec<(usize, Vec3, Vec3)>,
    middle: Vec3,
}

struct Hold {
    cloth: Entity,
    points: Vec<(usize, Vec3)>,
    from: Vec3,
}

#[derive(Default)]
pub struct Cloths {
    list: HashMap<Entity, Woven>,
    holds: HashMap<Entity, Hold>,
    near: Vec<Near>,
    step: u32,
}

fn corners(desc: &ClothDesc) -> [(usize, Vec3); 4] {
    let [columns, rows] = desc.cells;
    let last = (columns + 1) * rows;
    let (edge, fly) = (desc.edge * desc.size.y, desc.fly * desc.size.x);
    [
        (0, desc.hoist),
        (columns, desc.hoist + fly),
        (last, desc.hoist + edge),
        (last + columns, desc.hoist + edge + fly),
    ]
}

fn empty_room() -> RigidBodies {
    let mut room = RigidBodies::new(0.2, 1.0);
    room.set_pull(Vec3::ZERO);
    room
}

impl Woven {
    fn new(desc: ClothDesc, hung: Hung, from: Vec3) -> Self {
        let mut weave = Weave::new(desc);
        if hung != Hung::Edge {
            weave.loosen();
        }
        let mut own = Self {
            desc,
            hung,
            from,
            weave,
            room: empty_room(),
            known: HashMap::new(),
            led: Vec::new(),
            middle: desc.hoist + (desc.edge * desc.size.y + desc.fly * desc.size.x) * 0.5,
        };
        own.tie();
        own
    }

    fn tie(&mut self) {
        if self.hung == Hung::Corners {
            for (index, place) in corners(&self.desc) {
                self.weave.pin(index, Some(place));
            }
        }
    }

    fn bounds(&self) -> [Vec3; 2] {
        let places = self.weave.positions();
        let low = places.iter().copied().fold(Vec3::INFINITY, Vec3::min);
        let high = places.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max);
        [low - AROUND, high + AROUND]
    }

    fn step(&mut self, own: &Cloth, physics: &mut Physics, near: &mut Vec<Near>, delta: f32) {
        physics.near_cloth(self.bounds(), near);
        for (index, _) in self.known.values() {
            self.room.put(*index, Quat::IDENTITY, FAR);
        }
        for body in near.iter() {
            let known = self.known.get(&body.entity).copied();
            let known = known.filter(|(_, size)| size.abs_diff_eq(body.size, 1e-4));
            let index = match known {
                Some((index, _)) => index,
                None => {
                    let Some(shape) = physics.cloth_shape(body.entity) else {
                        continue;
                    };
                    let desc = BodyDesc {
                        rotation: body.place.1,
                        position: body.place.0,
                        mass: body.mass.max(1e-3),
                        friction: 0.6,
                        bounce: 0.0,
                        drag: 0.0,
                        buoyancy: 0.0,
                    };
                    let index = self.room.add(&shape, desc);
                    self.known.insert(body.entity, (index, body.size));
                    index
                }
            };
            self.room.put(index, body.place.1, body.place.0);
        }
        self.room.rest();
        let mut speeds: Vec<_> = near.iter().map(|body| (body.velocity, body.spin)).collect();
        for round in 1..=ROUNDS {
            let share = round as f32 / ROUNDS as f32;
            for (body, (speed, spin)) in near.iter().zip(&speeds) {
                let Some((index, _)) = self.known.get(&body.entity).copied() else {
                    continue;
                };
                let place = body.place.0 - body.velocity * (delta * (1.0 - share));
                self.room.put(index, body.place.1, place);
                self.room.release(index, *speed, *spin);
                if !body.free {
                    self.room.hold(index, body.place.1, place);
                }
            }
            for (index, from, to) in &self.led {
                self.weave.pin(*index, Some(from.lerp(*to, share)));
            }
            self.weave
                .advance_among(delta / ROUNDS as f32, Drape::breeze(own), &mut self.room);
            for (body, (speed, _)) in near.iter().zip(&mut speeds) {
                if let Some((index, _)) = self.known.get(&body.entity) {
                    *speed = self.room.velocity(*index);
                }
            }
        }
        self.led.clear();
        for body in near.iter().filter(|body| body.free) {
            let Some((index, _)) = self.known.get(&body.entity) else {
                continue;
            };
            let change = self.room.velocity(*index) - body.velocity;
            if change.length() > FASTEST * delta {
                physics.nudge(body.entity, change);
            }
        }
    }

    fn folds(&self, step: u32) -> Folds {
        let positions = self.weave.positions().iter();
        Folds {
            positions: positions.map(|place| *place - self.from).collect(),
            normals: self.weave.normals().to_vec(),
            step,
        }
    }
}

fn eye_of(world: &mut World, known: &Known) -> Result<Vec3> {
    let mut query = world.query::<(Entity, &Camera), ()>()?;
    let cameras = query.on(world)?;
    let active = cameras.iter().find(|(_, camera)| camera.active);
    let active = active.map(|(entity, _)| entity);
    Ok(active.map_or(Vec3::ZERO, |own| matrix_of(world, known, own).translation.into()))
}

impl Cloths {
    pub fn clear(&mut self, world: &mut World) {
        *self = Self {
            step: self.step,
            ..Self::default()
        };
        world.remove_resource::<Weaves>();
    }

    pub fn step(&mut self, world: &mut World, physics: &mut Physics, delta: f32) -> Result<()> {
        let mut query = world.query::<(Entity, &Cloth), ()>()?;
        let found = query.on(world)?;
        let solid = found.iter().filter(|(_, cloth)| cloth.is_solid());
        let solid: Vec<_> = solid.map(|(entity, _)| entity).collect();
        if solid.is_empty() {
            if !self.list.is_empty() {
                self.clear(world);
            }
            return Ok(());
        }
        let known = places(world)?;
        let eye = eye_of(world, &known)?;
        self.step = self.step.wrapping_add(1);
        self.list.retain(|entity, _| solid.contains(entity));
        for entity in &solid {
            self.hang(world, &known, *entity);
        }
        self.pinch(world, &known, delta)?;
        let mut near = std::mem::take(&mut self.near);
        let mut weaves = world.remove_resource::<Weaves>().unwrap_or_default();
        weaves.0.retain(|entity, _| self.list.contains_key(entity));
        for (entity, woven) in &mut self.list {
            let Some(own) = world.get::<Cloth>(*entity) else {
                continue;
            };
            let begun = weaves.0.contains_key(entity);
            if begun && woven.middle.distance(eye) > own.reach {
                continue;
            }
            woven.step(own, physics, &mut near, delta);
            if !woven.weave.is_resting() || !begun {
                weaves.0.insert(*entity, Arc::new(woven.folds(self.step)));
            }
        }
        self.near = near;
        world.insert_resource(weaves);
        Ok(())
    }

    fn hang(&mut self, world: &mut World, known: &Known, entity: Entity) {
        let matrix = matrix_of(world, known, entity);
        let from = Vec3::from(matrix.translation);
        let Some(mut own) = world.get_mut::<Cloth>(entity) else {
            return;
        };
        let Some(mut desc) = describe(&own, &matrix).filter(|_| from.is_finite()) else {
            self.list.remove(&entity);
            return;
        };
        desc.hoist += from;
        let renew = std::mem::take(&mut own.renew);
        let fits = |woven: &Woven| same(&woven.desc, &desc) && woven.hung == own.hung;
        if renew || !self.list.get(&entity).is_some_and(fits) {
            self.holds.retain(|_, hold| hold.cloth != entity);
            self.list.insert(entity, Woven::new(desc, own.hung, from));
        }
    }

    fn pinch(&mut self, world: &mut World, known: &Known, delta: f32) -> Result<()> {
        let fingers = crate::widgets::all::<Pinch>(world)?;
        let gone: Vec<_> = self.holds.keys().filter(|own| !fingers.contains(own)).collect();
        for finger in gone.into_iter().copied().collect::<Vec<_>>() {
            self.let_go(finger);
        }
        for finger in fingers {
            let matrix = matrix_of(world, known, finger);
            let (_, turn, place) = matrix.to_scale_rotation_translation();
            let Some(mut own) = world.get_mut::<Pinch>(finger) else {
                continue;
            };
            let hand = Affine3A::from_rotation_translation(turn.normalize(), place);
            own.near = hand.is_finite() && self.touched(place, own.reach).is_some();
            if !own.on || !hand.is_finite() {
                self.let_go(finger);
                (own.holds, own.load) = (false, 0.0);
                continue;
            }
            if !own.holds {
                own.holds = self.take(finger, &hand, own.reach);
            }
            if own.holds {
                own.load = self.carry(finger, &hand, delta);
                own.holds = self.holds.contains_key(&finger);
            }
        }
        Ok(())
    }

    fn touched(&self, point: Vec3, reach: f32) -> Option<(Entity, Vec3)> {
        let found = self.list.iter().filter_map(|(entity, woven)| {
            let index = woven.weave.nearest(point, reach)?;
            let place = woven.weave.positions()[index];
            Some((*entity, place, place.distance(point)))
        });
        let found = found.min_by(|one, two| one.2.total_cmp(&two.2));
        found.map(|(cloth, place, _)| (cloth, place))
    }

    fn take(&mut self, finger: Entity, hand: &Affine3A, reach: f32) -> bool {
        let from = Vec3::from(hand.translation);
        let Some((cloth, middle)) = self.touched(from, reach) else {
            return false;
        };
        let back = hand.inverse();
        let places = self.list[&cloth].weave.positions().iter().enumerate();
        let points = places
            .filter(|(_, place)| place.distance(middle) < HANDFUL)
            .map(|(index, place)| (index, back.transform_point3(*place)))
            .take(MOST);
        let points = points.collect();
        self.holds.insert(finger, Hold { cloth, points, from });
        true
    }

    fn carry(&mut self, finger: Entity, hand: &Affine3A, delta: f32) -> f32 {
        let Some(hold) = self.holds.get_mut(&finger) else {
            return 0.0;
        };
        let place = Vec3::from(hand.translation);
        if place.distance(std::mem::replace(&mut hold.from, place)) > LEAP {
            self.let_go(finger);
            return 0.0;
        }
        let Some(woven) = self.list.get_mut(&hold.cloth) else {
            self.holds.remove(&finger);
            return 0.0;
        };
        let goals = hold.points.iter();
        let goals: Vec<_> = goals
            .map(|(index, place)| (*index, hand.transform_point3(*place)))
            .collect();
        let slack = woven.weave.slack(&goals);
        for (index, goal) in goals {
            let now = woven.weave.positions()[index];
            let way = (goal + slack - now).clamp_length_max(HASTE * delta);
            woven.led.push((index, now, now + way));
        }
        let load = slack.length();
        if load > TORN {
            self.let_go(finger);
        }
        load
    }

    fn let_go(&mut self, finger: Entity) {
        let Some(hold) = self.holds.remove(&finger) else {
            return;
        };
        if let Some(woven) = self.list.get_mut(&hold.cloth) {
            for (index, _) in hold.points {
                woven.weave.pin(index, None);
            }
            woven.tie();
        }
    }
}

#[cfg(test)]
#[path = "cloths/tests.rs"]
mod tests;

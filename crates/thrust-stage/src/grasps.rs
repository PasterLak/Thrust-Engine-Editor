use crate::eye::{Known, matrix_of, places};
use crate::physics::Physics;
use std::collections::HashMap;
use thrust_core::Result;
use thrust_core::math::{Affine3A, Quat, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::{Body, Grasp, Handheld, Motion, Place, Thing, Tracked};

const CLOSED: f32 = 0.55;
const OPEN: f32 = 0.35;
const PULLED: f32 = 0.22;
const FASTEST: f32 = 25.0;
const LEAP: f32 = 1.0;
const LOST: f32 = 1.5;
const PATIENCE: f32 = 0.6;
const MEMORY: f32 = 0.06;
const TWIRL: f32 = 30.0;

struct Held {
    body: Entity,
    from: (Vec3, Quat),
    to: (Vec3, Quat),
    age: f32,
    speed: Vec3,
    spin: Vec3,
    before: (Vec3, Quat),
}

#[derive(Default)]
pub struct Grasps {
    held: HashMap<Entity, Held>,
    closed: HashMap<Entity, bool>,
}

fn pose(world: &World, known: &Known, entity: Entity) -> (Vec3, Quat) {
    let (_, turn, place) = matrix_of(world, known, entity).to_scale_rotation_translation();
    (place, turn.normalize())
}

fn is_loose(world: &World, entity: Entity) -> bool {
    let body = world.get::<Body>(entity);
    body.is_some_and(|body| body.motion == Motion::Free && !body.trigger && !body.upright)
}

fn number(world: &World, entity: Option<Entity>) -> u32 {
    let thing = entity.and_then(|entity| world.get::<Thing>(entity));
    thing.map_or(0, |thing| thing.id)
}

fn turn_of(turn: Quat) -> Vec3 {
    let turn = if turn.w < 0.0 { -turn } else { turn };
    turn.normalize().to_scaled_axis()
}

fn soft(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

impl Held {
    fn carry(&mut self, world: &mut World, known: &Known, (place, turn): (Vec3, Quat), delta: f32) -> bool {
        self.age += delta;
        let blend = (delta / MEMORY).min(1.0);
        let moved = place - self.before.0;
        let turned = turn_of(turn * self.before.1.inverse());
        let leaps = moved.length() > LEAP;
        if !leaps {
            self.speed = self.speed.lerp(moved / delta, blend);
            self.spin = self.spin.lerp(turned / delta, blend);
        }
        self.before = (place, turn);
        let share = soft((self.age / PULLED).min(1.0));
        let goal = place + turn * self.from.0.lerp(self.to.0, share);
        let goal_turn = turn * self.from.1.slerp(self.to.1, share);
        let now = pose(world, known, self.body);
        let away = goal - now.0;
        if !away.is_finite() || !leaps && self.age > PATIENCE && away.length() > LOST {
            return false;
        }
        if leaps {
            let above = world.get::<Thing>(self.body).map_or(0, |thing| thing.parent);
            let above = known.get(&above).filter(|_| above != 0);
            let above = above.map_or(Affine3A::IDENTITY, |above| matrix_of(world, known, *above));
            let own = above.inverse() * Affine3A::from_rotation_translation(goal_turn, goal);
            let (_, turn, position) = own.to_scale_rotation_translation();
            if let Some(mut place) = world.get_mut::<Place>(self.body) {
                place.position = position;
                place.set_turn(turn.normalize());
            }
        }
        let Some(mut body) = world.get_mut::<Body>(self.body) else {
            return false;
        };
        if leaps {
            (body.velocity, body.spin) = (Vec3::ZERO, Vec3::ZERO);
            return true;
        }
        body.velocity = (away / delta).clamp_length_max(FASTEST);
        let spin = turn_of(goal_turn * now.1.inverse()) / delta;
        body.spin = spin.clamp_length_max(TWIRL).map(f32::to_degrees);
        true
    }
}

impl Grasps {
    pub fn clear(&mut self) {
        self.held.clear();
        self.closed.clear();
    }

    fn drop(&mut self, world: &mut World, hand: Entity, thrown: bool) {
        let Some(held) = self.held.remove(&hand) else {
            return;
        };
        if thrown && let Some(mut body) = world.get_mut::<Body>(held.body) {
            body.velocity = held.speed.clamp_length_max(FASTEST);
            body.spin = held.spin.clamp_length_max(TWIRL).map(f32::to_degrees);
        }
        if let Some(mut own) = world.get_mut::<Handheld>(held.body) {
            (own.hand, own.trigger, own.primary) = (0, 0.0, false);
        }
    }

    pub fn step(&mut self, world: &mut World, physics: &Physics, delta: f32) -> Result<()> {
        let hands = crate::widgets::all::<Grasp>(world)?;
        let gone: Vec<_> = self
            .held
            .keys()
            .filter(|hand| !hands.contains(hand))
            .copied()
            .collect();
        for hand in gone {
            self.drop(world, hand, false);
        }
        if hands.is_empty() || delta <= 0.0 {
            return Ok(());
        }
        let known = places(world)?;
        for hand in hands {
            self.guide(world, physics, &known, hand, delta);
        }
        Ok(())
    }

    fn guide(&mut self, world: &mut World, physics: &Physics, known: &Known, hand: Entity, delta: f32) {
        let Some(own) = world.get::<Grasp>(hand) else {
            return;
        };
        let (reach, far, middle) = (own.reach.max(0.0), own.far.max(0.0), own.middle);
        let tracked = world.get::<Tracked>(hand);
        let squeeze = tracked.map_or(0.0, |own| own.squeeze);
        let (trigger, primary) = tracked.map_or((0.0, false), |own| (own.trigger, own.primary));
        let busy = tracked.is_some_and(|own| own.beam > 0.0);
        let before = self.closed.get(&hand).copied().unwrap_or(false);
        let gripped = squeeze > if before { OPEN } else { CLOSED };
        let closed = own.on || own.by_button && gripped;
        self.closed.insert(hand, closed);
        let place = pose(world, known, hand);
        if !closed
            || self
                .held
                .get(&hand)
                .is_some_and(|held| !is_loose(world, held.body))
        {
            self.drop(world, hand, true);
        }
        let (mut near, mut away) = (None, 0.0);
        if !self.held.contains_key(&hand) {
            let palm = place.0 + place.1 * middle;
            let close = physics.loose_near(palm, reach);
            let ahead = || physics.loose_ahead(place.0, place.1 * Vec3::NEG_Z, far);
            near = close.or_else(|| if busy { None } else { ahead() });
            near = near.filter(|body| is_loose(world, *body));
            let spot = near.map(|body| pose(world, known, body).0);
            away = spot.map_or(0.0, |spot| spot.distance(place.0));
            if let Some(body) = near.filter(|_| closed && !before) {
                self.take(world, known, (hand, place), (body, close.is_some()));
            }
        }
        let mut holds = None;
        if let Some(held) = self.held.get_mut(&hand) {
            holds = Some(held.body);
            if held.carry(world, known, place, delta) {
                if let Some(mut own) = world.get_mut::<Handheld>(held.body) {
                    (own.trigger, own.primary) = (trigger, primary);
                }
            } else {
                self.drop(world, hand, false);
                holds = None;
            }
        }
        let numbers = (number(world, near), number(world, holds));
        if let Some(mut own) = world.get_mut::<Grasp>(hand) {
            (own.near, own.holds) = numbers;
            own.away = away;
        }
    }

    fn take(
        &mut self,
        world: &mut World,
        known: &Known,
        (hand, place): (Entity, (Vec3, Quat)),
        (body, close): (Entity, bool),
    ) {
        let other = self.held.iter().find(|(_, held)| held.body == body);
        if let Some(other) = other.map(|(hand, _)| *hand) {
            self.drop(world, other, false);
        }
        let now = pose(world, known, body);
        let back = place.1.inverse();
        let from = (back * (now.0 - place.0), back * now.1);
        let tool = world.get::<Handheld>(body).is_some_and(|own| own.tool);
        let middle = world.get::<Grasp>(hand).map_or(Vec3::ZERO, |own| own.middle);
        let to = (
            if close && !tool { from.0 } else { middle },
            if tool { Quat::IDENTITY } else { from.1 },
        );
        let own = number(world, Some(hand));
        if let Some(mut held) = world.get_mut::<Handheld>(body) {
            held.hand = own;
        }
        self.held.insert(
            hand,
            Held {
                body,
                from,
                to,
                age: 0.0,
                speed: Vec3::ZERO,
                spin: Vec3::ZERO,
                before: place,
            },
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

use super::Me;
use crate::{Body, Motion, Place, Thing, is_meant};
use thrust_core::math::Vec3;
use thrust_ecs::Entity;

const CLOSEST: f32 = 0.3;
const CALM: f32 = 0.7;

impl Me<'_> {
    fn loose_bodies(&self, but: &str) -> impl Iterator<Item = (u32, Vec3, f32)> {
        let free = |entity: &Entity| {
            let body = self.world.get::<Body>(*entity);
            *entity != self.own
                && body.is_some_and(|body| body.motion == Motion::Free && !body.trigger)
                && (but.is_empty() || !is_meant(self.world, *entity, but))
        };
        let about = |entity: Entity| {
            let id = self.world.get::<Thing>(entity)?.id;
            let place = self.world.get::<Place>(entity)?;
            (id != 0).then_some((id, place.position, place.scale.max_element()))
        };
        self.world.entities().filter(free).filter_map(about)
    }

    pub fn nearest_body(&self, reach: f32, but: &str) -> u32 {
        let own = self.position();
        let near = self.loose_bodies(but).map(|(id, at, _)| (id, at.distance(own)));
        let near = near.filter(|(_, far)| *far < reach);
        near.min_by(|one, two| one.1.total_cmp(&two.1))
            .map_or(0, |(id, _)| id)
    }

    pub fn body_ahead(&self, reach: f32, but: &str) -> u32 {
        let Some((from, way)) = self
            .world
            .get::<Place>(self.own)
            .map(|place| (place.position, place.forward()))
        else {
            return 0;
        };
        let met = self.loose_bodies(but).filter_map(|(id, at, size)| {
            let along = (at - from).dot(way);
            let aside = (at - from - way * along).length();
            let hit = along > CLOSEST && along < reach && aside < size.clamp(0.3, 1.2) * 0.7;
            hit.then_some((id, along))
        });
        met.min_by(|one, two| one.1.total_cmp(&two.1))
            .map_or(0, |(id, _)| id)
    }

    fn body_of(&self, id: u32) -> Option<Entity> {
        let same = |entity: &Entity| {
            self.world
                .get::<Thing>(*entity)
                .is_some_and(|thing| thing.id == id)
        };
        (id != 0).then(|| self.world.entities().find(same)).flatten()
    }

    pub fn body_position(&self, id: u32) -> Option<Vec3> {
        let place = self.world.get::<Place>(self.body_of(id)?)?;
        Some(place.position)
    }

    pub fn pull_body(&mut self, id: u32, to: Vec3, strength: f32) -> bool {
        let Some(at) = self.body_position(id) else {
            return false;
        };
        self.move_body(id, (to - at) * strength, CALM)
    }

    pub fn throw_body(&mut self, id: u32, velocity: Vec3) -> bool {
        self.move_body(id, velocity, 1.0)
    }

    fn move_body(&mut self, id: u32, velocity: Vec3, spin: f32) -> bool {
        let body = self.body_of(id).filter(|_| velocity.is_finite());
        let Some(mut body) = body.and_then(|entity| self.world.get_mut::<Body>(entity)) else {
            return false;
        };
        body.velocity = velocity;
        body.spin *= spin;
        true
    }

    pub fn from_own(&self, spot: Vec3) -> Vec3 {
        let place = self.world.get::<Place>(self.own);
        place.map_or(spot, |place| place.position + place.turn() * spot)
    }

    pub fn into_own(&self, spot: Vec3) -> Vec3 {
        let place = self.world.get::<Place>(self.own);
        place.map_or(spot, |place| place.turn().inverse() * (spot - place.position))
    }
}

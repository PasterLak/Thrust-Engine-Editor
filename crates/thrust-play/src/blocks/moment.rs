use super::Me;
use crate::{Name, Saves};
use thrust_core::math::Vec3;
use thrust_ecs::Entity;

const SLOWEST: f32 = 0.05;
const FASTEST: f32 = 2.0;
const LONGEST: f32 = 10.0;
const MOST: usize = 256;

pub struct Moment {
    pub speed: f32,
    pub shake: f32,
    pub shake_left: f32,
    pub shake_time: f32,
    pub hum: f32,
    pub hum_left: f32,
    pub lag: f64,
}
crate::resource!(Moment {
    speed: 1.0,
    shake: 0.0,
    shake_left: 0.0,
    shake_time: 0.0,
    hum: 0.0,
    hum_left: 0.0,
    lag: 0.0,
});

impl Moment {
    pub fn pace(&self) -> f32 {
        self.speed.clamp(SLOWEST, FASTEST)
    }

    pub fn pass(&mut self, delta: f32) {
        self.shake_left = (self.shake_left - delta).max(0.0);
        self.hum_left = (self.hum_left - delta).max(0.0);
    }

    pub fn swing(&self) -> Vec3 {
        if self.shake_left <= 0.0 || self.shake_time <= 0.0 {
            return Vec3::ZERO;
        }
        let share = (self.shake_left / self.shake_time).min(1.0);
        let at = self.shake_left;
        let wave = |pace: f32, begin: f32| (at * pace + begin).sin();
        let way = Vec3::new(
            wave(61.0, 0.3) + 0.5 * wave(97.0, 1.1),
            wave(71.0, 2.0) + 0.5 * wave(113.0, 0.7),
            0.0,
        );
        way * self.shake * share * share / 1.5
    }

    pub fn humming(&self) -> f32 {
        if self.hum_left > 0.0 { self.hum } else { 0.0 }
    }
}

pub struct Making {
    pub prefabs: Vec<String>,
    pub places: Vec<Vec3>,
}
crate::resource!(Making {
    prefabs: Vec::new(),
    places: Vec::new(),
});

impl Making {
    pub fn take(&mut self) -> Vec<(String, Vec3)> {
        let places = std::mem::take(&mut self.places);
        std::mem::take(&mut self.prefabs)
            .into_iter()
            .zip(places)
            .collect()
    }
}

fn span(seconds: f32) -> f32 {
    if seconds.is_finite() {
        seconds.clamp(0.0, LONGEST)
    } else {
        0.0
    }
}

impl Me<'_> {
    pub fn game_speed(&mut self, percent: f32) {
        if let Some(mut moment) = self.world.resource_mut::<Moment>()
            && percent.is_finite()
        {
            moment.speed = (percent / 100.0).clamp(SLOWEST, FASTEST);
        }
    }

    pub fn shake_camera(&mut self, strength: f32, seconds: f32) {
        if let Some(mut moment) = self.world.resource_mut::<Moment>()
            && strength.is_finite()
        {
            let time = span(seconds);
            (moment.shake, moment.shake_left, moment.shake_time) = (strength.max(0.0), time, time);
        }
    }

    pub fn shake_pad(&mut self, percent: f32, seconds: f32) {
        if let Some(mut moment) = self.world.resource_mut::<Moment>()
            && percent.is_finite()
        {
            (moment.hum, moment.hum_left) = ((percent / 100.0).clamp(0.0, 1.0), span(seconds));
        }
    }

    pub fn make(&mut self, prefab: &str, place: Option<Vec3>) {
        let place = place.unwrap_or_else(|| self.position());
        if let Some(mut making) = self.world.resource_mut::<Making>()
            && making.prefabs.len() < MOST
            && place.is_finite()
        {
            making.prefabs.push(prefab.to_owned());
            making.places.push(place);
        }
    }

    pub fn make_at(&mut self, prefab: &str, x: f32, y: f32, z: f32) {
        self.make(prefab, Some(Vec3::new(x, y, z)));
    }

    pub fn remember_text(&mut self, name: &str, words: &str) {
        if let Some(mut saves) = self.world.resource_mut::<Saves>() {
            saves.remember(name, words);
        }
    }

    pub fn recall_text(&self, name: &str) -> String {
        let saves = self.world.resource::<Saves>();
        let words = saves.and_then(|saves| saves.recall(name).map(str::to_owned));
        words.unwrap_or_default()
    }

    fn struck(&self, reach: f32) -> Option<(Entity, f32)> {
        let sight = self.world.resource::<super::Sight>()?;
        let reach = if reach.is_finite() {
            reach.clamp(0.0, 10_000.0)
        } else {
            10_000.0
        };
        let way = self.ahead().normalize_or_zero() * reach;
        sight.0.meets(self.world, (self.own, self.position()), way)
    }

    pub fn thing_ahead(&self, reach: f32) -> String {
        let name = self
            .struck(reach)
            .and_then(|(entity, _)| self.world.get::<Name>(entity));
        name.map(|name| name.text.clone()).unwrap_or_default()
    }

    pub fn free_ahead(&self, reach: f32) -> f32 {
        self.struck(reach).map_or(reach, |(_, far)| far)
    }
}

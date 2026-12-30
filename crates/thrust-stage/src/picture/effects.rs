use super::Show;
#[cfg(feature = "live")]
use crate::eye::Eye;
use crate::eye::matrix_of;
use crate::finish::linear;
use crate::widgets::above;
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
use thrust_gl::{Burst, Impact, ParticleKind, ParticleRoom, ParticleShape, SceneDesc};
use thrust_play::{Clock, Effect, Grain, Landing};

const KINDS: usize = 32;
const CAPACITY: usize = 32_768;
const SPRING: f32 = 0.45;
const START: f32 = -1.0;
#[cfg(feature = "live")]
const FORGET: f32 = 4000.0;
#[cfg(feature = "live")]
const LONGEST: f32 = 30.0;
#[cfg(feature = "live")]
const SLICES: u32 = 16;

#[derive(Default)]
pub struct Effects {
    slots: Vec<(ParticleKind, u32)>,
    round: u32,
    wanted: bool,
    ready: bool,
    shown: f32,
    edited: bool,
    left: f32,
    #[cfg(feature = "live")]
    rewound: bool,
}

fn kind(effect: &Effect) -> ParticleKind {
    let shape = match effect.grain {
        Grain::Soft => ParticleShape::Soft,
        Grain::Streak => ParticleShape::Streak,
        Grain::Chip => ParticleShape::Chip,
    };
    let impact = match effect.landing {
        Landing::Pass => Impact::Pass,
        Landing::Vanish => Impact::Vanish,
        Landing::Stick => Impact::Stick,
        Landing::Bounce => Impact::Bounce(SPRING),
    };
    ParticleKind {
        shape,
        color: [linear(effect.color), linear(effect.last_color)],
        size: [effect.size.max(0.0), effect.last_size.max(0.0)],
        glow: effect.glow.max(0.0),
        opacity: effect.opacity.clamp(0.0, 1.0),
        gravity: effect.pull,
        drag: effect.drag.max(0.0),
        wind: effect.wind.max(0.0),
        impact,
        stretch: if effect.grain == Grain::Streak {
            effect.streak.max(0.0)
        } else {
            0.0
        },
        spin: if effect.grain == Grain::Chip {
            effect.whirl
        } else {
            0.0
        },
        fade: effect.fading.clamp(0.0, 1.0),
        ..ParticleKind::default()
    }
}

impl Effects {
    pub fn lacks(&self) -> bool {
        self.wanted && !self.ready
    }

    pub fn enter(&mut self, desc: &mut SceneDesc) {
        self.slots.clear();
        self.ready = self.wanted;
        if self.wanted {
            desc.particles = ParticleRoom {
                kinds: vec![ParticleKind::default(); KINDS],
                capacity: CAPACITY,
            };
        }
    }

    fn slot(&mut self, kind: ParticleKind) -> (usize, bool) {
        if let Some(slot) = self.slots.iter().position(|(own, _)| *own == kind) {
            self.slots[slot].1 = self.round;
            return (slot, false);
        }
        if self.slots.len() < KINDS {
            self.slots.push((kind, self.round));
            return (self.slots.len() - 1, true);
        }
        let oldest = self.slots.iter().enumerate().min_by_key(|(_, (_, used))| *used);
        let slot = oldest.map_or(0, |(slot, _)| slot);
        self.slots[slot] = (kind, self.round);
        (slot, true)
    }
}

impl Show {
    pub(super) fn find_effects(&mut self, world: &mut World) -> Result<Vec<Entity>> {
        let mut query = world.query::<(Entity, &Effect), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        self.effects.wanted |= !entities.is_empty();
        Ok(entities)
    }

    pub(super) fn throw(
        &mut self,
        world: &World,
        places: &crate::eye::Known,
        entities: &[Entity],
        delta: f32,
    ) -> Result<()> {
        let clock = world
            .resource::<Clock>()
            .map_or((0, 0.0), |clock| (clock.step, clock.time));
        let editing = clock.0 == 0;
        let now = if editing {
            self.effects.shown.max(0.0) + delta
        } else {
            clock.1
        };
        let from = if delta == 0.0 {
            now
        } else if self.effects.edited == editing {
            self.effects.shown
        } else {
            START
        };
        self.effects.edited = editing;
        self.effects.shown = now;
        self.effects.round = self.effects.round.wrapping_add(1);
        self.effects.left = (self.effects.left - delta).max(0.0);
        self.scatter(world, places, entities, [from, now], editing)?;
        self.previews |= editing && self.effects.left > 0.0;
        Ok(())
    }

    fn scatter(
        &mut self,
        world: &World,
        places: &crate::eye::Known,
        entities: &[Entity],
        [from, now]: [f32; 2],
        editing: bool,
    ) -> Result<()> {
        for entity in entities {
            let chosen = |near| near == *entity || above(world, places, *entity).contains(&near);
            let near = editing && self.near.is_some_and(chosen);
            let Some(effect) = world.get::<Effect>(*entity).filter(|_| !editing || near) else {
                continue;
            };
            self.previews |= editing;
            let count = if editing && effect.rate <= 0.0 {
                let turn = |time: f32| (time / effect.life.max(0.5)).floor();
                if turn(now) > turn(from) { effect.burst } else { 0 }
            } else {
                effect.between(from, now)
            };
            let (slot, fresh) = self.effects.slot(kind(effect));
            if fresh {
                let kind = self.effects.slots[slot].0;
                self.renderer.set_particle_kind(slot, &kind)?;
            }
            if count == 0 {
                continue;
            }
            self.effects.left = self.effects.left.max(effect.life);
            let matrix = matrix_of(world, places, *entity);
            let size = matrix.matrix3.determinant().abs().cbrt();
            let (speed, life) = (effect.speed.max(0.0) * size, effect.life.max(0.01));
            let burst = Burst {
                kind: slot,
                count,
                position: matrix.translation.into(),
                radius: effect.radius.max(0.0) * size,
                direction: matrix.transform_vector3(Vec3::Y).normalize_or(Vec3::Y),
                spread: effect.spread.clamp(0.0, 180.0).to_radians(),
                speed: [effect.slowest, effect.quickest].map(|share| speed * share.max(0.0)),
                life: [life * effect.shortest.clamp(0.0, 1.0), life],
            };
            if self.renderer.burst(&burst).is_err() {
                break;
            }
        }
        Ok(())
    }

    #[cfg(feature = "live")]
    pub fn rewound(&mut self) {
        self.effects.rewound = true;
    }

    #[cfg(feature = "live")]
    pub fn replay_effects(&mut self, world: &mut World, eye: Eye, time: f32) -> Result<()> {
        if !std::mem::take(&mut self.effects.rewound) || !self.effects.ready {
            return Ok(());
        }
        self.effects.left = 0.0;
        self.render(world, eye, time, FORGET)?;
        let entities = self.find_effects(world)?;
        let clock = world.resource::<Clock>();
        let Some(now) = clock.filter(|clock| clock.step > 0).map(|clock| clock.time) else {
            return Ok(());
        };
        let lives = entities.iter().filter_map(|own| world.get::<Effect>(*own));
        let longest = lives.map(|own| own.life).fold(0.0, f32::max).min(LONGEST);
        if longest <= 0.0 {
            return Ok(());
        }
        let begin = (now - longest).max(0.0);
        let slice = (now - begin) / SLICES as f32;
        let places = crate::eye::places(world)?;
        let mut from = if begin > 0.0 { begin } else { START };
        for number in 1..=SLICES {
            let to = begin + slice * number as f32;
            self.effects.round = self.effects.round.wrapping_add(1);
            self.scatter(world, &places, &entities, [from, to], false)?;
            self.render(world, eye, time, slice)?;
            from = to;
        }
        Ok(())
    }
}

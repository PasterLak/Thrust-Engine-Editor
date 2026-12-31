use crate::eye::Known;
use crate::flat::{Flat, Frame};
use crate::session::Session;
use crate::widgets::{all, usable};
use thrust_core::Result;
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::{Binds, Controls, Does, KEYS, PADS, Place, Thing, Thumb};

const MOUSE: &str = "Left Mouse";
const LOOKING: f32 = 1320.0;
const CENTER: f32 = 0.12;
const FAR: f32 = 1.4;
const REST: f32 = 0.15;
const NOWHERE: [f32; 2] = [-1.0; 2];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Finger {
    pub id: u64,
    pub at: [f32; 2],
    pub ended: bool,
}

#[derive(Default)]
pub struct Input {
    pub down: Vec<&'static str>,
    pub stick: [f32; 4],
    pub look: [f32; 2],
    pub cursor: [f32; 2],
}

struct Hold {
    id: u64,
    thumb: Option<Entity>,
    at: [f32; 2],
}

#[derive(Default)]
pub(crate) struct Thumbs {
    pub phone: bool,
    used: bool,
    holds: Vec<Hold>,
    cursor: Option<[f32; 2]>,
    rest: f32,
    pressed: bool,
    mouse: Option<Entity>,
}

pub(crate) fn known(name: &str) -> Option<&'static str> {
    let mut keys = KEYS.iter().chain(&PADS);
    keys.find(|key| key.eq_ignore_ascii_case(name.trim())).copied()
}

fn key_of(world: &World, name: &str) -> Option<&'static str> {
    let of_action = || {
        let binds = world.resource::<Binds>()?;
        let mut own = binds.list.iter();
        let bind = own.find(|bind| bind.name.eq_ignore_ascii_case(name.trim()))?;
        let keys = || bind.keys.iter().filter_map(|key| known(key));
        keys()
            .find(|key| !key.ends_with("Mouse"))
            .or_else(|| keys().next())
    };
    of_action().or_else(|| known(name))
}

fn leaned(way: Vec2) -> Vec2 {
    let far = way.length();
    if far < CENTER {
        return Vec2::ZERO;
    }
    way / far * ((far - CENTER) / (1.0 - CENTER)).min(1.0)
}

pub(crate) fn hidden(world: &mut World, open: bool) -> Result<Vec<Entity>> {
    let fingers = world.resource::<Controls>().is_some_and(|own| own.fingers);
    let thumbs = all::<Thumb>(world)?;
    let shown = |own: &Entity| {
        let always = world.get::<Thumb>(*own).is_some_and(|thumb| thumb.always);
        !open && (fingers || always)
    };
    Ok(thumbs.into_iter().filter(|own| !shown(own)).collect())
}

pub(crate) fn squeeze(world: &World, entity: Entity) -> f32 {
    let pressed = |thumb: &&Thumb| thumb.down && thumb.does == Does::Key;
    world.get::<Thumb>(entity).filter(pressed).map_or(1.0, |_| 0.92)
}

pub(crate) fn pushed(world: &World, places: &Known, entity: Entity) -> Vec3 {
    let parent = world.get::<Thing>(entity).map_or(0, |thing| thing.parent);
    let Some(stick) = places.get(&parent).copied().filter(|_| parent != 0) else {
        return Vec3::ZERO;
    };
    let way = world
        .get::<Thumb>(stick)
        .filter(|thumb| thumb.does == Does::Stick);
    let size = world.get::<Place>(stick).map_or(Vec3::ONE, |place| place.scale);
    way.map_or(Vec3::ZERO, |thumb| {
        (thumb.way * size.truncate() * 0.5).extend(0.0)
    })
}

impl Session {
    pub fn on_phone(&mut self) {
        self.thumbs.phone = true;
    }

    pub fn finger(
        &mut self,
        (flat, frame): (&Flat, &Frame),
        fingers: &[Finger],
        (size, delta): ([u32; 2], f32),
        input: &mut Input,
    ) -> Result<()> {
        let mut own = std::mem::take(&mut self.thumbs);
        let mouse = input.down.contains(&MOUSE);
        let other = input.down.iter().any(|key| *key != MOUSE);
        let moved = input.look != [0.0; 2] || input.stick != [0.0; 4];
        if !fingers.is_empty() {
            own.used = true;
        } else if mouse || other || moved {
            own.used = false;
        }
        let touching = own.used || own.phone;
        if let Some(mut controls) = self.world.resource_mut::<Controls>() {
            controls.fingers = touching;
        }
        for entity in all::<Thumb>(&mut self.world)? {
            if let Some(mut thumb) = self.world.get_mut::<Thumb>(entity) {
                if !fingers.is_empty() && thumb.does == Does::Look {
                    input.look = [0.0; 2];
                }
                (thumb.down, thumb.way) = (false, Vec2::ZERO);
            }
        }
        let world = &self.world;
        let under = |at: [f32; 2]| {
            let fits = |entity| world.get::<Thumb>(entity).is_some() || usable(world, entity);
            let found = flat.pick(frame.point(at).extend(1.0), Vec3::NEG_Z, fits);
            found
                .map(|(entity, _)| entity)
                .filter(|entity| world.get::<Thumb>(*entity).is_some())
        };
        own.holds
            .retain(|hold| fingers.iter().any(|finger| finger.id == hold.id));
        for finger in fingers {
            if !own.holds.iter().any(|hold| hold.id == finger.id) {
                own.holds.push(Hold {
                    id: finger.id,
                    thumb: under(finger.at),
                    at: finger.at,
                });
            }
        }
        let fresh = mouse && !std::mem::replace(&mut own.pressed, mouse);
        if !mouse || touching {
            own.mouse = None;
        } else if fresh {
            own.mouse = under(input.cursor);
        }
        let mut pointer = None;
        for hold in &mut own.holds {
            let Some(finger) = fingers.iter().find(|finger| finger.id == hold.id) else {
                continue;
            };
            let way = Vec2::from(finger.at) - Vec2::from(std::mem::replace(&mut hold.at, finger.at));
            match hold.thumb {
                Some(thumb) => self.push(thumb, (flat, frame), (finger.at, way), size, input),
                None => pointer = pointer.or(Some(finger.at)),
            }
        }
        if let Some(thumb) = own.mouse {
            self.push(thumb, (flat, frame), (input.cursor, Vec2::ZERO), size, input);
            input.down.retain(|key| *key != MOUSE);
        }
        if touching {
            input.down.retain(|key| *key != MOUSE);
            own.rest -= delta;
            if pointer.is_some() {
                input.down.push(MOUSE);
                (own.cursor, own.rest) = (pointer, REST);
            }
            let near = own.cursor.filter(|_| own.rest > 0.0);
            input.cursor = near.unwrap_or(NOWHERE);
        }
        self.thumbs = own;
        Ok(())
    }

    fn push(
        &mut self,
        entity: Entity,
        (flat, frame): (&Flat, &Frame),
        (at, moved): ([f32; 2], Vec2),
        size: [u32; 2],
        input: &mut Input,
    ) {
        let spot = flat.spots(frame.point(at)).find(|spot| spot.entity == entity);
        let Some((does, name, speed)) = self
            .world
            .get::<Thumb>(entity)
            .map(|thumb| (thumb.does, thumb.key.clone(), thumb.speed))
        else {
            return;
        };
        let key = key_of(&self.world, &name);
        let mut way = Vec2::ZERO;
        match does {
            Does::Key => input.down.extend(key),
            Does::Stick => {
                let away = spot.map_or(Vec2::ZERO, |spot| Vec2::new(spot.share, spot.rise) * 2.0 - 1.0);
                way = away.clamp_length_max(1.0);
                let walk = leaned(away);
                (input.stick[0], input.stick[1]) = (walk.x, walk.y);
                input.down.extend(key.filter(|_| away.length() > FAR));
            }
            Does::Look => {
                let size = Vec2::new(size[0] as f32, size[1] as f32);
                way = moved * size / size.min_element().max(1.0) * LOOKING * speed;
                input.look[0] += way.x;
                input.look[1] += way.y;
            }
        }
        if let Some(mut thumb) = self.world.get_mut::<Thumb>(entity) {
            (thumb.down, thumb.way) = (true, way);
        }
    }
}

#[cfg(test)]
#[cfg(feature = "live")]
mod tests;

use crate::physics::{Near, Physics};
use crate::session::STEP;
use std::collections::HashMap;
use thrust_character::{
    Around, Bone, Character, Contact, Input, Mannequin, Memory, Place as Joint, Settings,
};
use thrust_core::Result;
use thrust_core::math::{Affine3A, Vec2, Vec3, vec2, vec3};
use thrust_ecs::{Entity, World};
use thrust_physics::Doll;
use thrust_play::{Body, Button, Camera, Controls, Person, Place, Sound, Thing, Walker};
use thrust_reflect::Reflect;

const LEAST_LYING: f32 = 0.6;
const LONGEST_LYING: f32 = 8.0;
const LIMP: f32 = 0.7;
const STRENGTH: f32 = 200.0;
const QUIET: f32 = 0.35;
const LOW: f32 = 0.05;
const HIPS: usize = 0;

#[derive(Default)]
struct Fall {
    lying: f32,
    limp: bool,
    bones: Vec<f32>,
}
thrust_reflect::reflect!(struct Fall { lying, limp, bones });

#[derive(Clone, PartialEq)]
struct Seen {
    position: Vec3,
    turn: f32,
    memory: Vec<u8>,
}

struct One {
    character: Character,
    doll: Option<Doll>,
    joints: Vec<Joint>,
    lying: f32,
    grounded: bool,
    seen: Option<Seen>,
}

#[derive(Default)]
pub struct People {
    mannequin: Option<Mannequin>,
    bones: Vec<Bone>,
    crowd: HashMap<Entity, One>,
}

fn settings(person: &Person) -> Settings {
    let usual = Settings::default();
    Settings {
        walk: person.walk.max(0.0),
        run: person.run.max(0.0),
        jump: person.jump.max(0.0),
        gravity: person.gravity.max(0.0),
        distance: person.distance.max(0.0),
        pivot: vec3(-person.shoulder, usual.pivot.y, usual.pivot.z),
        hard_landing: person.hard_landing,
        ..usual
    }
}

fn input(person: &Person, controls: Option<&Controls>) -> Input {
    let Some(controls) = controls.filter(|_| person.keys) else {
        return Input {
            walk: vec2(person.way.x, -person.way.z).clamp_length_max(1.0),
            look: person.view * std::f32::consts::PI / 180.0,
            run: person.hurry,
            jump: person.leap,
        };
    };
    let way = controls.walk();
    Input {
        walk: vec2(way.x, -way.z),
        look: controls.look * -person.sense.to_radians(),
        run: controls.held(Button::Run),
        jump: controls.pressed(Button::Jump),
    }
}

impl Seen {
    fn of(place: &Place, person: &Person) -> Self {
        Self {
            position: place.position,
            turn: place.rotation.y,
            memory: person.memory.clone(),
        }
    }
}

impl One {
    fn new(mannequin: &Mannequin, person: &Person) -> Result<Self> {
        let character = Character::new(mannequin, settings(person))?;
        Ok(Self {
            joints: character.places()[0].to_vec(),
            character,
            doll: None,
            lying: 0.0,
            grounded: true,
            seen: None,
        })
    }

    fn agree(&mut self, place: &Place, person: &Person, physics: &mut Physics, bones: &[Bone]) {
        self.character.settings = settings(person);
        let now = Seen::of(place, person);
        let known = self.seen.as_ref();
        let same = known.is_some_and(|seen| seen.memory == now.memory);
        if !same {
            let mut rest = person.memory.as_slice();
            let kept = Memory::decode(&mut rest).ok();
            let fresh = kept.is_none();
            self.character.restore(kept.unwrap_or_else(|| Memory {
                distance: person.distance,
                look: vec2(0.0, -0.16),
                pivot: place.position,
                ..Memory::default()
            }));
            let fall = Fall::decode(&mut rest)
                .ok()
                .filter(|_| self.character.memory.down);
            self.character.memory.down = fall.is_some();
            if let Some(fall) = fall {
                let doll = self.doll.get_or_insert_with(|| physics.doll(bones));
                physics.lay(doll, &fall.bones, fall.limp, &mut self.joints);
                self.lying = fall.lying;
            } else if let Some(doll) = self.doll.as_mut().filter(|doll| doll.is_awake()) {
                physics.stow(doll);
            }
            self.grounded = self.character.memory.flight <= 0.0;
            if fresh {
                self.character.memory.look.x = (now.turn + 180.0).to_radians();
            }
        }
        let wanted = now.turn + 180.0;
        let off = (wanted - self.character.memory.yaw.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
        if off.abs() > 0.01 {
            self.character.memory.yaw = wanted.to_radians();
        }
    }

    fn remember(&mut self, place: &mut Place, person: &mut Person) {
        place.rotation = Vec3::Y * (self.character.memory.yaw.to_degrees().rem_euclid(360.0) - 180.0);
        person.fallen = self.character.memory.down;
        person.memory.clear();
        self.character.memory.encode(&mut person.memory);
        self.seen = Some(Seen::of(place, person));
    }

    fn still(&mut self, place: &Place, person: &Person, physics: &mut Physics, bones: &[Bone]) {
        self.agree(place, person, physics, bones);
        let kept = self.character.memory.clone();
        if kept.down {
            let mut around = Around {
                ground: &mut |_| None,
                free_way: &mut |_, _| 1.0,
            };
            self.character
                .lie(&Input::default(), &self.joints, 0.0, &mut around);
        } else {
            let contact = Contact {
                feet: place.position,
                velocity: kept.velocity,
                grounded: kept.flight <= 0.0,
            };
            let mut around = Around {
                ground: &mut |_| None,
                free_way: &mut |_, _| 1.0,
            };
            self.character
                .step(&Input::default(), &contact, 0.0, &mut around, |_| {});
            self.character.restore(kept);
        }
        self.seen = Some(Seen::of(place, person));
    }
}

impl People {
    pub fn clear(&mut self) {
        self.crowd.clear();
    }

    fn meet(&mut self, world: &mut World, physics: &mut Physics) -> Result<Vec<Entity>> {
        let mut query = world.query::<(Entity, &Person, &Place), ()>()?;
        let found = query.on(world)?;
        let found: Vec<_> = found.iter().map(|(entity, ..)| entity).collect();
        if found.is_empty() && self.crowd.is_empty() {
            return Ok(found);
        }
        let gone: Vec<_> = self
            .crowd
            .extract_if(|entity, _| !found.contains(entity))
            .filter_map(|(_, one)| one.doll)
            .collect();
        gone.iter().for_each(|doll| physics.forget(doll));
        let mannequin = self.mannequin.get_or_insert_with(Mannequin::without_meshes);
        if self.bones.is_empty() {
            self.bones = mannequin.bones();
        }
        for entity in &found {
            if !self.crowd.contains_key(entity)
                && let Some(person) = world.get::<Person>(*entity)
            {
                self.crowd.insert(*entity, One::new(mannequin, person)?);
            }
        }
        Ok(found)
    }

    pub fn settle(&mut self, world: &mut World, physics: &mut Physics) -> Result<()> {
        for entity in self.meet(world, &mut *physics)? {
            let parts = world.get::<Place>(entity).zip(world.get::<Person>(entity));
            if let Some((place, person)) = parts
                && let Some(one) = self.crowd.get_mut(&entity)
                && one.seen.as_ref() != Some(&Seen::of(place, person))
            {
                one.still(place, person, physics, &self.bones);
            }
        }
        Ok(())
    }

    pub fn list(&self) -> impl Iterator<Item = (Entity, Affine3A, &[Affine3A])> {
        self.crowd
            .iter()
            .map(|(entity, one)| (*entity, one.character.place(), one.character.matrices()))
    }

    pub fn step(&mut self, world: &mut World, physics: &mut Physics) -> Result<()> {
        let mut eye = None;
        for entity in self.meet(world, &mut *physics)? {
            let Some(one) = self.crowd.get_mut(&entity) else {
                continue;
            };
            let parts = world.get::<Place>(entity).zip(world.get::<Person>(entity));
            let Some((place, person)) = parts else {
                continue;
            };
            one.agree(place, person, physics, &self.bones);
            let feet = place.position;
            let (knock, lie, films) = (person.knock, person.lie, person.camera);
            let input = match world.get::<Walker>(entity).filter(|_| !person.keys) {
                Some(walker) => Input::toward(walker.wish, one.character.memory.look.x, &settings(person)),
                None => input(person, world.resource::<Controls>()),
            };
            let velocity = world.get::<Body>(entity).map_or(Vec3::ZERO, |body| body.velocity);
            let was_down = one.character.memory.down;
            let (outcome, steps, wanted, feet) = if was_down {
                lie_down(one, physics, entity, &input, lie, feet)
            } else {
                let doll = one.doll.take();
                let moved = walk(one, &physics.near(entity, doll.as_ref()), &input, feet, velocity);
                one.doll = doll;
                moved
            };
            if !was_down && (outcome.falls || knock != Vec3::ZERO) {
                let doll = one.doll.get_or_insert_with(|| physics.doll(&self.bones));
                let [now, before] = one.character.places();
                physics.throw(doll, [now, before], knock);
                one.character.fall();
                one.lying = 0.0;
            }
            if let Some(mut body) = world.get_mut::<Body>(entity) {
                body.velocity = wanted;
                body.grounded = one.grounded;
            }
            if let Some(mut sound) = world.get_mut::<Sound>(entity).filter(|_| steps) {
                sound.start();
            }
            let mut place = world
                .get::<Place>(entity)
                .map(|place| Place { ..*place })
                .unwrap_or_default();
            place.position = feet;
            if let Some(mut person) = world.get_mut::<Person>(entity) {
                person.knock = Vec3::ZERO;
                (person.way, person.view) = (Vec3::ZERO, Vec2::ZERO);
                (person.hurry, person.leap) = (false, false);
                one.remember(&mut place, &mut person);
            }
            if let Some(mut own) = world.get_mut::<Place>(entity) {
                *own = place;
            }
            if films {
                eye = Some((outcome.eye, outcome.forward));
            }
        }
        match eye {
            Some(eye) => film(world, eye),
            None => Ok(()),
        }
    }

    pub fn after(&mut self, world: &mut World, physics: &Physics) {
        for (entity, one) in &mut self.crowd {
            if let Some((seen, place)) = one.seen.as_mut().zip(world.get::<Place>(*entity)) {
                (seen.position, seen.turn) = (place.position, place.rotation.y);
            }
            let doll = one.doll.as_ref().filter(|_| one.character.memory.down);
            if let Some(((doll, seen), mut person)) =
                doll.zip(one.seen.as_mut()).zip(world.get_mut::<Person>(*entity))
            {
                let fall = Fall {
                    lying: one.lying,
                    limp: doll.is_limp(),
                    bones: physics.states(doll),
                };
                fall.encode(&mut person.memory);
                seen.memory.clone_from(&person.memory);
            }
        }
    }
}

type Moved = (thrust_character::Outcome, bool, Vec3, Vec3);

fn walk(one: &mut One, near: &Near<'_>, input: &Input, feet: Vec3, velocity: Vec3) -> Moved {
    let memory = &one.character.memory;
    let below = near.floor(feet);
    let reach = if one.grounded {
        0.3
    } else {
        LOW + (-memory.velocity.y * STEP).max(0.0)
    };
    let stands = below.filter(|floor| memory.velocity.y < 0.5 && feet.y - floor.height <= reach);
    let carried = stands.map_or(Vec3::ZERO, |floor| floor.velocity);
    let first = near.is_new() && one.grounded;
    one.grounded = stands.is_some() || first;
    let contact = Contact {
        feet,
        velocity: velocity - carried,
        grounded: one.grounded,
    };
    let mut steps = false;
    let mut around = Around {
        ground: &mut |place| near.ground(place),
        free_way: &mut |from, to| near.free_way(from, to),
    };
    let outcome = one
        .character
        .step(input, &contact, STEP, &mut around, |_| steps = true);
    let mut wanted = outcome.velocity + carried;
    if outcome.jumped {
        one.grounded = false;
    } else if let Some(floor) = stands {
        wanted.y = carried.y + ((floor.height - feet.y) / STEP * 0.3).clamp(-6.0, 6.0);
    } else if first {
        wanted.y = 0.0;
    }
    (outcome, steps || outcome.landed.is_some(), wanted, feet)
}

fn lie_down(
    one: &mut One,
    physics: &mut Physics,
    entity: Entity,
    input: &Input,
    lie: f32,
    feet: Vec3,
) -> Moved {
    one.lying += STEP;
    let limp = (1.0 - one.lying / LIMP).max(0.0) * STRENGTH;
    let mut speed = 0.0;
    if let Some(doll) = &mut one.doll {
        speed = physics.settle(doll, one.character.turns(), limp, &mut one.joints);
    }
    let near = physics.near(entity, one.doll.as_ref());
    let mut around = Around {
        ground: &mut |place| near.ground(place),
        free_way: &mut |from, to| near.free_way(from, to),
    };
    let outcome = one.character.lie(input, &one.joints, STEP, &mut around);
    let hips = one.joints[HIPS].1;
    let floor = near.floor(hips - Vec3::Y * 0.3);
    let feet = floor.map_or(vec3(hips.x, feet.y.min(hips.y), hips.z), |floor| {
        vec3(hips.x, floor.height, hips.z)
    });
    let rested = one.lying > lie.max(LEAST_LYING) && speed < QUIET && floor.is_some();
    if rested || one.lying > LONGEST_LYING {
        one.character.rise(feet);
        one.grounded = true;
        if let Some(doll) = &mut one.doll {
            physics.stow(doll);
        }
    }
    (outcome, false, Vec3::ZERO, feet)
}

fn film(world: &mut World, (from, forward): (Vec3, Vec3)) -> Result<()> {
    let mut query = world.query::<(Entity, &Camera, Option<&Thing>), ()>()?;
    let found = query.on(world)?;
    let own = found
        .iter()
        .find(|(_, camera, thing)| camera.active && thing.is_none_or(|thing| thing.parent == 0))
        .map(|(entity, ..)| entity);
    if let Some(mut place) = own.and_then(|own| world.get_mut::<Place>(own)) {
        place.position = from;
        let flat = Vec2::new(forward.x, forward.z).length();
        place.rotation = vec3(
            forward.y.atan2(flat).to_degrees(),
            (-forward.x).atan2(-forward.z).to_degrees(),
            0.0,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests;

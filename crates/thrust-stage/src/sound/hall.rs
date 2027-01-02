use super::Ear;
use super::tape::Tape;
use std::collections::HashMap;
use std::time::Instant;
use thrust_audio::{Hit, Limits, Listener, Material, Mixer, Sound, SoundId, Space, Stream, Walls};
use thrust_core::math::{Mat3, Quat, Vec3};
use thrust_ecs::Entity;
use thrust_play::WallStuff;

const LIMITS: Limits = Limits {
    sounds: 128,
    voices: 48,
    rays: 48,
};
const CLOSEST: f32 = 0.1;
const FARTHEST: f32 = 1e5;
const BODY: f32 = 0.3;
const LONGEST: f32 = 0.1;
const SHORTEST: f32 = 0.001;

struct Strip(Tape);

impl Stream for Strip {
    fn fill(&mut self, samples: &mut [f32], rate: f32) -> bool {
        for sample in samples {
            let [left, right] = self.0.sample(1.0, rate);
            *sample = (left + right) * 0.5;
        }
        !self.0.ended
    }
}

pub struct Heard {
    pub place: Vec3,
    pub level: f32,
    pub pace: f32,
}

pub struct Hall {
    space: Space,
    known: HashMap<Entity, SoundId>,
    last: Instant,
}

pub fn material(wall: WallStuff) -> Option<Material> {
    Some(match wall {
        WallStuff::Nothing => return None,
        WallStuff::Stone => Material::STONE,
        WallStuff::Brick => Material::BRICK,
        WallStuff::Plaster => Material::PLASTER,
        WallStuff::Wood => Material::WOOD,
        WallStuff::Glass => Material::GLASS,
        WallStuff::Cloth => Material::CLOTH,
    })
}

fn sound(heard: &Heard, ear: Vec3) -> Sound {
    Sound {
        position: heard.place,
        loudness: heard.level,
        near: heard.place.distance(ear).max(CLOSEST),
        reach: FARTHEST,
        size: BODY,
        pace: heard.pace,
        looped: false,
        travels: false,
        doppler: false,
        group: 0,
    }
}

impl Hall {
    pub fn new() -> (Self, Mixer) {
        let (space, mixer) = Space::new(LIMITS);
        let hall = Self {
            space,
            known: HashMap::new(),
            last: Instant::now(),
        };
        (hall, mixer)
    }

    pub fn start(&mut self, owner: Entity, tape: Tape, heard: &Heard, ear: &Ear) {
        self.stop(owner);
        let sound = sound(heard, ear.from);
        if let Some(id) = self.space.stream(Box::new(Strip(tape)), sound) {
            self.known.insert(owner, id);
        }
    }

    pub fn tune(&mut self, owner: Entity, heard: &Heard, ear: &Ear) {
        let id = self.known.get(&owner);
        if let Some(own) = id.and_then(|id| self.space.sound_mut(*id)) {
            *own = sound(heard, ear.from);
        }
    }

    pub fn stop(&mut self, owner: Entity) {
        if let Some(id) = self.known.remove(&owner) {
            self.space.stop(id);
        }
    }

    pub fn update(&mut self, ear: &Ear, walls: &impl Walls) {
        let passed = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        let back = -ear.forward.normalize_or(Vec3::NEG_Z);
        let up = back.cross(ear.right).normalize_or(Vec3::Y);
        self.space.listener = Listener {
            position: ear.from,
            turn: Quat::from_mat3(&Mat3::from_cols(up.cross(back), up, back)),
        };
        self.space.update(passed.clamp(SHORTEST, LONGEST), walls);
    }

    pub fn quiet(&mut self) {
        for (_, id) in self.known.drain() {
            self.space.stop(id);
        }
        self.space.update(SHORTEST, &());
    }
}

pub struct Around<'a> {
    pub physics: &'a crate::physics::Physics,
    pub material: Option<Material>,
}

impl Walls for Around<'_> {
    fn ray(&self, from: Vec3, way: Vec3, limit: f32) -> Option<Hit> {
        let material = self.material?;
        let distance = self.physics.echo(from, way, limit)?;
        Some(Hit { distance, material })
    }
}

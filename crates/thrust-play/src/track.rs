mod line;

use crate::{Place, Radio, described, part};
use thrust_core::Result;
use thrust_core::math::{EulerRot, Quat, Vec3};
use thrust_ecs::{Entity, World};
use thrust_reflect::{Registry, reflect};

pub use line::{Cue, Curve, HAND, Line, Mark, shaped};
use line::{Touch, around};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Repeat {
    Once,
    Loop,
    Mirror,
}
reflect!(
    enum Repeat {
        Once,
        Loop,
        Mirror,
    }
);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame {
    pub at: f32,
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
    pub curve: Curve,
    pub hand: [f32; 4],
}
described!(Frame {
    at: 0.0,
    position: Vec3::ZERO,
    rotation: Vec3::ZERO,
    scale: Vec3::ONE,
    curve: Curve::Usual,
    hand: HAND
});

pub struct Track {
    pub playing: bool,
    pub repeat: Repeat,
    pub pace: f32,
    pub ease: bool,
    pub at: f32,
    pub frames: Vec<Frame>,
    pub lines: Vec<Line>,
    pub cues: Vec<Cue>,
    pub home: Vec<Vec3>,
}
part!(Track {
    playing: true,
    repeat: Repeat::Loop,
    pace: 1.0,
    ease: true,
    at: 0.0,
    frames: Vec::new(),
    lines: Vec::new(),
    cues: Vec::new(),
    home: Vec::new(),
});

fn turn_of(rotation: Vec3) -> Quat {
    let [x, y, z] = rotation.to_array().map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

impl Frame {
    pub fn on(&self, home: &Place) -> Place {
        let turn = home.turn();
        let mut place = Place {
            position: home.position + turn * self.position,
            rotation: home.rotation,
            scale: home.scale * self.scale,
        };
        if self.rotation != Vec3::ZERO {
            place.set_turn(turn * turn_of(self.rotation));
        }
        place
    }
}

impl Track {
    pub fn start(&mut self) {
        self.playing = true;
        self.at = 0.0;
    }

    pub fn start_here(&mut self) {
        self.home.clear();
        self.start();
    }

    pub fn times(&self) -> impl Iterator<Item = f32> {
        let marks = self.lines.iter().flat_map(|line| &line.marks);
        let frames = self.frames.iter().map(|frame| frame.at);
        let cues = self.cues.iter().map(|cue| cue.at);
        frames.chain(marks.map(|mark| mark.at)).chain(cues)
    }

    pub fn is_empty(&self) -> bool {
        self.times().next().is_none()
    }

    pub fn length(&self) -> f32 {
        self.times().fold(0.0, f32::max)
    }

    pub fn frame(&self, at: f32) -> Option<Frame> {
        let (from, to) = match around(&self.frames, |frame| frame.at, at) {
            (Some(from), Some(to)) => (from, to),
            (before, after) => return before.or(after).copied(),
        };
        let part = from
            .curve
            .along((at - from.at) / (to.at - from.at), self.ease, from.hand);
        Some(Frame {
            at,
            position: from.position.lerp(to.position, part),
            rotation: from.rotation.lerp(to.rotation, part),
            scale: from.scale.lerp(to.scale, part),
            curve: from.curve,
            hand: from.hand,
        })
    }

    pub fn passes(&self, from: f32, step: f32, at: f32) -> bool {
        let (length, to) = (self.length(), from + step);
        let (period, times) = match self.repeat {
            _ if length < 1e-3 => return from == 0.0,
            Repeat::Mirror => (length * 2.0, [at, length * 2.0 - at]),
            _ => (length, [at, at]),
        };
        times.into_iter().any(|time| {
            if to < period {
                return from <= time && time < to;
            }
            (from <= time && time <= period) || (self.repeat != Repeat::Once && time < to - period)
        })
    }

    pub fn advance(&mut self, delta: f32) -> Option<Frame> {
        let length = self.length();
        let mut next = self.at + delta * self.pace.max(0.0);
        match self.repeat {
            Repeat::Once => {
                if next >= length {
                    next = length;
                    self.playing = false;
                }
            }
            Repeat::Loop => next %= length.max(1e-3),
            Repeat::Mirror => next %= (length * 2.0).max(1e-3),
        }
        self.at = next;
        self.frame(self.folded(next))
    }

    pub fn folded(&self, time: f32) -> f32 {
        let length = self.length().max(1e-3);
        match self.repeat {
            _ if time <= length => time,
            Repeat::Once => length,
            Repeat::Loop => time % length,
            Repeat::Mirror => {
                let part = time % (length * 2.0);
                part.min(length * 2.0 - part)
            }
        }
    }
}

pub fn play_tracks(world: &mut World, registry: &Registry, delta: f32) -> Result<()> {
    let (mut touches, mut said) = (Vec::new(), Vec::new());
    let mut query =
        world.query::<(Entity, &mut Track, Option<&mut Place>), thrust_ecs::Without<crate::Elsewhere>>()?;
    for (entity, track, place) in query.on(world)?.iter_mut() {
        if !track.playing || track.is_empty() {
            continue;
        }
        let (from, step) = (track.at, delta * track.pace.max(0.0));
        let frame = track.advance(delta);
        let at = track.folded(track.at);
        for line in &track.lines {
            if let Some(values) = line.value(at, track.ease) {
                touches.push(Touch {
                    entity,
                    part: line.part.clone(),
                    field: line.field.clone(),
                    values,
                    passed: line.marks.iter().any(|mark| track.passes(from, step, mark.at)),
                });
            }
        }
        let cues = track.cues.iter().filter(|cue| track.passes(from, step, cue.at));
        said.extend(cues.map(|cue| cue.say.clone()));
        let (Some(place), Some(frame)) = (place, frame) else {
            continue;
        };
        let home = match track.home[..] {
            [position, rotation, scale] => Place {
                position,
                rotation,
                scale,
            },
            _ => {
                track.home = vec![place.position, place.rotation, place.scale];
                Place {
                    position: place.position,
                    rotation: place.rotation,
                    scale: place.scale,
                }
            }
        };
        *place = frame.on(&home);
    }
    for touch in touches {
        touch.apply(world, registry)?;
    }
    if let Some(mut radio) = world.resource_mut::<Radio>().filter(|_| !said.is_empty()) {
        said.iter().for_each(|message| radio.send(message));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(repeat: Repeat) -> Track {
        let frame = |at: f32, x: f32| Frame {
            at,
            position: Vec3::X * x,
            ..Frame::default()
        };
        Track {
            repeat,
            ease: false,
            frames: vec![frame(2.0, 4.0), frame(0.0, 0.0), frame(1.0, 1.0)],
            ..Track::default()
        }
    }

    #[test]
    fn keys_blend_in_the_order_of_their_time() {
        let track = track(Repeat::Once);
        let x = |at: f32| track.frame(at).unwrap().position.x;
        assert_eq!(
            [x(-1.0), x(0.5), x(1.0), x(1.5), x(9.0)],
            [0.0, 0.5, 1.0, 2.5, 4.0]
        );
        assert!(Track::default().frame(0.0).is_none());
    }

    #[test]
    fn a_track_ends_starts_over_or_goes_back() {
        let mut once = track(Repeat::Once);
        assert_eq!(once.advance(5.0).unwrap().position.x, 4.0);
        assert!(!once.playing);
        assert_eq!(track(Repeat::Loop).advance(2.5).unwrap().position.x, 0.5);
        assert_eq!(track(Repeat::Mirror).advance(3.0).unwrap().position.x, 1.0);
    }

    #[test]
    fn keys_are_offsets_from_the_place_of_the_thing() {
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        let home = Place {
            position: Vec3::new(10.0, 0.0, 0.0),
            rotation: Vec3::new(0.0, 90.0, 0.0),
            scale: Vec3::splat(2.0),
        };
        let entity = world.spawn((home, track(Repeat::Once))).unwrap();
        for _ in 0..3 {
            play_tracks(&mut world, &Registry::default(), 1.0).unwrap();
        }
        let place = world.get::<Place>(entity).unwrap();
        assert!((place.position - Vec3::new(10.0, 0.0, -4.0)).length() < 1e-4);
        assert_eq!(place.scale, Vec3::splat(2.0));
    }

    #[test]
    fn a_time_is_passed_once_in_every_round() {
        let count = |repeat: Repeat, at: f32, steps: u32| {
            let mut track = track(repeat);
            let mut passed = 0;
            for _ in 0..steps {
                if track.playing {
                    let from = track.at;
                    track.advance(0.25);
                    passed += u32::from(track.passes(from, 0.25, at));
                }
            }
            passed
        };
        assert_eq!([0.0, 0.9, 2.0].map(|at| count(Repeat::Once, at, 40)), [1, 1, 1]);
        assert_eq!([0.0, 0.9, 2.0].map(|at| count(Repeat::Loop, at, 16)), [2, 2, 2]);
        assert_eq!([0.9, 2.0].map(|at| count(Repeat::Mirror, at, 16)), [2, 1]);
    }

    #[test]
    fn lines_change_other_parts_and_the_world_and_cues_are_heard() {
        let mut registry = Registry::default();
        crate::engine_types(&mut registry);
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        crate::begin(&mut world).unwrap();
        let line = |part: &str, field: &str, values: [&[f32]; 2]| Line {
            part: part.into(),
            field: field.into(),
            marks: [0.0, 1.0]
                .into_iter()
                .zip(values)
                .map(|(at, value)| Mark {
                    at,
                    value: value.to_vec(),
                    curve: Curve::Straight,
                    hand: HAND,
                })
                .collect(),
        };
        let track = Track {
            repeat: Repeat::Once,
            lines: vec![
                line("Lamp", "color", [&[0.0, 0.0, 0.0], &[1.0, 0.5, 0.0]]),
                line("Weather", "hour", [&[6.0], &[18.0]]),
                line("Track", "ease", [&[1.0], &[0.0]]),
                line("Gone", "field", [&[1.0], &[0.0]]),
            ],
            cues: vec![Cue {
                at: 0.4,
                say: "ring".into(),
            }],
            ..Track::default()
        };
        let entity = world.spawn((crate::Lamp::default(), track)).unwrap();
        play_tracks(&mut world, &registry, 0.5).unwrap();
        let color = world.get::<crate::Lamp>(entity).unwrap().color;
        assert!((color - Vec3::new(0.5, 0.25, 0.0)).length() < 1e-5);
        assert_eq!(world.resource::<crate::Weather>().unwrap().hour, 12.0);
        assert_eq!(world.resource::<Radio>().unwrap().said, ["ring"]);
        assert!(world.get::<Track>(entity).unwrap().ease);
        play_tracks(&mut world, &registry, 0.6).unwrap();
        assert!(!world.get::<Track>(entity).unwrap().ease);
        assert_eq!(world.resource::<Radio>().unwrap().said.len(), 1);
    }
}

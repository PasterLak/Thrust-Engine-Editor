use crate::{Place, described, part};
use thrust_core::Result;
use thrust_core::math::{EulerRot, Quat, Vec3};
use thrust_ecs::World;
use thrust_reflect::reflect;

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
}
described!(Frame {
    at: 0.0,
    position: Vec3::ZERO,
    rotation: Vec3::ZERO,
    scale: Vec3::ONE
});

pub struct Track {
    pub playing: bool,
    pub repeat: Repeat,
    pub pace: f32,
    pub ease: bool,
    pub at: f32,
    pub frames: Vec<Frame>,
    pub home: Vec<Vec3>,
}
part!(Track {
    playing: true,
    repeat: Repeat::Loop,
    pace: 1.0,
    ease: true,
    at: 0.0,
    frames: Vec::new(),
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

    pub fn length(&self) -> f32 {
        self.frames.iter().map(|frame| frame.at).fold(0.0, f32::max)
    }

    pub fn frame(&self, at: f32) -> Option<Frame> {
        let near = |frames: &mut dyn Iterator<Item = &Frame>, before: bool| {
            let better = |a: &Frame, b: &Frame| if before { b.at >= a.at } else { b.at < a.at };
            frames.copied().reduce(|a, b| if better(&a, &b) { b } else { a })
        };
        let before = near(&mut self.frames.iter().filter(|frame| frame.at <= at), true);
        let after = near(&mut self.frames.iter().filter(|frame| frame.at > at), false);
        let (Some(from), Some(to)) = (before, after) else {
            return before.or(after);
        };
        let part = (at - from.at) / (to.at - from.at);
        let part = if self.ease {
            part * part * (3.0 - 2.0 * part)
        } else {
            part
        };
        Some(Frame {
            at,
            position: from.position.lerp(to.position, part),
            rotation: from.rotation.lerp(to.rotation, part),
            scale: from.scale.lerp(to.scale, part),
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

pub fn play_tracks(world: &mut World, delta: f32) -> Result<()> {
    let mut query = world.query::<(&mut Track, &mut Place), ()>()?;
    for (track, place) in query.on(world)?.iter_mut() {
        if !track.playing || track.frames.is_empty() {
            continue;
        }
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
        if let Some(frame) = track.advance(delta) {
            *place = frame.on(&home);
        }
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
            play_tracks(&mut world, 1.0).unwrap();
        }
        let place = world.get::<Place>(entity).unwrap();
        assert!((place.position - Vec3::new(10.0, 0.0, -4.0)).length() < 1e-4);
        assert_eq!(place.scale, Vec3::splat(2.0));
    }
}

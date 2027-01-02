use thrust_core::math::{Quat, Vec3};
use thrust_net::Reader;

pub const STATE: usize = 44;
const FINE: f32 = 1000.0;
const TURN: f32 = 32767.0;
const SPEED: f32 = 64.0;
const SPIN: f32 = 16.0;
const SIZE: f32 = 10_000.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct State {
    pub place: Vec3,
    pub turn: Quat,
    pub scale: Vec3,
    pub velocity: Vec3,
    pub spin: Vec3,
}

impl Default for State {
    fn default() -> Self {
        Self {
            place: Vec3::ZERO,
            turn: Quat::IDENTITY,
            scale: Vec3::ONE,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
        }
    }
}

fn long(out: &mut Vec<u8>, value: Vec3, fine: f32) {
    for side in value.to_array() {
        out.extend(((side * fine).round() as i32).to_le_bytes());
    }
}

fn short(out: &mut Vec<u8>, value: impl IntoIterator<Item = f32>, fine: f32) {
    for side in value {
        out.extend(((side * fine).round() as i16).to_le_bytes());
    }
}

impl State {
    pub fn write(&self, out: &mut Vec<u8>) {
        long(out, self.place, FINE);
        let turn = if self.turn.w < 0.0 { -self.turn } else { self.turn };
        short(out, turn.to_array(), TURN);
        long(out, self.scale, SIZE);
        short(out, self.velocity.to_array(), SPEED);
        short(out, self.spin.to_array(), SPIN);
    }

    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader::new(bytes);
        let place = far(&mut reader, FINE)?;
        let turn = [
            near(&mut reader, TURN)?,
            near(&mut reader, TURN)?,
            near(&mut reader, TURN)?,
            near(&mut reader, TURN)?,
        ];
        let scale = far(&mut reader, SIZE)?;
        let mut three = |fine| {
            Some(Vec3::new(
                near(&mut reader, fine)?,
                near(&mut reader, fine)?,
                near(&mut reader, fine)?,
            ))
        };
        let (velocity, spin) = (three(SPEED)?, three(SPIN)?);
        let turn = Quat::from_array(turn);
        Some(Self {
            place,
            turn: if turn.length_squared() > 0.1 {
                turn.normalize()
            } else {
                Quat::IDENTITY
            },
            scale,
            velocity,
            spin,
        })
    }

    pub fn between(&self, next: &Self, share: f32) -> Self {
        let far = self.place.distance(next.place) > (next.velocity.length() + 10.0) * 0.5;
        let share = if far { 1.0 } else { share.clamp(0.0, 1.0) };
        Self {
            place: self.place.lerp(next.place, share),
            turn: self.turn.slerp(next.turn, share),
            scale: self.scale.lerp(next.scale, share),
            ..*next
        }
    }
}

fn far(reader: &mut Reader<'_>, fine: f32) -> Option<Vec3> {
    let mut side = || Some(reader.u32().ok()? as i32 as f32 / fine);
    Some(Vec3::new(side()?, side()?, side()?))
}

fn near(reader: &mut Reader<'_>, fine: f32) -> Option<f32> {
    Some(f32::from(reader.u16().ok()? as i16) / fine)
}

#[derive(Default)]
pub struct Trail {
    states: Vec<(f64, State)>,
}

const MOST: usize = 16;
const AHEAD: f64 = 0.15;

impl Trail {
    pub fn push(&mut self, time: f64, state: State) {
        if self.states.last().is_some_and(|(last, _)| *last >= time) {
            return;
        }
        if self.states.len() == MOST {
            self.states.remove(0);
        }
        self.states.push((time, state));
    }

    pub fn at(&self, time: f64) -> Option<State> {
        let (last, newest) = self.states.last()?;
        if time >= *last {
            let on = (time - last).min(AHEAD) as f32;
            return Some(State {
                place: newest.place + newest.velocity * on,
                ..*newest
            });
        }
        let next = self.states.iter().position(|(own, _)| *own > time)?;
        let Some((before, old)) = next.checked_sub(1).map(|place| &self.states[place]) else {
            return Some(self.states[0].1);
        };
        let (after, new) = &self.states[next];
        Some(old.between(new, ((time - before) / (after - before)) as f32))
    }

    pub fn clear(&mut self) {
        self.states.clear();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_state_survives_the_way_and_moves_evenly_in_between() {
        let state = State {
            place: Vec3::new(1234.567, -3.25, 0.001),
            turn: Quat::from_rotation_y(2.0),
            scale: Vec3::new(0.5, 2.0, 1.0),
            velocity: Vec3::new(3.0, -9.5, 0.0),
            spin: Vec3::new(0.0, 360.0, 0.0),
        };
        let mut bytes = Vec::new();
        state.write(&mut bytes);
        assert_eq!(bytes.len(), STATE);
        let back = State::read(&bytes).unwrap();
        assert!(back.place.distance(state.place) < 0.001 && back.turn.dot(state.turn).abs() > 0.9999);
        assert!(back.velocity.distance(state.velocity) < 0.02 && back.spin == state.spin);
        assert!(State::read(&bytes[1..]).is_none());
        let mut trail = Trail::default();
        for step in 0..30 {
            let place = Vec3::X * step as f32 * 0.1;
            trail.push(
                f64::from(step) * 0.05,
                State {
                    place,
                    ..State::default()
                },
            );
        }
        assert!((trail.at(1.225).unwrap().place.x - 2.45).abs() < 1e-3);
        assert_eq!(trail.at(0.0).unwrap().place.x, 1.4);
    }
}

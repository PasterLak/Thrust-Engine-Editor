use super::{Game, PUSHED, joined, palms, shakes};
use crate::boards::{self, Aim};
use crate::eye::places;
use crate::widgets::Pointer;
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_ecs::Entity;
use thrust_play::{Follows, Press, Tracked};
use thrust_xr::Head;

const TOUCH: f32 = 0.012;
const OVER: f32 = 0.15;
const CLICK: f32 = 0.5;

#[derive(Default)]
pub struct Pointing {
    hand: Option<usize>,
    pulled: [bool; 2],
    chosen: Option<Entity>,
    down: bool,
    felt: [f32; 2],
}

fn choose(met: [bool; 2], fresh: [bool; 2], known: Option<usize>) -> Option<usize> {
    match met {
        [false, false] => None,
        [true, false] => Some(0),
        [false, true] => Some(1),
        [true, true] if fresh[0] != fresh[1] => Some(usize::from(fresh[1])),
        [true, true] => known.or(Some(1)),
    }
}

impl Game {
    pub(super) fn point(&mut self, head: &Head) -> Result<(Pointer, bool)> {
        let base = self.base(head)?;
        let world = &mut self.session.world;
        let things = places(world)?;
        let mut found: [Option<Aim>; 2] = [None; 2];
        let (mut touches, mut fresh, mut pulled) = ([false; 2], [false; 2], [false; 2]);
        for (hand, own) in head.hands.iter().enumerate() {
            pulled[hand] = own.trigger > PUSHED;
            let Some(pose) = own.aim.map(|pose| joined(base, pose)) else {
                continue;
            };
            let way = pose.rotation * Vec3::NEG_Z;
            let finger = palms::finger(head, hand).map(|pose| joined(base, pose).position);
            let aim = boards::aim(world, &things, (pose.position, way), finger)?;
            let hidden =
                |aim: &Aim| aim.away > 0.0 && self.session.physics.hides(pose.position, way, aim.away);
            found[hand] = aim.filter(|aim| !hidden(aim));
            touches[hand] = found[hand].is_some_and(|aim| aim.depth < TOUCH);
            fresh[hand] = touches[hand] || pulled[hand] && !self.pointing.pulled[hand];
        }
        let known = self.pointing.hand;
        let hand = choose(found.map(|aim| aim.is_some()), fresh, known);
        (self.pointing.hand, self.pointing.pulled) = (hand, pulled);
        let mut query = world.query::<(Entity, &Tracked), ()>()?;
        let tracked: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        for entity in tracked {
            if let Some(mut own) = world.get_mut::<Tracked>(entity) {
                let side = match own.follows {
                    Follows::Head => None,
                    Follows::LeftHand | Follows::LeftAim | Follows::LeftPalm | Follows::LeftFinger => Some(0),
                    Follows::RightHand | Follows::RightAim | Follows::RightPalm | Follows::RightFinger => {
                        Some(1)
                    }
                };
                let aim = side.and_then(|side| found[side]);
                own.beam = aim.map_or(0.0, |aim| aim.away);
                own.finger = aim.is_some_and(|aim| aim.depth < f32::MAX);
            }
        }
        let Some((hand, aim)) = hand.and_then(|hand| Some((hand, found[hand]?))) else {
            return Ok((Pointer::Nothing, pulled[1]));
        };
        let by_finger = aim.depth < f32::MAX;
        let clicks = if by_finger { touches[hand] } else { pulled[hand] };
        Ok((Pointer::Found(aim), clicks))
    }

    pub(super) fn felt(&mut self) -> Result<[f32; 2]> {
        let mut wanted = shakes(&mut self.session.world)?;
        let chosen = self.session.widgets.chosen;
        let press = chosen.and_then(|own| self.session.world.get::<Press>(own));
        let down = press.is_some_and(|press| press.down);
        if let Some(hand) = self.pointing.hand {
            if down && !self.pointing.down {
                self.pointing.felt[hand] = CLICK;
            } else if chosen.is_some() && chosen != self.pointing.chosen {
                self.pointing.felt[hand] = OVER;
            }
        }
        (self.pointing.chosen, self.pointing.down) = (chosen, down);
        for (wanted, felt) in wanted.iter_mut().zip(std::mem::take(&mut self.pointing.felt)) {
            *wanted = wanted.max(felt);
        }
        Ok(wanted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_that_presses_last_points() {
        assert_eq!(choose([false; 2], [true; 2], Some(1)), None);
        assert_eq!(choose([true, false], [false; 2], Some(1)), Some(0));
        assert_eq!(choose([true; 2], [true, false], Some(1)), Some(0));
        assert_eq!(choose([true; 2], [false; 2], Some(0)), Some(0));
        assert_eq!(choose([true; 2], [false; 2], None), Some(1));
    }
}

use crate::rect::Rect;
use crate::ui::Pointer;

const STILL: f32 = 8.0;
const HOLD: f64 = 0.45;
const NEAR: f32 = 12.0;
const SMALL: f32 = 60.0;
const PINCH: f32 = 7.0;
const SLOWEST: f32 = 25.0;
const FLUNG: f32 = 160.0;
const BRAKE: f32 = 4.0;
const BAR: f32 = 14.0;
const AWAY: [f32; 2] = [-1000.0; 2];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Finger {
    pub id: u64,
    pub at: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    pub place: Rect,
    pub step: f32,
    pub long: bool,
}

#[derive(Default, Debug)]
pub(crate) struct Surface {
    pub views: Vec<View>,
    pub targets: Vec<Rect>,
    pub scene: Option<Rect>,
    pub empty: bool,
    pub direct: Option<Rect>,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Phase {
    #[default]
    Idle,
    Waiting,
    Dragging,
    Turning,
    Rolling(f32),
    Pair(Option<f32>),
    Direct,
    Pressed(bool),
    Spent,
}

#[derive(Default, Debug)]
pub(crate) struct Fingers {
    phase: Phase,
    id: u64,
    start: [f32; 2],
    aim: [f32; 2],
    last: [f32; 2],
    gap: f32,
    since: f64,
    now: f64,
    speed: f32,
    step: f32,
    left: Option<[f32; 2]>,
}

fn between([a, b]: [f32; 2], [x, y]: [f32; 2]) -> f32 {
    (a - x).hypot(b - y)
}

fn snapped(at: [f32; 2], targets: &[Rect]) -> [f32; 2] {
    let small = || targets.iter().filter(|place| place.w.min(place.h) <= SMALL);
    if small().any(|place| place.contains(at)) {
        return at;
    }
    let into = |place: &Rect| {
        let side = |at: f32, from: f32, size: f32| {
            let rim = (size * 0.25).min(4.0);
            at.clamp(from + rim, from + size - rim)
        };
        [side(at[0], place.x, place.w), side(at[1], place.y, place.h)]
    };
    small()
        .map(into)
        .filter(|place| between(*place, at) <= NEAR)
        .min_by(|one, two| between(*one, at).total_cmp(&between(*two, at)))
        .unwrap_or(at)
}

impl Surface {
    pub fn clear(&mut self) {
        self.views.clear();
        self.targets.clear();
        (self.scene, self.empty, self.direct) = (None, false, None);
    }

    fn step_at(&self, at: [f32; 2], long: bool) -> Option<f32> {
        let found = self.views.iter().rev().find(|view| {
            let on_bar = long && at[0] > view.place.right() - BAR;
            view.place.contains(at) && (view.long || !long) && !on_bar
        });
        found.map(|view| view.step)
    }
}

impl Fingers {
    pub fn is_used(&self) -> bool {
        self.left.is_some() || self.phase != Phase::Idle
    }

    pub fn is_busy(&self) -> bool {
        self.phase != Phase::Idle || self.speed != 0.0
    }

    pub fn held(&self) -> Option<([f32; 2], f32)> {
        let part = ((self.now - self.since) / HOLD) as f32;
        (self.phase == Phase::Waiting && part > 0.4).then_some((self.aim, part.min(1.0)))
    }

    pub fn read(&mut self, fingers: &[Finger], surface: &Surface, pointer: &mut Pointer, now: f64) {
        let passed = (now - self.now).clamp(0.001, 0.1) as f32;
        self.now = now;
        let cursor = pointer.at;
        if fingers.is_empty() && self.phase == Phase::Idle {
            self.rest(pointer, passed);
            return;
        }
        self.left = Some(cursor);
        (pointer.down, pointer.right, pointer.middle, pointer.scroll) = (false, false, false, 0.0);
        if let (Phase::Idle, Some(first)) = (self.phase, fingers.first()) {
            self.begin(*first, surface);
        }
        let at = fingers
            .iter()
            .find(|finger| finger.id == self.id)
            .map(|one| one.at);
        pointer.at = self.aim;
        self.phase = match (self.phase, at) {
            (Phase::Waiting, _) if fingers.len() > 1 => self.pair(fingers, surface, pointer),
            (Phase::Waiting, None) => {
                let second = now - self.since > HOLD;
                (pointer.down, pointer.right) = (!second, second);
                Phase::Pressed(second)
            }
            (Phase::Waiting, Some(at)) if between(at, self.start) > STILL => self.leave(at, surface, pointer),
            (Phase::Dragging | Phase::Turning, Some(at)) => {
                pointer.down = self.phase == Phase::Dragging;
                pointer.middle = !pointer.down;
                let moved = [at[0] - self.start[0], at[1] - self.start[1]];
                pointer.at = [self.aim[0] + moved[0], self.aim[1] + moved[1]];
                self.last = pointer.at;
                self.phase
            }
            (Phase::Dragging | Phase::Turning, None) => {
                pointer.at = self.last;
                Phase::Idle
            }
            (Phase::Rolling(step), Some(at)) => {
                let moved = at[1] - self.last[1];
                pointer.scroll = moved / step;
                self.speed += (moved / passed - self.speed) * 0.4;
                self.last = at;
                self.phase
            }
            (Phase::Rolling(step), None) => {
                self.step = step;
                if self.speed.abs() < FLUNG {
                    self.speed = 0.0;
                }
                Phase::Idle
            }
            (Phase::Direct, Some(at)) => {
                (pointer.at, pointer.down, self.last) = (at, self.since < now, at);
                Phase::Direct
            }
            (Phase::Direct, None) => {
                pointer.at = self.last;
                Phase::Idle
            }
            (Phase::Pair(step), _) if fingers.len() > 1 => {
                self.follow(fingers, step, surface, pointer);
                self.phase
            }
            (Phase::Pair(_), _) => {
                pointer.at = self.last;
                Phase::Spent
            }
            (Phase::Spent, _) if !fingers.is_empty() => Phase::Spent,
            (Phase::Waiting, _) => Phase::Waiting,
            (Phase::Pressed(_) | Phase::Spent | Phase::Idle, _) => Phase::Idle,
        };
    }

    fn rest(&mut self, pointer: &mut Pointer, passed: f32) {
        let Some(left) = self.left else { return };
        if pointer.at != left || pointer.right || pointer.middle || pointer.scroll != 0.0 {
            (self.left, self.speed) = (None, 0.0);
            return;
        }
        (pointer.at, pointer.down) = (AWAY, false);
        if self.speed != 0.0 {
            pointer.at = self.aim;
            pointer.scroll = self.speed * passed / self.step;
            self.speed *= (-BRAKE * passed).exp();
            if self.speed.abs() < SLOWEST {
                self.speed = 0.0;
            }
        }
    }

    fn begin(&mut self, first: Finger, surface: &Surface) {
        let flying = std::mem::take(&mut self.speed) != 0.0;
        self.id = first.id;
        (self.start, self.last, self.since) = (first.at, first.at, self.now);
        self.aim = snapped(first.at, &surface.targets);
        let direct = surface.direct.is_some_and(|place| place.contains(first.at));
        self.phase = match (direct, flying) {
            (true, _) => Phase::Direct,
            (_, true) => Phase::Spent,
            _ => Phase::Waiting,
        };
    }

    fn leave(&mut self, at: [f32; 2], surface: &Surface, pointer: &mut Pointer) -> Phase {
        let quick = self.now - self.since <= HOLD;
        let upright = (at[1] - self.start[1]).abs() > (at[0] - self.start[0]).abs();
        if quick
            && upright
            && let Some(step) = surface.step_at(self.start, true)
        {
            return Phase::Rolling(step);
        }
        let scene = surface.scene.is_some_and(|scene| scene.contains(self.start));
        self.last = self.aim;
        if quick && scene && surface.empty {
            pointer.middle = true;
            Phase::Turning
        } else {
            pointer.down = true;
            Phase::Dragging
        }
    }

    fn spread(fingers: &[Finger]) -> ([f32; 2], f32) {
        let ([a, b], [x, y]) = (fingers[0].at, fingers[1].at);
        ([(a + x) * 0.5, (b + y) * 0.5], between([a, b], [x, y]).max(20.0))
    }

    fn pair(&mut self, fingers: &[Finger], surface: &Surface, pointer: &mut Pointer) -> Phase {
        (self.last, self.gap) = Self::spread(fingers);
        self.start = self.last;
        pointer.at = self.last;
        let scene = surface.scene.is_some_and(|scene| scene.contains(self.last));
        let step = surface.step_at(self.last, false).filter(|_| !scene);
        Phase::Pair(step)
    }

    fn follow(&mut self, fingers: &[Finger], step: Option<f32>, surface: &Surface, pointer: &mut Pointer) {
        let (middle, gap) = Self::spread(fingers);
        if let Some(step) = step {
            pointer.at = self.start;
            pointer.scroll = (middle[1] - self.last[1]) / step;
        } else {
            (pointer.at, pointer.middle) = (middle, true);
            pointer.scroll = (gap / self.gap).ln() * PINCH;
            pointer.modifiers.shift |= surface.scene.is_some_and(|scene| scene.contains(self.start));
        }
        (self.last, self.gap) = (middle, gap);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Hand {
        fingers: Fingers,
        surface: Surface,
        now: f64,
    }

    impl Hand {
        fn new() -> Self {
            Self {
                fingers: Fingers::default(),
                surface: Surface::default(),
                now: 1.0,
            }
        }

        fn frame(&mut self, places: &[[f32; 2]]) -> Pointer {
            self.now += 0.016;
            let fingers: Vec<_> = (0..).zip(places).map(|(id, at)| Finger { id, at: *at }).collect();
            let mut pointer = Pointer {
                at: [500.0, 500.0],
                down: !places.is_empty(),
                ..Pointer::default()
            };
            self.fingers.read(&fingers, &self.surface, &mut pointer, self.now);
            pointer
        }
    }

    #[test]
    fn a_tap_presses_once_and_then_leaves() {
        let mut hand = Hand::new();
        assert!(!hand.frame(&[[50.0, 60.0]]).down);
        let pressed = hand.frame(&[]);
        assert!(pressed.down && !pressed.right);
        assert_eq!(pressed.at, [50.0, 60.0]);
        let released = hand.frame(&[]);
        assert!(!released.down);
        assert_eq!(released.at, [50.0, 60.0]);
        assert_eq!(hand.frame(&[]).at, AWAY);
        assert!(!hand.fingers.is_busy() && hand.fingers.is_used());
    }

    #[test]
    fn a_long_touch_is_the_second_button() {
        let mut hand = Hand::new();
        hand.frame(&[[50.0, 60.0]]);
        hand.now += 0.6;
        assert!(!hand.frame(&[[51.0, 60.0]]).down);
        assert!(hand.fingers.held().is_some());
        let pressed = hand.frame(&[]);
        assert!(pressed.right && !pressed.down);
        assert!(!hand.frame(&[]).right);
    }

    #[test]
    fn a_list_follows_the_finger_and_glides_on() {
        let mut hand = Hand::new();
        hand.surface.views.push(View {
            place: Rect::new(0.0, 0.0, 200.0, 400.0),
            step: 48.0,
            long: true,
        });
        hand.frame(&[[50.0, 300.0]]);
        let mut rolled = 0.0;
        for step in 1..=10 {
            let pointer = hand.frame(&[[50.0, 300.0 - 20.0 * step as f32]]);
            assert!(!pointer.down && !pointer.middle);
            rolled += pointer.scroll * 48.0;
        }
        assert!((rolled + 200.0).abs() < 0.01, "{rolled}");
        hand.frame(&[]);
        assert!(hand.fingers.is_busy());
        assert!(hand.frame(&[]).scroll < 0.0);
        for _ in 0..200 {
            hand.frame(&[]);
        }
        assert!(!hand.fingers.is_busy());
    }

    #[test]
    fn a_held_or_sideways_finger_drags_in_a_list() {
        for (wait, to) in [(0.0, [90.0, 300.0]), (0.6, [50.0, 340.0])] {
            let mut hand = Hand::new();
            hand.surface.views.push(View {
                place: Rect::new(0.0, 0.0, 200.0, 400.0),
                step: 48.0,
                long: true,
            });
            hand.frame(&[[50.0, 300.0]]);
            hand.now += wait;
            let started = hand.frame(&[to]);
            assert!(started.down);
            assert_eq!(started.at, [50.0, 300.0]);
            assert_eq!(hand.frame(&[to]).at, to);
            let ended = hand.frame(&[]);
            assert!(!ended.down);
            assert_eq!(ended.at, to);
        }
    }

    #[test]
    fn the_scene_turns_with_one_finger_and_moves_with_two() {
        let mut hand = Hand::new();
        hand.surface.scene = Some(Rect::new(0.0, 0.0, 800.0, 800.0));
        hand.surface.empty = true;
        hand.frame(&[[300.0, 300.0]]);
        assert!(hand.frame(&[[330.0, 300.0]]).middle);
        let turned = hand.frame(&[[340.0, 300.0]]);
        assert!(turned.middle && !turned.modifiers.shift && !turned.down);
        assert!(!hand.frame(&[]).middle);
        hand.frame(&[[300.0, 300.0]]);
        assert!(!hand.frame(&[[300.0, 300.0], [400.0, 300.0]]).middle);
        let pair = hand.frame(&[[300.0, 300.0], [400.0, 300.0]]);
        assert!(pair.middle && pair.modifiers.shift);
        let wider = hand.frame(&[[280.0, 310.0], [420.0, 310.0]]);
        assert!(wider.scroll > 0.0 && wider.at == [350.0, 310.0]);
        assert!(!hand.frame(&[[280.0, 310.0]]).middle);
        assert!(!hand.frame(&[]).down);
        hand.surface.empty = false;
        hand.frame(&[[300.0, 300.0]]);
        assert!(hand.frame(&[[330.0, 300.0]]).down);
    }

    #[test]
    fn a_finger_beside_a_small_button_finds_it() {
        let targets = [
            Rect::new(100.0, 100.0, 20.0, 20.0),
            Rect::new(0.0, 0.0, 900.0, 900.0),
        ];
        assert_eq!(snapped([110.0, 128.0], &targets), [110.0, 116.0]);
        assert_eq!(snapped([105.0, 105.0], &targets), [105.0, 105.0]);
        assert_eq!(snapped([110.0, 160.0], &targets), [110.0, 160.0]);
    }

    #[test]
    fn a_running_game_gets_the_finger_as_it_is_and_a_mouse_takes_over() {
        let mut hand = Hand::new();
        hand.surface.direct = Some(Rect::new(0.0, 0.0, 800.0, 800.0));
        assert!(!hand.frame(&[[300.0, 300.0]]).down);
        assert!(hand.frame(&[[300.0, 300.0]]).down);
        assert!(hand.frame(&[[300.0, 340.0]]).down);
        assert!(!hand.frame(&[]).down);
        let mut mouse = Pointer {
            at: [20.0, 20.0],
            down: true,
            ..Pointer::default()
        };
        hand.fingers.read(&[], &hand.surface, &mut mouse, hand.now + 0.1);
        assert!(mouse.down && mouse.at == [20.0, 20.0] && !hand.fingers.is_used());
    }
}

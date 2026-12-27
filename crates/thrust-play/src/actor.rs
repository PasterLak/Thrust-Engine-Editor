use crate::part;
use thrust_core::math::Vec3;

const QUICK: f32 = 12.0;
const STILL: f32 = 0.25;
const ALOFT: f32 = 0.12;
const PACES: [f32; 2] = [0.5, 2.0];

pub struct Actor {
    pub playing: bool,
    pub clip: String,
    pub repeat: bool,
    pub pace: f32,
    pub fade: f32,
    pub standing: String,
    pub walking: String,
    pub running: String,
    pub walk_speed: f32,
    pub run_speed: f32,
    pub smooth: bool,
    pub falling: String,
    pub in_place: bool,
    pub gesture: String,
    pub gesture_from: String,
    pub gesture_repeat: bool,
    pub gesture_ended: bool,
    pub ended: bool,
    pub shown: String,
    pub at: f32,
    pub before: String,
    pub before_at: f32,
    pub beside: String,
    pub beside_at: f32,
    pub beside_share: f32,
    pub before_beside: String,
    pub before_beside_at: f32,
    pub before_share: f32,
    pub gesture_shown: String,
    pub gesture_at: f32,
    pub gesture_share: f32,
    pub gaiting: bool,
    pub stride: f32,
    pub rest: f32,
    pub aloft: f32,
    pub faded: f32,
    pub speed: f32,
    pub trail: Vec<Vec3>,
}
part!(Actor {
    playing: true,
    clip: String::new(),
    repeat: true,
    pace: 1.0,
    fade: 0.2,
    standing: String::new(),
    walking: String::new(),
    running: String::new(),
    walk_speed: 1.5,
    run_speed: 4.0,
    smooth: true,
    falling: String::new(),
    in_place: true,
    gesture: String::new(),
    gesture_from: String::new(),
    gesture_repeat: true,
    gesture_ended: false,
    ended: false,
    shown: String::new(),
    at: 0.0,
    before: String::new(),
    before_at: 0.0,
    beside: String::new(),
    beside_at: 0.0,
    beside_share: 0.0,
    before_beside: String::new(),
    before_beside_at: 0.0,
    before_share: 0.0,
    gesture_shown: String::new(),
    gesture_at: 0.0,
    gesture_share: 0.0,
    gaiting: false,
    stride: 0.0,
    rest: 0.0,
    aloft: 0.0,
    faded: 0.0,
    speed: 0.0,
    trail: Vec::new(),
});

impl Actor {
    pub fn play(&mut self, clip: &str) {
        self.begin(clip, true);
    }

    pub fn play_once(&mut self, clip: &str) {
        self.begin(clip, false);
    }

    pub fn stop(&mut self) {
        self.clip.clear();
        self.ended = false;
    }

    pub fn play_over(&mut self, clip: &str) {
        self.begin_gesture(clip, true);
    }

    pub fn play_over_once(&mut self, clip: &str) {
        self.begin_gesture(clip, false);
    }

    fn begin_gesture(&mut self, clip: &str, repeat: bool) {
        self.playing = true;
        if self.gesture_ended {
            self.gesture_at = 0.0;
        }
        self.gesture_ended = false;
        self.gesture_repeat = repeat;
        clip.clone_into(&mut self.gesture);
    }

    fn begin(&mut self, clip: &str, repeat: bool) {
        self.playing = true;
        if self.ended && self.clip == clip {
            self.shown.clear();
        }
        self.ended = false;
        self.repeat = repeat;
        clip.clone_into(&mut self.clip);
    }

    fn gait(&self) -> (&str, f32) {
        let walks = !self.walking.is_empty() && self.speed > self.walk_speed * STILL;
        let runs = !self.running.is_empty() && self.speed > (self.walk_speed + self.run_speed) * 0.5;
        let paced = |usual: f32| (self.speed / usual.max(0.01)).clamp(PACES[0], PACES[1]);
        if runs {
            (&self.running, paced(self.run_speed))
        } else if walks {
            (&self.walking, paced(self.walk_speed))
        } else {
            (&self.standing, 1.0)
        }
    }

    pub fn first(&self) -> &str {
        if self.clip.is_empty() {
            &self.standing
        } else {
            &self.clip
        }
    }

    fn turn_to(&mut self, clip: String, at: f32) {
        self.before = std::mem::replace(&mut self.shown, clip);
        self.before_at = std::mem::replace(&mut self.at, at);
        self.before_beside = std::mem::take(&mut self.beside);
        self.before_beside_at = self.beside_at;
        self.before_share = std::mem::take(&mut self.beside_share);
        self.faded = 0.0;
    }

    fn mix(&mut self, delta: f32, length: impl Fn(&str) -> Option<f32>) {
        let long = |clip: &str| length(clip).unwrap_or(1.0).max(0.01);
        let [walk, run] = [self.walk_speed.max(0.01), self.run_speed.max(0.01)];
        let steps = [(&self.standing, 0.0), (&self.walking, walk), (&self.running, run)];
        let known: Vec<_> = steps
            .into_iter()
            .filter(|(clip, speed)| *speed == 0.0 || !clip.is_empty())
            .collect();
        let above = known.iter().skip(1).position(|(_, speed)| *speed > self.speed);
        let low = above.unwrap_or(known.len() - 1);
        let (from, slow) = known[low];
        let (to, fast) = known.get(low + 1).copied().unwrap_or((from, slow));
        let part = if fast > slow {
            ((self.speed - slow) / (fast - slow)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let paced = |usual: f32| (self.speed / usual).clamp(PACES[0], PACES[1]);
        let beat = if low == 0 {
            paced(fast.max(0.01)) / long(to)
        } else {
            let above = if fast > slow { 1.0 } else { paced(slow) };
            above * (1.0 / long(from) * (1.0 - part) + 1.0 / long(to) * part)
        };
        let pace = self.pace.max(0.0);
        self.rest = (self.rest + delta * pace) % long(&self.standing);
        self.stride = if self.speed < walk * 0.02 {
            0.0
        } else {
            (self.stride + delta * pace * beat).fract()
        };
        let time = |clip: &str, still: bool| {
            if still {
                self.rest
            } else {
                self.stride * long(clip)
            }
        };
        let own = (from.clone(), time(from, low == 0), 1.0 - part);
        let other = (to.clone(), time(to, fast == 0.0), part);
        let (main, beside) = if part > 0.5 { (other, own) } else { (own, other) };
        if !self.gaiting {
            self.turn_to(main.0.clone(), main.1);
        }
        (self.shown, self.at) = (main.0, main.1);
        (self.beside, self.beside_at, self.beside_share) = beside;
        self.gaiting = true;
        self.faded += delta;
    }

    fn cover(&mut self, delta: f32, length: impl Fn(&str) -> Option<f32>) {
        let wanted = !self.gesture.is_empty() && !self.gesture_ended;
        let step = delta / self.fade.max(delta);
        if wanted && self.gesture_share <= 0.0 && self.gesture != self.gesture_shown {
            self.gesture.clone_into(&mut self.gesture_shown);
            self.gesture_at = 0.0;
        }
        if !wanted || self.gesture != self.gesture_shown {
            self.gesture_share = (self.gesture_share - step).max(0.0);
            if self.gesture_share <= 0.0 {
                self.gesture_shown.clear();
            }
            return;
        }
        self.gesture_share = (self.gesture_share + step).min(1.0);
        self.gesture_at += delta * self.pace.max(0.0);
        match length(&self.gesture_shown) {
            Some(whole) if self.gesture_repeat && whole > 0.0 => self.gesture_at %= whole,
            Some(whole) if self.gesture_at >= whole => {
                self.gesture_at = whole;
                self.gesture_ended = true;
            }
            _ => {}
        }
    }

    pub fn advance(&mut self, delta: f32, position: Vec3, aloft: bool, length: impl Fn(&str) -> Option<f32>) {
        let last = self.trail.first().copied().unwrap_or(position);
        self.trail.clear();
        self.trail.push(position);
        if !self.playing || delta <= 0.0 {
            return;
        }
        let way = (position - last) * Vec3::new(1.0, 0.0, 1.0);
        self.speed += (way.length() / delta - self.speed) * (delta * QUICK).min(1.0);
        self.aloft = if aloft { self.aloft + delta } else { 0.0 };
        self.cover(delta, &length);
        let gait = self.clip.is_empty() || self.ended && !self.standing.is_empty();
        let falls = gait && self.aloft > ALOFT && !self.falling.is_empty();
        if gait && !falls && self.smooth {
            return self.mix(delta, length);
        }
        let (clip, pace) = if falls {
            (self.falling.as_str(), 1.0)
        } else if gait {
            self.gait()
        } else {
            (self.clip.as_str(), 1.0)
        };
        if clip != self.shown || self.gaiting {
            let clip = clip.to_owned();
            let walking =
                |name: &String| !name.is_empty() && (*name == self.walking || *name == self.running);
            let phase = if walking(&clip) && walking(&self.shown) {
                let whole = length(&self.shown).unwrap_or(1.0).max(0.01);
                self.at / whole * length(&clip).unwrap_or(0.0)
            } else {
                0.0
            };
            self.turn_to(clip, phase);
            self.gaiting = false;
        }
        self.faded += delta;
        self.at += delta * pace * self.pace.max(0.0);
        let Some(length) = length(&self.shown) else {
            return;
        };
        if gait || self.repeat {
            self.at = if length > 0.0 { self.at % length } else { 0.0 };
        } else if self.at >= length {
            self.at = length;
            self.ended = true;
        }
    }

    pub fn share(&self) -> f32 {
        if self.before.is_empty() || self.faded >= self.fade {
            return 1.0;
        }
        soft(self.faded / self.fade)
    }
}

pub fn soft(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn robot() -> Actor {
        Actor {
            standing: "Idle".into(),
            walking: "Walk".into(),
            running: "Run".into(),
            ..Actor::default()
        }
    }

    fn go(actor: &mut Actor, from: &mut Vec3, speed: f32, steps: u32) {
        for _ in 0..steps {
            from.x += speed / 60.0;
            actor.advance(1.0 / 60.0, *from, false, |_| Some(1.0));
        }
    }

    #[test]
    fn the_clip_follows_the_speed() {
        for smooth in [true, false] {
            let (mut actor, mut at) = (robot(), Vec3::ZERO);
            actor.smooth = smooth;
            go(&mut actor, &mut at, 0.0, 30);
            assert_eq!(actor.shown, "Idle");
            go(&mut actor, &mut at, 1.5, 60);
            assert_eq!((actor.shown.as_str(), actor.share()), ("Walk", 1.0));
            go(&mut actor, &mut at, 4.0, 60);
            assert_eq!(actor.shown, "Run");
        }
    }

    #[test]
    fn speeds_between_two_moves_mix_them_in_step() {
        let (mut actor, mut at) = (robot(), Vec3::ZERO);
        go(&mut actor, &mut at, 2.5, 90);
        assert_eq!((actor.shown.as_str(), actor.beside.as_str()), ("Walk", "Run"));
        assert!((actor.beside_share - 0.4).abs() < 0.01, "{}", actor.beside_share);
        assert!((actor.at - actor.beside_at).abs() < 1e-4);
        go(&mut actor, &mut at, 0.0, 120);
        assert!(actor.shown == "Idle" && actor.beside_share < 0.01);
    }

    #[test]
    fn a_move_from_the_mix_fades_and_nothing_jumps() {
        let (mut actor, mut at) = (robot(), Vec3::ZERO);
        go(&mut actor, &mut at, 2.5, 90);
        actor.play_once("Wave");
        go(&mut actor, &mut at, 2.5, 1);
        assert_eq!(
            (
                actor.shown.as_str(),
                actor.before.as_str(),
                actor.before_beside.as_str()
            ),
            ("Wave", "Walk", "Run")
        );
        assert!(actor.share() < 0.1 && actor.beside_share == 0.0 && actor.before_share > 0.3);
    }

    #[test]
    fn a_move_on_top_comes_and_goes_while_walking() {
        let (mut actor, mut at) = (robot(), Vec3::ZERO);
        go(&mut actor, &mut at, 1.5, 60);
        actor.play_over_once("Wave");
        go(&mut actor, &mut at, 1.5, 30);
        assert!(actor.shown == "Walk" && actor.gesture_shown == "Wave" && actor.gesture_share == 1.0);
        go(&mut actor, &mut at, 1.5, 60);
        assert!(actor.gesture_ended && actor.gesture_share == 0.0 && actor.gesture_shown.is_empty());
        actor.play_over_once("Wave");
        go(&mut actor, &mut at, 1.5, 6);
        assert!(!actor.gesture_ended && actor.gesture_share > 0.0 && actor.gesture_at < 0.2);
    }

    #[test]
    fn in_the_air_the_move_for_falling_is_shown() {
        let (mut actor, at) = (robot(), Vec3::ZERO);
        actor.falling = "Jump".into();
        let fall = |actor: &mut Actor, aloft: bool, steps: u32| {
            for _ in 0..steps {
                actor.advance(1.0 / 60.0, at, aloft, |_| Some(1.0));
            }
        };
        fall(&mut actor, true, 4);
        assert_eq!(actor.shown, "Idle");
        fall(&mut actor, true, 20);
        assert_eq!(actor.shown, "Jump");
        fall(&mut actor, false, 1);
        assert_eq!((actor.shown.as_str(), actor.before.as_str()), ("Idle", "Jump"));
    }

    #[test]
    fn a_single_clip_ends_and_the_gait_takes_over() {
        let (mut actor, mut at) = (robot(), Vec3::ZERO);
        go(&mut actor, &mut at, 0.0, 5);
        actor.play_once("Wave");
        go(&mut actor, &mut at, 0.0, 6);
        assert!(actor.shown == "Wave" && !actor.ended && actor.share() < 1.0);
        go(&mut actor, &mut at, 0.0, 60);
        assert!(actor.shown == "Idle" && actor.ended);
        actor.play_once("Wave");
        go(&mut actor, &mut at, 0.0, 2);
        assert!(actor.shown == "Wave" && !actor.ended);
    }
}

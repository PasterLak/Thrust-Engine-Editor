use crate::part;
use thrust_core::math::Vec3;

const QUICK: f32 = 12.0;
const STILL: f32 = 0.25;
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
    pub in_place: bool,
    pub ended: bool,
    pub shown: String,
    pub at: f32,
    pub before: String,
    pub before_at: f32,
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
    in_place: true,
    ended: false,
    shown: String::new(),
    at: 0.0,
    before: String::new(),
    before_at: 0.0,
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

    pub fn advance(&mut self, delta: f32, position: Vec3, length: impl Fn(&str) -> Option<f32>) {
        let last = self.trail.first().copied().unwrap_or(position);
        self.trail.clear();
        self.trail.push(position);
        if !self.playing || delta <= 0.0 {
            return;
        }
        let way = (position - last) * Vec3::new(1.0, 0.0, 1.0);
        self.speed += (way.length() / delta - self.speed) * (delta * QUICK).min(1.0);
        let gait = self.clip.is_empty() || self.ended && !self.standing.is_empty();
        let (clip, pace) = if gait {
            self.gait()
        } else {
            (self.clip.as_str(), 1.0)
        };
        if clip != self.shown {
            let clip = clip.to_owned();
            let walking =
                |name: &String| !name.is_empty() && (*name == self.walking || *name == self.running);
            let phase = if walking(&clip) && walking(&self.shown) {
                let whole = length(&self.shown).unwrap_or(1.0).max(0.01);
                self.at / whole * length(&clip).unwrap_or(0.0)
            } else {
                0.0
            };
            self.before = std::mem::replace(&mut self.shown, clip);
            self.before_at = std::mem::replace(&mut self.at, phase);
            self.faded = 0.0;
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
        let share = self.faded / self.fade;
        share * share * (3.0 - 2.0 * share)
    }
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
            actor.advance(1.0 / 60.0, *from, |_| Some(1.0));
        }
    }

    #[test]
    fn the_clip_follows_the_speed() {
        let (mut actor, mut at) = (robot(), Vec3::ZERO);
        go(&mut actor, &mut at, 0.0, 30);
        assert_eq!(actor.shown, "Idle");
        go(&mut actor, &mut at, 1.5, 60);
        assert_eq!((actor.shown.as_str(), actor.before.as_str()), ("Walk", "Idle"));
        assert_eq!(actor.share(), 1.0);
        go(&mut actor, &mut at, 4.0, 60);
        assert_eq!(actor.shown, "Run");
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

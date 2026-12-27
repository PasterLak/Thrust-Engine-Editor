use crate::part;
use thrust_core::math::{Vec2, Vec3};

pub struct Walker {
    pub follow: String,
    pub wander: f32,
    pub speed: f32,
    pub near: f32,
    pub radius: f32,
    pub turns: bool,
    pub going: bool,
    pub goal: Vec3,
    pub arrived: bool,
    pub lost: bool,
    pub wish: Vec3,
    pub rest: f32,
    pub walks: u32,
    pub home: Vec<Vec3>,
}
part!(Walker {
    follow: String::new(),
    wander: 0.0,
    speed: 1.5,
    near: 0.6,
    radius: 0.35,
    turns: true,
    going: false,
    goal: Vec3::ZERO,
    arrived: false,
    lost: false,
    wish: Vec3::ZERO,
    rest: 0.0,
    walks: 0,
    home: Vec::new(),
});

const GOLDEN: f32 = 2.399_963;
const PAUSES: f32 = 2.0;

impl Walker {
    pub fn go(&mut self, goal: Vec3) {
        self.follow.clear();
        self.goal = goal;
        self.going = true;
        self.arrived = false;
        self.lost = false;
    }

    pub fn walk_to(&mut self, name: &str) {
        if self.follow != name {
            name.clone_into(&mut self.follow);
            self.arrived = false;
            self.lost = false;
        }
    }

    pub fn stop(&mut self) {
        self.follow.clear();
        self.going = false;
        self.wander = 0.0;
    }

    pub fn stroll(&mut self, position: Vec3, number: u32, delta: f32, flat: bool) {
        if self.wander <= 0.0 || !self.follow.is_empty() {
            return;
        }
        if self.home.is_empty() {
            self.home.push(position);
        }
        if self.going && !self.arrived && !self.lost {
            return;
        }
        self.rest -= delta;
        if self.rest > 0.0 {
            return;
        }
        self.walks += 1;
        let chance = |salt: f32| {
            ((number as f32 * 12.9898 + self.walks as f32 * salt).sin() * 43_758.547).rem_euclid(1.0)
        };
        let way = Vec2::from_angle(self.walks as f32 * GOLDEN + number as f32)
            * self.wander
            * (0.35 + 0.65 * chance(78.233));
        self.rest = PAUSES * chance(37.719);
        let home = self.home[0];
        let way = if flat {
            way.extend(0.0)
        } else {
            Vec3::new(way.x, 0.0, way.y)
        };
        self.go(home + way);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stroll_stays_around_the_first_place() {
        let mut walker = Walker {
            wander: 5.0,
            ..Walker::default()
        };
        let home = Vec3::new(3.0, 0.0, -2.0);
        for _ in 0..50 {
            walker.stroll(home, 7, 10.0, false);
            assert!(walker.going && walker.goal.distance(home) <= 5.0);
            walker.arrived = true;
        }
        assert_eq!(walker.walks, 50);
        walker.stop();
        walker.stroll(home, 7, 10.0, false);
        assert!(!walker.going);
    }
}

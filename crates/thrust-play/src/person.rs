use crate::part;
use thrust_core::math::{Vec2, Vec3};

pub struct Person {
    pub walk: f32,
    pub run: f32,
    pub jump: f32,
    pub gravity: f32,
    pub keys: bool,
    pub camera: bool,
    pub distance: f32,
    pub shoulder: f32,
    pub sense: f32,
    pub hard_landing: f32,
    pub lie: f32,
    pub fallen: bool,
    pub knock: Vec3,
    pub way: Vec3,
    pub view: Vec2,
    pub hurry: bool,
    pub leap: bool,
    pub memory: Vec<u8>,
}
part!(Person {
    walk: 1.5,
    run: 4.2,
    jump: 4.6,
    gravity: 12.5,
    keys: true,
    camera: true,
    distance: 3.3,
    shoulder: 0.3,
    sense: 0.12,
    hard_landing: 11.0,
    lie: 2.0,
    fallen: false,
    knock: Vec3::ZERO,
    way: Vec3::ZERO,
    view: Vec2::ZERO,
    hurry: false,
    leap: false,
    memory: Vec::new(),
});

impl Person {
    pub fn fall(&mut self, push: Vec3) {
        self.knock = if push == Vec3::ZERO { Vec3::Y * 0.01 } else { push };
    }
}

use crate::part;
use thrust_core::math::Vec3;

pub struct Grasp {
    pub by_button: bool,
    pub on: bool,
    pub reach: f32,
    pub far: f32,
    pub middle: Vec3,
    pub near: u32,
    pub away: f32,
    pub holds: u32,
}
part!(Grasp {
    by_button: true,
    on: false,
    reach: 0.09,
    far: 5.0,
    middle: Vec3::ZERO,
    near: 0,
    away: 0.0,
    holds: 0,
});

pub struct Handheld {
    pub tool: bool,
    pub hand: u32,
    pub trigger: f32,
    pub primary: bool,
}
part!(Handheld {
    tool: false,
    hand: 0,
    trigger: 0.0,
    primary: false,
});

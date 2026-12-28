use crate::part;
use thrust_core::math::Vec3;

pub struct CharacterController {
    pub stature: f32,
    pub radius: f32,
    pub feet: f32,
    pub step_up: f32,
    pub slope: f32,
    pub snap: f32,
    pub gravity: f32,
    pub push_force: f32,
    pub kicks: bool,
    pub floor: Vec3,
    pub wall: Vec3,
    pub roof: bool,
    pub landed: f32,
}
part!(CharacterController {
    stature: 1.8,
    radius: 0.3,
    feet: 0.0,
    step_up: 0.35,
    slope: 50.0,
    snap: 0.25,
    gravity: 1.0,
    push_force: 200.0,
    kicks: false,
    floor: Vec3::ZERO,
    wall: Vec3::ZERO,
    roof: false,
    landed: 0.0,
});

pub struct CameraArm {
    pub target: String,
    pub above: f32,
    pub aside: f32,
    pub length: f32,
    pub radius: f32,
    pub lag: f32,
    pub made: bool,
    pub reach: f32,
}
part!(CameraArm {
    target: String::new(),
    above: 1.5,
    aside: 0.35,
    length: 3.3,
    radius: 0.16,
    lag: 0.15,
    made: false,
    reach: 0.0,
});

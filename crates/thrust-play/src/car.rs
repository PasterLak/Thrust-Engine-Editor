use crate::part;
use thrust_core::math::{Vec2, Vec3};

pub struct Car {
    pub size: Vec3,
    pub power: f32,
    pub fastest: f32,
    pub brake: f32,
    pub steer: f32,
    pub keys: bool,
    pub drive: f32,
    pub turn: f32,
    pub stop: bool,
    pub speed: f32,
    pub swerve: f32,
}
part!(Car {
    size: Vec3::new(1.8, 0.6, 4.0),
    power: 7.0,
    fastest: 30.0,
    brake: 9.0,
    steer: 32.0,
    keys: true,
    drive: 0.0,
    turn: 0.0,
    stop: false,
    speed: 0.0,
    swerve: 0.0,
});

pub struct Wheel {
    pub radius: f32,
    pub drives: bool,
    pub steers: bool,
    pub grip: f32,
    pub springs: f32,
    pub calm: f32,
    pub travel: f32,
    pub on_ground: bool,
    pub slip: f32,
    pub lift: f32,
    pub angle: f32,
    pub made: bool,
    pub rest: Vec3,
    pub rest_turn: Vec3,
}
part!(Wheel {
    radius: 0.35,
    drives: true,
    steers: false,
    grip: 1.1,
    springs: 2.0,
    calm: 0.5,
    travel: 0.15,
    on_ground: false,
    slip: 0.0,
    lift: 0.0,
    angle: 0.0,
    made: false,
    rest: Vec3::ZERO,
    rest_turn: Vec3::ZERO,
});

pub struct Chase {
    pub to: String,
    pub lag: f32,
    pub turns: bool,
    pub aims: bool,
    pub above: f32,
    pub bounded: bool,
    pub near_corner: Vec2,
    pub far_corner: Vec2,
    pub made: bool,
    pub rest: Vec3,
}
part!(Chase {
    to: String::new(),
    lag: 0.2,
    turns: true,
    aims: true,
    above: 1.0,
    bounded: false,
    near_corner: Vec2::splat(-50.0),
    far_corner: Vec2::splat(50.0),
    made: false,
    rest: Vec3::ZERO,
});

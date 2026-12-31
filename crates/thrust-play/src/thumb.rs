use crate::part;
use thrust_core::math::Vec2;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Does {
    Key,
    Stick,
    Look,
}
reflect!(
    enum Does {
        Key,
        Stick,
        Look,
    }
);

#[derive(Clone, PartialEq, Debug)]
pub struct Thumb {
    pub does: Does,
    pub key: String,
    pub speed: f32,
    pub always: bool,
    pub down: bool,
    pub way: Vec2,
}
part!(Thumb {
    does: Does::Key,
    key: String::from("Jump"),
    speed: 1.0,
    always: false,
    down: false,
    way: Vec2::ZERO,
});

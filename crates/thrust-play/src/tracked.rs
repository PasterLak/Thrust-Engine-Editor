use crate::part;
use thrust_core::math::Vec2;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Follows {
    Head,
    LeftHand,
    RightHand,
}
reflect!(
    enum Follows {
        Head,
        LeftHand,
        RightHand,
    }
);

pub struct Tracked {
    pub follows: Follows,
    pub seen: bool,
    pub trigger: f32,
    pub squeeze: f32,
    pub stick: Vec2,
    pub primary: bool,
    pub secondary: bool,
    pub shake: f32,
}
part!(Tracked {
    follows: Follows::RightHand,
    seen: false,
    trigger: 0.0,
    squeeze: 0.0,
    stick: Vec2::ZERO,
    primary: false,
    secondary: false,
    shake: 0.0,
});

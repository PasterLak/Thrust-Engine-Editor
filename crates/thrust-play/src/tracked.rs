use crate::part;
use thrust_core::math::Vec2;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Follows {
    Head,
    LeftHand,
    RightHand,
    LeftAim,
    RightAim,
    LeftPalm,
    RightPalm,
    LeftFinger,
    RightFinger,
}
reflect!(
    enum Follows {
        Head,
        LeftHand,
        RightHand,
        LeftAim,
        RightAim,
        LeftPalm,
        RightPalm,
        LeftFinger,
        RightFinger,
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
    pub menu: bool,
    pub bare: bool,
    pub shake: f32,
    pub beam: f32,
    pub finger: bool,
}
part!(Tracked {
    follows: Follows::RightHand,
    seen: false,
    trigger: 0.0,
    squeeze: 0.0,
    stick: Vec2::ZERO,
    primary: false,
    secondary: false,
    menu: false,
    bare: false,
    shake: 0.0,
    beam: 0.0,
    finger: false,
});

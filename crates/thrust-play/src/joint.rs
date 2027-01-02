use crate::part;
use std::collections::HashMap;
use std::sync::Arc;
use thrust_core::math::Vec3;
use thrust_ecs::Entity;
use thrust_reflect::reflect;

pub struct RopeLine {
    pub points: Vec<Vec3>,
    pub joined: Vec<bool>,
}

#[derive(Default)]
pub struct RopeLines(pub HashMap<Entity, Arc<RopeLine>>);
impl thrust_ecs::Resource for RopeLines {}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bond {
    Hinge,
    Slider,
    Pivot,
    Weld,
    Spring,
    Rope,
}
reflect!(
    enum Bond {
        Hinge,
        Slider,
        Pivot,
        Weld,
        Spring,
        Rope,
    }
);

impl Bond {
    pub fn is_strand(self) -> bool {
        matches!(self, Self::Spring | Self::Rope)
    }

    pub fn has_way(self) -> bool {
        matches!(self, Self::Hinge | Self::Slider)
    }
}

pub struct Joint {
    pub kind: Bond,
    pub to: String,
    pub here: Vec3,
    pub there: Vec3,
    pub axis: Vec3,
    pub limited: bool,
    pub low: f32,
    pub high: f32,
    pub motor: bool,
    pub speed: f32,
    pub force: f32,
    pub length: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub width: f32,
    pub lies: bool,
    pub color: Vec3,
    pub strength: f32,
    pub broken: bool,
    pub load: f32,
    pub turned: f32,
    pub made: bool,
    pub owner: u32,
    pub partner: u32,
    pub rest: Vec3,
    pub rest_turn: Vec3,
    pub reach: f32,
}
part!(Joint {
    kind: Bond::Hinge,
    to: String::new(),
    here: Vec3::ZERO,
    there: Vec3::ZERO,
    axis: Vec3::Y,
    limited: false,
    low: -90.0,
    high: 90.0,
    motor: false,
    speed: 90.0,
    force: 0.0,
    length: 0.0,
    stiffness: 60.0,
    damping: 1.0,
    width: 0.03,
    lies: false,
    color: Vec3::new(0.35, 0.3, 0.25),
    strength: 0.0,
    broken: false,
    load: 0.0,
    turned: 0.0,
    made: false,
    owner: 0,
    partner: 0,
    rest: Vec3::ZERO,
    rest_turn: Vec3::ZERO,
    reach: 0.0,
});

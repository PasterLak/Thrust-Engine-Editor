use crate::part;
use std::collections::HashMap;
use std::sync::Arc;
use thrust_core::math::Vec3;
use thrust_ecs::Entity;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Hung {
    Edge,
    Corners,
    Loose,
}
reflect!(
    enum Hung {
        Edge,
        Corners,
        Loose,
    }
);

pub struct Folds {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub step: u32,
}

#[derive(Default)]
pub struct Weaves(pub HashMap<Entity, Arc<Folds>>);
impl thrust_ecs::Resource for Weaves {}

pub struct Pinch {
    pub on: bool,
    pub reach: f32,
    pub near: bool,
    pub holds: bool,
    pub load: f32,
}
part!(Pinch {
    on: false,
    reach: 0.07,
    near: false,
    holds: false,
    load: 0.0,
});

pub struct Cloth {
    pub hoist: Vec3,
    pub edge: Vec3,
    pub fly: Vec3,
    pub cells_out: u32,
    pub cells_along: u32,
    pub weight: f32,
    pub bend: f32,
    pub pole: f32,
    pub wind: Vec3,
    pub turbulence: f32,
    pub reach: f32,
    pub hung: Hung,
    pub touches: bool,
    pub renew: bool,
}
part!(Cloth {
    hoist: Vec3::new(-0.5, 0.5, 0.0),
    edge: Vec3::NEG_Y,
    fly: Vec3::X,
    cells_out: 24,
    cells_along: 24,
    weight: 0.2,
    bend: 0.3,
    pole: 0.0,
    wind: Vec3::new(4.0, 0.0, 0.0),
    turbulence: 0.25,
    reach: 100.0,
    hung: Hung::Edge,
    touches: false,
    renew: false,
});

impl Cloth {
    pub fn is_solid(&self) -> bool {
        self.touches || self.hung != Hung::Edge
    }
}

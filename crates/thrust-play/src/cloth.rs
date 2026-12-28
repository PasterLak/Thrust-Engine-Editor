use crate::part;
use thrust_core::math::Vec3;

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
});

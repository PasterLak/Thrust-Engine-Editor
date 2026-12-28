use crate::part;
use thrust_core::math::Vec3;

pub struct Plume {
    pub playing: bool,
    pub reach: f32,
    pub radius: f32,
    pub widening: f32,
    pub speed: f32,
    pub lean: f32,
    pub puffs: f32,
    pub density: f32,
    pub color: Vec3,
    pub flame: f32,
    pub glow: f32,
}
part!(Plume {
    playing: true,
    reach: 10.0,
    radius: 0.2,
    widening: 0.15,
    speed: 1.15,
    lean: 1.0,
    puffs: 0.3,
    density: 1.0,
    color: Vec3::new(0.91, 0.92, 0.94),
    flame: 0.0,
    glow: 0.0,
});

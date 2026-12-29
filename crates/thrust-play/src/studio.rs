use crate::resource;
use thrust_core::math::Vec3;

#[derive(Clone, PartialEq, Debug)]
pub struct Studio {
    pub on: bool,
    pub back: Vec3,
    pub around: f32,
    pub light: f32,
    pub light_from: Vec3,
    pub lamps: f32,
    pub haze: f32,
    pub haze_color: Vec3,
    pub haze_from: f32,
    pub middle: Vec3,
    pub pit_glow: f32,
    pub shadow_glow: f32,
    pub beam: f32,
    pub beam_color: Vec3,
    pub beam_from: Vec3,
    pub beam_height: f32,
}
resource!(Studio {
    on: false,
    back: Vec3::splat(0.95),
    around: 0.6,
    light: 1.2,
    light_from: Vec3::new(0.3, 1.0, 0.2),
    lamps: 1.0,
    haze: 0.0,
    haze_color: Vec3::splat(0.92),
    haze_from: 0.0,
    middle: Vec3::ZERO,
    pit_glow: 0.0,
    shadow_glow: 0.03,
    beam: 0.0,
    beam_color: Vec3::splat(0.5),
    beam_from: Vec3::ZERO,
    beam_height: 100.0,
});

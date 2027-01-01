use crate::resource;
use thrust_core::math::{Vec2, Vec3};

#[derive(Clone, PartialEq, Debug)]
pub struct Indoors {
    pub sky: Vec3,
    pub moon: Vec3,
    pub beam: String,
    pub vignette: f32,
    pub grain: f32,
    pub saturation: f32,
    pub bloom: f32,
    pub bloom_from: f32,
    pub dust: Vec3,
    pub dust_at: Vec2,
    pub glitter: f32,
    pub fog_at: f32,
    pub fog: f32,
    pub heat_at: Vec3,
    pub heat: f32,
    pub fringe: f32,
    pub relief: f32,
    pub eyes: Vec2,
}
resource!(Indoors {
    sky: Vec3::ZERO,
    moon: Vec3::ZERO,
    beam: String::new(),
    vignette: 0.0,
    grain: 0.0,
    saturation: 1.0,
    bloom: 0.12,
    bloom_from: 1.1,
    dust: Vec3::ZERO,
    dust_at: Vec2::splat(0.5),
    glitter: 0.0,
    fog_at: 0.0,
    fog: 0.0,
    heat_at: Vec3::ZERO,
    heat: 0.0,
    fringe: 0.0,
    relief: 0.02,
    eyes: Vec2::ONE,
});

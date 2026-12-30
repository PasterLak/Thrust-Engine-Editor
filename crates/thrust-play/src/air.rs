use crate::resource;
use thrust_core::math::Vec3;

#[derive(Clone, PartialEq, Debug)]
pub struct Air {
    pub on: bool,
    pub color: Vec3,
    pub density: f32,
    pub haze: f32,
    pub around_color: Vec3,
    pub around: f32,
    pub light_color: Vec3,
    pub light: f32,
    pub light_from: Vec3,
    pub exposure: f32,
}
resource!(Air {
    on: false,
    color: Vec3::new(0.1, 0.12, 0.15),
    density: 0.005,
    haze: 0.0,
    around_color: Vec3::new(0.45, 0.5, 0.6),
    around: 0.3,
    light_color: Vec3::ONE,
    light: 1.0,
    light_from: Vec3::new(0.3, 1.0, 0.2),
    exposure: 1.0,
});

use crate::part;
use thrust_core::math::Vec3;

#[derive(Clone, PartialEq, Debug)]
pub struct Outline {
    pub on: bool,
    pub color: Vec3,
    pub width: f32,
}
part!(Outline {
    on: true,
    color: Vec3::new(1.0, 0.75, 0.2),
    width: 0.02,
});

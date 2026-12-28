use crate::{Shape, part};
use thrust_core::math::Vec3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Collider {
    pub shape: Shape,
    pub offset: Vec3,
    pub rotation: Vec3,
    pub size: Vec3,
}
part!(Collider {
    shape: Shape::Box,
    offset: Vec3::ZERO,
    rotation: Vec3::ZERO,
    size: Vec3::ONE,
});

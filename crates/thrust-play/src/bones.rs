use crate::part;
use thrust_core::math::{Affine3A, Quat, Vec3};
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bone {
    pub place: Vec3,
    pub turn: Quat,
    pub scale: Vec3,
}
reflect!(struct Bone { place, turn, scale });

impl Default for Bone {
    fn default() -> Self {
        Self {
            place: Vec3::ZERO,
            turn: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Bone {
    pub fn of(matrix: Affine3A) -> Self {
        let (scale, turn, place) = matrix.to_scale_rotation_translation();
        Self { place, turn, scale }
    }

    pub fn matrix(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(self.scale, self.turn, self.place)
    }
}

pub struct Bones {
    pub list: Vec<Bone>,
}
part!(Bones { list: Vec::new() });

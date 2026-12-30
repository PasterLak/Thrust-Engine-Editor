use crate::part;
use thrust_core::math::{Affine3A, Quat, Vec3};
use thrust_ecs::Resource;

pub const FINGER_JOINTS: usize = 26;
const FIRST: [usize; 5] = [2, 7, 12, 17, 22];
const BENDS: [f32; 3] = [1.4, 1.7, 1.0];
const THUMB_BENDS: [f32; 3] = [0.3, 0.45, 0.8];

pub struct Fingers {
    pub left: bool,
    pub thumb: f32,
    pub index: f32,
    pub middle: f32,
    pub ring: f32,
    pub little: f32,
    pub real: bool,
    pub seen: bool,
}
part!(Fingers {
    left: false,
    thumb: 0.2,
    index: 0.18,
    middle: 0.24,
    ring: 0.28,
    little: 0.32,
    real: true,
    seen: false,
});

#[derive(Default)]
pub struct RealFingers(pub [Option<[Affine3A; FINGER_JOINTS]>; 2]);
impl Resource for RealFingers {}

impl Fingers {
    pub fn bones(&self, rest: &[Affine3A], real: Option<&RealFingers>) -> Vec<Affine3A> {
        if rest.len() < FINGER_JOINTS {
            return Vec::new();
        }
        let real = real.filter(|_| self.real);
        if let Some(joints) = real.and_then(|real| real.0[usize::from(!self.left)].as_ref()) {
            let pairs = joints.iter().zip(rest);
            return pairs.map(|(now, rest)| *now * rest.inverse()).collect();
        }
        let mut now = rest[..FINGER_JOINTS].to_vec();
        let curls = [self.thumb, self.index, self.middle, self.ring, self.little];
        for (finger, curl) in curls.into_iter().enumerate() {
            let bends = if finger == 0 { THUMB_BENDS } else { BENDS };
            let start = FIRST[finger];
            let curl = if curl.is_finite() {
                curl.clamp(-0.3, 1.2)
            } else {
                0.0
            };
            let mut angle = 0.0;
            for (joint, bend) in (start..start + 3).zip(bends) {
                angle -= bend * curl;
                let turn = Affine3A::from_quat(Quat::from_rotation_x(angle));
                now[joint].matrix3 = rest[joint].matrix3 * turn.matrix3;
                let step = rest[joint]
                    .inverse()
                    .transform_point3(rest[joint + 1].translation.into());
                let place: Vec3 = now[joint].transform_point3(step);
                now[joint + 1].translation = place.into();
                now[joint + 1].matrix3 = rest[joint + 1].matrix3 * turn.matrix3;
            }
        }
        now.iter()
            .zip(rest)
            .map(|(now, rest)| *now * rest.inverse())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rest() -> Vec<Affine3A> {
        (0..FINGER_JOINTS)
            .map(|joint| {
                let finger = if joint < 6 { 0 } else { (joint - 6) / 5 + 1 };
                let along = if joint < 6 { joint } else { (joint - 6) % 5 };
                Affine3A::from_translation(Vec3::new(finger as f32 * 0.02, 0.0, along as f32 * -0.03))
            })
            .collect()
    }

    #[test]
    fn a_curled_finger_bends_down_and_keeps_its_length() {
        let rest = rest();
        let own = Fingers {
            index: 0.8,
            middle: 0.0,
            ..Fingers::default()
        };
        let bones = own.bones(&rest, None);
        let now: Vec<Vec3> = bones
            .iter()
            .zip(&rest)
            .map(|(bone, rest)| (*bone * *rest).translation.into())
            .collect();
        assert!(now[10].y < -0.02, "{}", now[10]);
        assert!((now[9].distance(now[10]) - 0.03).abs() < 1e-5);
        assert!(now[15].abs_diff_eq(rest[15].translation.into(), 1e-6));
        assert!(own.bones(&rest[..4], None).is_empty());
    }

    #[test]
    fn real_fingers_win_over_bent_ones() {
        let rest = rest();
        let lifted = Affine3A::from_translation(Vec3::Y);
        let joints: [Affine3A; FINGER_JOINTS] = std::array::from_fn(|joint| lifted * rest[joint]);
        let real = RealFingers([None, Some(joints)]);
        let bones = Fingers::default().bones(&rest, Some(&real));
        assert!(bones[8].abs_diff_eq(lifted, 1e-5));
        let own = Fingers {
            real: false,
            ..Fingers::default()
        };
        assert!(!own.bones(&rest, Some(&real))[8].abs_diff_eq(lifted, 0.1));
    }
}

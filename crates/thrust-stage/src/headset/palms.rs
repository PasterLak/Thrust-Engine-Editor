use thrust_core::math::{Affine3A, Mat3, Quat, Vec3};
use thrust_core::{Pose, Result};
use thrust_ecs::World;
use thrust_play::{FINGER_JOINTS, Fingers, RealFingers};
use thrust_xr::{Head, Side, palm_of_grip};

const DROOP: f32 = 0.22;
const GRASP: f32 = 0.027;
const BEHIND: f32 = 0.022;
const HOLD: Vec3 = Vec3::new(0.0, 0.0, -0.012);
const FLAT: f32 = 0.05;
const FINGER: Vec3 = Vec3::new(0.0, 0.0, -0.045);
const INDEX_TIP: usize = 10;

fn matrix(pose: Pose) -> Affine3A {
    Affine3A::from_rotation_translation(pose.rotation, pose.position)
}

pub(super) fn palm(head: &Head, hand: usize) -> Option<Pose> {
    let own = &head.hands[hand];
    if let Some(joints) = own.joints.filter(|_| own.bare) {
        return Some(joints[0]);
    }
    let grip = own.grip?;
    let (side, sign) = if hand == 0 {
        (Side::Left, -1.0)
    } else {
        (Side::Right, 1.0)
    };
    let straight = palm_of_grip(side, grip);
    let up = straight.rotation * Vec3::Y;
    let ahead = own.aim.map(|aim| aim.rotation * Vec3::NEG_Z);
    let ahead = ahead.map(|ahead| ahead.reject_from_normalized(up));
    let Some(ahead) = ahead.filter(|ahead| ahead.length_squared() > FLAT) else {
        return Some(straight);
    };
    let back = -(Quat::from_axis_angle(up, -sign * DROOP) * ahead.normalize());
    Some(Pose {
        position: grip.position + grip.rotation * HOLD + up * GRASP + back * BEHIND,
        rotation: Quat::from_mat3(&Mat3::from_cols(up.cross(back), up, back)).normalize(),
    })
}

pub(super) fn finger(head: &Head, hand: usize) -> Option<Pose> {
    let own = &head.hands[hand];
    if let Some(joints) = own.joints.filter(|_| own.bare) {
        return Some(joints[INDEX_TIP]);
    }
    own.aim.map(|aim| Pose {
        position: aim.position + aim.rotation * FINGER,
        rotation: aim.rotation,
    })
}

pub(super) fn tell(world: &mut World, head: &Head) -> Result<()> {
    let real = [0, 1].map(|hand: usize| {
        let own = &head.hands[hand];
        let joints = own.joints.filter(|_| own.bare)?;
        let back = matrix(joints[0]).inverse();
        Some(std::array::from_fn::<_, FINGER_JOINTS, _>(|joint| {
            back * matrix(joints[joint])
        }))
    });
    let seen = real.each_ref().map(Option::is_some);
    world.insert_resource(RealFingers(real));
    for entity in crate::widgets::all::<Fingers>(world)? {
        if let Some(mut own) = world.get_mut::<Fingers>(entity) {
            own.seen = own.real && seen[usize::from(!own.left)];
        }
    }
    Ok(())
}

use crate::eye::{matrix_of, places};
use crate::physics::Physics;
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
use thrust_play::{CameraArm, Name, Place, is_exactly};

const THIN: f32 = 0.01;

pub fn step(world: &mut World, physics: &Physics, delta: f32) -> Result<()> {
    let mut query = world.query::<(Entity, &CameraArm), ()>()?;
    let found = query.on(world)?;
    let arms: Vec<_> = found
        .iter()
        .filter(|(_, arm)| !arm.target.is_empty())
        .map(|(entity, arm)| (entity, arm.target.clone()))
        .collect();
    if arms.is_empty() {
        return Ok(());
    }
    let known = places(world)?;
    let mut names = world.query::<(Entity, &Name), ()>()?;
    let names: Vec<_> = names.on(world)?.iter().map(|(entity, _)| entity).collect();
    for (entity, to) in arms {
        let mut named = names.iter().copied();
        let Some(target) = named.find(|own| *own != entity && is_exactly(world, *own, &to)) else {
            continue;
        };
        let middle = Vec3::from(matrix_of(world, &known, target).translation);
        let own = matrix_of(world, &known, entity);
        let (_, turn, _) = own.to_scale_rotation_translation();
        let above = world
            .get::<Place>(entity)
            .map(|place| own * place.matrix().inverse());
        let Some((above, mut arm)) = above.zip(world.get_mut::<CameraArm>(entity)) else {
            continue;
        };
        let radius = arm.radius.max(THIN);
        let neck = middle + Vec3::Y * arm.above;
        let side = turn * Vec3::X * arm.aside;
        let pivot = neck + side * physics.free_way(target, radius, [neck, neck + side]);
        let whole = arm.length.max(0.0);
        let back = turn * Vec3::Z * whole;
        let free = whole * physics.free_way(target, radius, [pivot, pivot + back]);
        arm.reach = if !arm.made || free < arm.reach || arm.lag < 1e-3 {
            free
        } else {
            free + (arm.reach - free) * (-delta / arm.lag).exp()
        };
        arm.made = true;
        let spot = pivot + turn * Vec3::Z * arm.reach;
        drop_at(world, entity, above.inverse().transform_point3(spot));
    }
    Ok(())
}

fn drop_at(world: &mut World, entity: Entity, spot: Vec3) {
    if let Some(mut place) = world.get_mut::<Place>(entity) {
        place.position = spot;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

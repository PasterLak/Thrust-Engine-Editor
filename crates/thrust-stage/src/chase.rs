use crate::eye::{matrix_of, places};
use std::f32::consts::{PI, TAU};
use thrust_core::Result;
use thrust_core::math::{Quat, Vec2, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::{Chase, Name, Place, Space, is_exactly};

fn heading(forward: Vec3) -> Quat {
    if forward.x.hypot(forward.z) < 1e-3 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_y((-forward.x).atan2(-forward.z))
}

fn looking(way: Vec3) -> Vec3 {
    let up = way.y.atan2(way.x.hypot(way.z)).to_degrees();
    Vec3::new(up, (-way.x).atan2(-way.z).to_degrees(), 0.0)
}

fn nearer(from: f32, to: f32, share: f32) -> f32 {
    let way = (to - from).to_radians();
    let way = (way + PI).rem_euclid(TAU) - PI;
    from + way.to_degrees() * share
}

pub fn step(world: &mut World, delta: f32) -> Result<()> {
    let mut query = world.query::<(Entity, &Chase), ()>()?;
    let found = query.on(world)?;
    let found: Vec<_> = found
        .iter()
        .filter(|(_, chase)| !chase.to.is_empty())
        .map(|(entity, chase)| (entity, chase.to.clone()))
        .collect();
    if found.is_empty() {
        return Ok(());
    }
    let flat = world.resource::<Space>().is_some_and(|space| space.flat);
    let known = places(world)?;
    let mut names = world.query::<(Entity, &Name), ()>()?;
    let names: Vec<_> = names.on(world)?.iter().map(|(entity, _)| entity).collect();
    let targets: Vec<_> = found
        .iter()
        .map(|(entity, to)| {
            let mut named = names.iter().copied();
            named.find(|own| own != entity && is_exactly(world, *own, to))
        })
        .collect();
    for ((entity, _), target) in found.into_iter().zip(targets) {
        let Some(target) = target else { continue };
        let target = matrix_of(world, &known, target);
        let own = matrix_of(world, &known, entity);
        let (middle, from) = (Vec3::from(target.translation), Vec3::from(own.translation));
        let above = world
            .get::<Place>(entity)
            .map(|place| own * place.matrix().inverse());
        let Some(above) = above else { continue };
        let Some(mut chase) = world.get_mut::<Chase>(entity) else {
            continue;
        };
        let turn = if chase.turns && !flat {
            heading(target.transform_vector3(Vec3::NEG_Z))
        } else {
            Quat::IDENTITY
        };
        if !chase.made {
            (chase.made, chase.rest) = (true, turn.inverse() * (from - middle));
        }
        let share = if chase.lag > 1e-3 {
            1.0 - (-delta / chase.lag).exp()
        } else {
            1.0
        };
        let mut wanted = middle + turn * chase.rest;
        if chase.bounded {
            let (low, high) = (
                chase.near_corner.min(chase.far_corner),
                chase.near_corner.max(chase.far_corner),
            );
            let level = if flat {
                wanted.truncate()
            } else {
                Vec2::new(wanted.x, wanted.z)
            };
            let level = level.clamp(low, high);
            wanted = if flat {
                level.extend(wanted.z)
            } else {
                Vec3::new(level.x, wanted.y, level.y)
            };
        }
        let mut next = from.lerp(wanted, share);
        if flat {
            next.z = from.z;
        }
        let way = middle + Vec3::Y * chase.above - next;
        let aims = chase.aims && !flat && way.length() > 1e-3;
        let Some(mut place) = world.get_mut::<Place>(entity) else {
            continue;
        };
        place.position = above.inverse().transform_point3(next);
        if aims {
            let wish = looking(above.inverse().transform_vector3(way));
            let share = (share * 2.0).min(1.0);
            let old = place.rotation;
            place.rotation = Vec3::new(
                nearer(old.x, wish.x, share),
                nearer(old.y, wish.y, share),
                nearer(old.z, 0.0, share),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use thrust_ecs::WorldLimits;

    fn scene(chase: Chase, flat: bool) -> (World, Entity, Entity) {
        let mut world = World::new(WorldLimits::default());
        world.insert_resource(Space {
            flat,
            ..Space::default()
        });
        let name = Name { text: "Car".into() };
        let target = world.spawn((Place::default(), name)).unwrap();
        let own = Chase {
            to: "Car".into(),
            ..chase
        };
        let camera = world.spawn((Place::at(Vec3::new(0.0, 3.0, 8.0)), own)).unwrap();
        step(&mut world, 0.02).unwrap();
        (world, target, camera)
    }

    #[test]
    fn a_camera_stays_behind_and_looks_at_its_thing() {
        let (mut world, target, camera) = scene(Chase::default(), false);
        *world.get_mut::<Place>(target).unwrap() = Place {
            position: Vec3::new(20.0, 0.0, 0.0),
            rotation: Vec3::Y * 90.0,
            ..Place::default()
        };
        (0..200).for_each(|_| step(&mut world, 0.02).unwrap());
        let place = world.get::<Place>(camera).unwrap();
        assert!(
            place.position.distance(Vec3::new(28.0, 3.0, 0.0)) < 0.01,
            "{}",
            place.position
        );
        assert!(place.forward().dot(Vec3::new(-8.0, -2.0, 0.0).normalize()) > 0.999);
    }

    #[test]
    fn a_flat_camera_keeps_within_its_bounds() {
        let chase = Chase {
            bounded: true,
            far_corner: Vec2::new(5.0, 50.0),
            ..Chase::default()
        };
        let (mut world, target, camera) = scene(chase, true);
        world.get_mut::<Place>(target).unwrap().position = Vec3::new(20.0, 2.0, 0.0);
        (0..200).for_each(|_| step(&mut world, 0.02).unwrap());
        let place = world.get::<Place>(camera).unwrap();
        assert!(
            place.position.distance(Vec3::new(5.0, 5.0, 8.0)) < 0.01,
            "{}",
            place.position
        );
        assert_eq!(place.rotation, Vec3::ZERO);
    }
}

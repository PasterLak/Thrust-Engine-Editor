use crate::sound::Ear;
use std::sync::Arc;
use thrust_core::math::{Affine3A, Mat3, Quat, Vec3, Vec3A};
use thrust_core::{QuickMap, Result};
use thrust_ecs::{Entity, World};
use thrust_play::blocks::{Moment, known_ids};
use thrust_play::{Camera, Place, Thing};

pub use thrust_play::blocks::Known;

const DEEPEST: usize = 32;

#[derive(Clone, Copy, PartialEq)]
pub struct Eye {
    pub from: Vec3,
    pub forward: Vec3,
    pub angle: f32,
    pub lean: Option<f32>,
}

impl Eye {
    pub fn flat(height: f32) -> Self {
        let angle = 60f32.to_radians();
        Self {
            from: Vec3::Z * (height * 0.5 / (angle * 0.5).tan()),
            forward: Vec3::NEG_Z,
            angle,
            lean: None,
        }
    }

    pub fn turn(&self) -> Option<Quat> {
        let (sin, cos) = self.lean?.sin_cos();
        let level = level_right(self.forward);
        let right = level * cos + level.cross(self.forward) * sin;
        let axes = Mat3::from_cols(right, right.cross(self.forward), -self.forward);
        Some(Quat::from_mat3(&axes).normalize())
    }

    pub fn ear(&self) -> Ear {
        Ear {
            from: self.from,
            forward: self.forward,
            right: self
                .turn()
                .map_or_else(|| level_right(self.forward), |turn| turn * Vec3::X),
        }
    }
}

fn level_right(forward: Vec3) -> Vec3 {
    forward.cross(Vec3::Y).normalize_or(Vec3::X)
}

fn lean_of(matrix: &Affine3A, forward: Vec3) -> f32 {
    let right = Vec3::from(matrix.matrix3 * Vec3A::X).reject_from(forward);
    let level = level_right(forward);
    right.dot(level.cross(forward)).atan2(right.dot(level))
}

pub fn matrix_of(world: &World, places: &Known, entity: Entity) -> Affine3A {
    let own = |entity| {
        world
            .get::<Place>(entity)
            .map_or(Affine3A::IDENTITY, Place::matrix)
    };
    let mut matrix = own(entity);
    let mut above = world.get::<Thing>(entity).map_or(0, |thing| thing.parent);
    for _ in 0..DEEPEST {
        let Some(parent) = places.get(&above).filter(|_| above != 0) else {
            break;
        };
        matrix = own(*parent) * matrix;
        above = world.get::<Thing>(*parent).map_or(0, |thing| thing.parent);
    }
    matrix
}

#[derive(Default)]
pub struct Above(QuickMap<u32, Affine3A>);

impl Above {
    pub fn matrix(&mut self, world: &World, places: &Known, entity: Entity) -> Affine3A {
        let own = world.get::<Place>(entity);
        let own = own.map_or(Affine3A::IDENTITY, Place::matrix);
        let parent = world.get::<Thing>(entity).map_or(0, |thing| thing.parent);
        if parent == 0 {
            return own;
        }
        let above = self.0.entry(parent).or_insert_with(|| {
            let parent = places.get(&parent);
            parent.map_or(Affine3A::IDENTITY, |parent| matrix_of(world, places, *parent))
        });
        *above * own
    }
}

pub fn places(world: &mut World) -> Result<Arc<Known>> {
    Ok(known_ids(world))
}

fn active(world: &mut World) -> Result<Option<(Entity, f32, f32, bool)>> {
    let mut query = world.query::<(Entity, &Camera), ()>()?;
    let cameras = query.on(world)?;
    let active = cameras.iter().find(|(_, camera)| camera.active);
    Ok(active.map(|(entity, camera)| (entity, camera.angle, camera.height, camera.tilts)))
}

pub fn camera_height(world: &mut World) -> Result<Option<(Eye, f32)>> {
    let Some((entity, angle, height, tilts)) = active(world)? else {
        return Ok(None);
    };
    let known = places(world)?;
    let matrix = matrix_of(world, &known, entity);
    let mut eye = through(matrix, angle);
    eye.lean = tilts.then(|| lean_of(&matrix, eye.forward));
    let swing = world
        .resource::<Moment>()
        .map_or(Vec3::ZERO, |moment| moment.swing());
    if swing != Vec3::ZERO {
        eye.from += matrix.to_scale_rotation_translation().1 * swing;
    }
    Ok(Some((eye, height)))
}

pub fn through(matrix: Affine3A, angle: f32) -> Eye {
    Eye {
        from: matrix.translation.into(),
        forward: Vec3::from(matrix.matrix3 * Vec3A::NEG_Z).normalize_or(Vec3::NEG_Z),
        angle: angle.clamp(5.0, 150.0).to_radians(),
        lean: None,
    }
}

pub fn camera(world: &mut World) -> Result<Option<Eye>> {
    Ok(camera_height(world)?.map(|(eye, _)| eye))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leaning_eye_keeps_the_whole_turn_even_upside_down() {
        for (x, y, z) in [
            (0.3, 1.0, 0.7),
            (1.55, 0.2, -2.9),
            (-1.2, 3.0, 3.1),
            (0.0, 0.0, 0.0),
        ] {
            let turn = Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z);
            let matrix = Affine3A::from_quat(turn);
            let mut eye = through(matrix, 60.0);
            assert_eq!(eye.turn(), None);
            eye.lean = Some(lean_of(&matrix, eye.forward));
            let seen = eye.turn().unwrap();
            assert!(seen.angle_between(turn) < 0.01, "{seen} is not {turn}");
        }
    }
}

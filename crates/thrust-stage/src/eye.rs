use crate::sound::Ear;
use std::collections::HashMap;
use thrust_core::Result;
use thrust_core::math::{Affine3A, Vec3, Vec3A};
use thrust_ecs::{Entity, World};
use thrust_play::{Camera, Place, Thing};

const DEEPEST: usize = 32;

#[derive(Clone, Copy, PartialEq)]
pub struct Eye {
    pub from: Vec3,
    pub forward: Vec3,
    pub angle: f32,
}

impl Eye {
    pub fn flat(height: f32) -> Self {
        let angle = 60f32.to_radians();
        Self {
            from: Vec3::Z * (height * 0.5 / (angle * 0.5).tan()),
            forward: Vec3::NEG_Z,
            angle,
        }
    }

    pub fn ear(&self) -> Ear {
        Ear {
            from: self.from,
            right: self.forward.cross(Vec3::Y).normalize_or(Vec3::X),
        }
    }
}

pub fn matrix_of(world: &World, places: &HashMap<u32, Entity>, entity: Entity) -> Affine3A {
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

pub fn places(world: &mut World) -> Result<HashMap<u32, Entity>> {
    let mut found = HashMap::new();
    let mut query = world.query::<(Entity, &Thing), ()>()?;
    for (entity, thing) in query.on(world)?.iter() {
        if thing.id != 0 {
            found.insert(thing.id, entity);
        }
    }
    Ok(found)
}

fn active(world: &mut World) -> Result<Option<(Entity, f32, f32)>> {
    let mut query = world.query::<(Entity, &Camera), ()>()?;
    let cameras = query.on(world)?;
    let active = cameras.iter().find(|(_, camera)| camera.active);
    Ok(active.map(|(entity, camera)| (entity, camera.angle, camera.height)))
}

pub fn camera_height(world: &mut World) -> Result<Option<(Eye, f32)>> {
    let Some((entity, angle, height)) = active(world)? else {
        return Ok(None);
    };
    let known = places(world)?;
    let matrix = matrix_of(world, &known, entity);
    Ok(Some((through(matrix, angle), height)))
}

pub fn through(matrix: Affine3A, angle: f32) -> Eye {
    Eye {
        from: matrix.translation.into(),
        forward: Vec3::from(matrix.matrix3 * Vec3A::NEG_Z).normalize_or(Vec3::NEG_Z),
        angle: angle.clamp(5.0, 150.0).to_radians(),
    }
}

pub fn camera(world: &mut World) -> Result<Option<Eye>> {
    Ok(camera_height(world)?.map(|(eye, _)| eye))
}

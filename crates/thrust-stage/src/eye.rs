use crate::sound::Ear;
use thrust_core::math::{Affine3A, Vec3, Vec3A};
use thrust_core::{QuickMap, Result};
use thrust_ecs::{Entity, World};
use thrust_play::blocks::Moment;
use thrust_play::{Camera, Place, Thing};

pub type Known = QuickMap<u32, Entity>;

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

pub fn places(world: &mut World) -> Result<Known> {
    let mut found = Known::with_capacity_and_hasher(world.len(), Default::default());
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
    let mut eye = through(matrix, angle);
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
    }
}

pub fn camera(world: &mut World) -> Result<Option<Eye>> {
    Ok(camera_height(world)?.map(|(eye, _)| eye))
}

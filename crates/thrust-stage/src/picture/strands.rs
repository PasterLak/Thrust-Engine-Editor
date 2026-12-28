use super::key::Key;
use super::{Actor, Show};
use crate::strands::{Strand, strands};
use std::collections::HashMap;
use thrust_core::Result;
use thrust_core::math::{Affine3A, Quat, Vec3};
use thrust_ecs::{Entity, World};
use thrust_gl::{Instance, Motion, Visibility};
use thrust_play::{Look, Shape};

const OVERLAP: f32 = 0.3;

fn look_of(strand: &Strand) -> Look {
    let (roughness, metal) = if strand.coil { (0.35, 1.0) } else { (0.85, 0.0) };
    Look {
        shape: Shape::Cylinder,
        color: strand.color,
        roughness,
        metal,
        ..Look::default()
    }
}

fn piece(from: Vec3, to: Vec3, width: f32) -> Affine3A {
    let way = to - from;
    let length = way.length().max(1e-4);
    Affine3A::from_scale_rotation_translation(
        Vec3::new(width, length + width * OVERLAP, width),
        Quat::from_rotation_arc(Vec3::Y, way.normalize_or(Vec3::Y)),
        (from + to) * 0.5,
    )
}

impl Show {
    fn cut(&mut self, pieces: Vec<Actor>) -> Result<()> {
        pieces.iter().try_for_each(|actor| self.drop_actor(actor))
    }

    pub(super) fn stretch(&mut self, world: &mut World, places: &HashMap<u32, Entity>) -> Result<()> {
        let shown = strands(world, places, false)?;
        let mut old = std::mem::take(&mut self.strands);
        for strand in shown {
            let look = look_of(&strand);
            let pairs = strand.points.iter().zip(strand.points.iter().skip(1));
            let matrices = pairs.map(|(from, to)| piece(*from, *to, strand.width));
            let mut pieces = old.remove(&strand.entity).unwrap_or_default();
            let fits = pieces.len() + 1 == strand.points.len()
                && pieces.first().is_some_and(|actor| actor.key.fits(&look, 0));
            if fits {
                for (actor, matrix) in pieces.iter_mut().zip(matrices) {
                    if actor.matrix != matrix {
                        actor.matrix = matrix;
                        self.renderer.guide(actor.instance, Some(matrix));
                    }
                }
            } else {
                let mut fresh = Vec::new();
                for matrix in matrices {
                    let key = Key::of(&look, 0);
                    let (mesh, _) = self.draw(&look, key.clone())?;
                    let instance = self.renderer.add_instance(&Instance {
                        mesh,
                        transform: matrix,
                        visibility: Visibility::Solid,
                        motion: Motion::Guided,
                    })?;
                    self.renderer.guide(instance, Some(matrix));
                    fresh.push(Actor {
                        key,
                        instance,
                        matrix,
                        guided: true,
                        seen: 0,
                    });
                }
                self.cut(std::mem::replace(&mut pieces, fresh))?;
            }
            self.strands.insert(strand.entity, pieces);
        }
        old.into_values().try_for_each(|pieces| self.cut(pieces))
    }
}

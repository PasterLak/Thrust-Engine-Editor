use super::Show;
use crate::finish::linear;
use std::collections::HashMap;
use thrust_asset::{Mesh, Vertex, encode_normal};
use thrust_core::math::{Affine3A, Vec3};
use thrust_core::{QuickMap, Result};
use thrust_ecs::{Entity, World};
use thrust_gl::{Instance, Material, MaterialFlags, Motion, SceneMesh, Visibility};
use thrust_play::{Look, Outline, Place, Shape};
use thrust_scene::{InstanceId, MaterialId, MeshId};

const MOST: usize = 64;
const SAME: f32 = 2e4;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    shape: Shape,
    model: String,
    numbers: [u32; 4],
}

struct Shell {
    mesh: MeshId,
    material: MaterialId,
    users: usize,
}

struct Ring {
    key: Key,
    instance: InstanceId,
    matrix: Affine3A,
}

#[derive(Default)]
pub(super) struct Outlines {
    shells: HashMap<Key, Shell>,
    rings: QuickMap<Entity, Ring>,
}

impl Outlines {
    pub fn clear(&mut self) {
        self.shells.clear();
        self.rings.clear();
    }
}

fn worn(look: &Look) -> Look {
    Look {
        shape: look.shape,
        model: look.model.clone(),
        ..Look::default()
    }
}

fn key(look: &Look, outline: &Outline, matrix: &Affine3A) -> Key {
    let size = matrix.to_scale_rotation_translation().0.abs().max_element();
    let width = outline.width.max(0.0) / size.max(1e-4);
    let [red, green, blue] = outline.color.to_array();
    Key {
        shape: look.shape,
        model: look.model.clone(),
        numbers: [red, green, blue, width].map(f32::to_bits),
    }
}

fn shell<'a>(meshes: impl Iterator<Item = &'a Mesh>, width: f32) -> Mesh {
    let mut slots: HashMap<[i32; 3], u32> = HashMap::new();
    let (mut places, mut normals, mut indices) = (Vec::<Vec3>::new(), Vec::new(), Vec::new());
    for mesh in meshes {
        for corners in mesh.indices.as_chunks::<3>().0 {
            let ids = corners.map(|corner| {
                let position = mesh.vertices[corner as usize].position;
                let slot = position.map(|value| (value * SAME).round() as i32);
                *slots.entry(slot).or_insert_with(|| {
                    places.push(position.into());
                    normals.push(Vec3::ZERO);
                    places.len() as u32 - 1
                })
            });
            let [a, b, c] = ids.map(|id| places[id as usize]);
            let normal = (b - a).cross(c - a).normalize_or_zero();
            let sides = [[b - a, c - a], [c - b, a - b], [a - c, b - c]];
            for (id, [from, to]) in ids.iter().zip(sides) {
                let angle = if from == Vec3::ZERO || to == Vec3::ZERO {
                    0.0
                } else {
                    from.angle_between(to)
                };
                normals[*id as usize] += normal * angle;
            }
            indices.extend(ids);
        }
    }
    let vertices = places.iter().zip(&normals).map(|(place, normal)| {
        let normal = normal.normalize_or(Vec3::Y);
        Vertex {
            position: (*place + normal * width).to_array(),
            normal: encode_normal(normal.to_array()),
            uv: [0.0; 2],
        }
    });
    Mesh {
        vertices: vertices.collect(),
        indices,
    }
}

impl Show {
    pub(super) fn draw_outlines(&mut self, world: &mut World, places: &crate::eye::Known) -> Result<()> {
        let mut query = world.query::<(Entity, &Outline, &Look, &Place), ()>()?;
        let found = query.on(world)?;
        let wanted = found.iter().filter(|(_, own, look, _)| own.on && !look.hidden);
        let wanted: Vec<_> = wanted
            .map(|(entity, own, look, _)| (entity, own.clone(), worn(look)))
            .collect();
        if wanted.is_empty() && self.outlines.rings.is_empty() {
            return Ok(());
        }
        let mut old = std::mem::take(&mut self.outlines.rings);
        let mut above = crate::eye::Above::default();
        for (entity, own, look) in wanted {
            if look.shape == Shape::Model && !self.models.contains_key(&look.model) {
                continue;
            }
            let matrix = above.matrix(world, places, entity);
            let key = key(&look, &own, &matrix);
            let ring = match old.remove(&entity) {
                Some(mut ring) if ring.key == key => {
                    if ring.matrix != matrix {
                        ring.matrix = matrix;
                        self.renderer.guide(ring.instance, Some(matrix));
                    }
                    ring
                }
                before => {
                    if let Some(before) = before {
                        self.unring(&before)?;
                    }
                    self.ring(&look, key, matrix)?
                }
            };
            self.outlines.rings.insert(entity, ring);
        }
        old.into_values().try_for_each(|ring| self.unring(&ring))
    }

    fn unring(&mut self, ring: &Ring) -> Result<()> {
        if let Some(shell) = self.outlines.shells.get_mut(&ring.key) {
            shell.users -= 1;
        }
        self.renderer.remove_instance(ring.instance)
    }

    fn ring(&mut self, look: &Look, key: Key, matrix: Affine3A) -> Result<Ring> {
        let mesh = self.shell(look, &key)?;
        let instance = self.renderer.add_instance(&Instance {
            mesh,
            transform: matrix,
            visibility: Visibility::Shadowless,
            motion: Motion::Guided,
        })?;
        self.renderer.guide(instance, Some(matrix));
        if let Some(shell) = self.outlines.shells.get_mut(&key) {
            shell.users += 1;
        }
        Ok(Ring {
            key,
            instance,
            matrix,
        })
    }

    fn shell(&mut self, look: &Look, key: &Key) -> Result<MeshId> {
        if let Some(known) = self.outlines.shells.get(key) {
            return Ok(known.mesh);
        }
        if self.outlines.shells.len() >= MOST {
            let unused = self.outlines.shells.extract_if(|_, shell| shell.users == 0);
            for (_, shell) in unused.collect::<Vec<_>>() {
                self.renderer.remove_mesh(shell.mesh)?;
                self.renderer.remove_material(shell.material)?;
            }
        }
        if look.shape == Shape::Model {
            self.flesh(&look.model)?;
        }
        let [red, green, blue, width] = key.numbers.map(f32::from_bits);
        let made = shell(self.solid(look).meshes(), width);
        let material = self.add_material(&Material {
            color: linear(Vec3::new(red, green, blue)).to_array(),
            emissive: 1.0,
            flags: MaterialFlags::GLOW | MaterialFlags::SHELL,
            ..Material::default()
        })?;
        let mesh = self.add_mesh(SceneMesh {
            parts: vec![(material, made)],
            flexible: false,
        })?;
        let shell = Shell {
            mesh,
            material,
            users: 0,
        };
        self.outlines.shells.insert(key.clone(), shell);
        Ok(mesh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes;

    #[test]
    fn a_shell_is_closed_and_larger_by_its_width() {
        let ball = shapes::build(Shape::Ball);
        let made = shell(std::iter::once(&ball), 0.1);
        assert!(made.vertices.len() < ball.vertices.len());
        let away = made.vertices.iter().map(|own| Vec3::from(own.position).length());
        assert!(away.into_iter().all(|away| (away - 0.6).abs() < 0.01));
    }

    #[test]
    fn a_large_thing_has_an_outline_as_wide_as_a_small_one() {
        let (look, outline) = (Look::default(), Outline::default());
        let width = |size| key(&look, &outline, &Affine3A::from_scale(Vec3::splat(size))).numbers[3];
        assert!((f32::from_bits(width(2.0)) - 0.01).abs() < 1e-6);
        assert!((f32::from_bits(width(1.0)) - 0.02).abs() < 1e-6);
    }
}

use super::vector;
#[cfg(feature = "live")]
use super::{Physics, colliders};
use rapier3d::prelude::{SharedShape, Vector};
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use thrust_asset::Mesh;
#[cfg(feature = "live")]
use thrust_core::Result;
use thrust_core::math::Vec3;
#[cfg(feature = "live")]
use thrust_ecs::World;
#[cfg(feature = "live")]
use thrust_play::Motion;

const MOST_MADE: usize = 8;
#[cfg(feature = "live")]
const MOST_PREPARED: usize = 256;

type Made = Mutex<VecDeque<(Vec3, SharedShape)>>;

fn kept(made: &Made, size: Vec3, make: impl FnOnce() -> Option<SharedShape>) -> Option<SharedShape> {
    let mut made = made.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, shape)) = made.iter().find(|(known, _)| *known == size) {
        return Some(shape.clone());
    }
    let shape = make()?;
    if made.len() >= MOST_MADE {
        made.pop_front();
    }
    made.push_back((size, shape.clone()));
    Some(shape)
}

pub struct Solid {
    pub(super) points: Vec<Vec3>,
    pub(super) triangles: Vec<[u32; 3]>,
    made: Made,
    hulls: Made,
}

impl Solid {
    pub fn new<'a>(meshes: impl Iterator<Item = &'a Mesh>) -> Self {
        let (mut points, mut triangles) = (Vec::new(), Vec::new());
        for mesh in meshes {
            let first = points.len() as u32;
            points.extend(mesh.vertices.iter().map(|vertex| Vec3::from(vertex.position)));
            let corners = mesh.indices.as_chunks::<3>().0;
            triangles.extend(corners.iter().map(|corners| corners.map(|index| index + first)));
        }
        Self {
            points,
            triangles,
            made: Mutex::default(),
            hulls: Mutex::default(),
        }
    }

    fn grown(&self, size: Vec3) -> Vec<Vector> {
        self.points.iter().map(|point| vector(*point * size)).collect()
    }

    pub(super) fn mesh(&self, size: Vec3) -> Option<SharedShape> {
        kept(&self.made, size, || {
            SharedShape::trimesh(self.grown(size), self.triangles.clone()).ok()
        })
    }

    pub(super) fn hull(&self, size: Vec3) -> Option<SharedShape> {
        kept(&self.hulls, size, || SharedShape::convex_hull(&self.grown(size)))
    }
}

#[cfg(feature = "live")]
impl Physics {
    pub fn prepare(&mut self, world: &mut World) -> Result<()> {
        if self.prepared == self.edition {
            return Ok(());
        }
        self.prepared = self.edition;
        let (found, _) = self.gather(world)?;
        let mut wanted: Vec<_> = found
            .iter()
            .filter(|found| found.key.motion != Motion::Free)
            .filter_map(|found| {
                let own = found.key.own.as_ref();
                let own = own.map_or(Vec3::ONE, |own| colliders::place(own, false).scale);
                let solid = self.solids.get(&found.key.model)?;
                Some((solid.clone(), found.key.size * own))
            })
            .collect();
        wanted.truncate(MOST_PREPARED);
        std::thread::spawn(move || {
            for (solid, size) in wanted {
                solid.mesh(size);
            }
        });
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_is_built_once_for_each_size_and_old_ones_go() {
        let solid = Solid {
            points: vec![Vec3::ZERO, Vec3::X, Vec3::Z],
            triangles: vec![[0, 1, 2]],
            made: Mutex::default(),
            hulls: Mutex::default(),
        };
        let first = solid.mesh(Vec3::ONE).unwrap();
        let again = solid.mesh(Vec3::ONE).unwrap();
        assert!(std::sync::Arc::ptr_eq(&first.0, &again.0));
        let wide = solid.mesh(Vec3::ONE * 3.0).unwrap();
        assert!((wide.compute_local_aabb().maxs.x - 3.0).abs() < 1e-5);
        for size in 4..20 {
            solid.mesh(Vec3::splat(size as f32)).unwrap();
        }
        assert_eq!(solid.made.lock().unwrap().len(), MOST_MADE);
    }
}

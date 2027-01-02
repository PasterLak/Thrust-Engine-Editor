use super::vector;
#[cfg(feature = "live")]
use super::{Physics, colliders};
use crate::coarse;
use rapier3d::prelude::{SharedShape, Vector};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use thrust_asset::{AssetStore, Mesh, Model};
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
    source: Source,
    made: Made,
    hulls: Made,
}

pub struct Surface {
    pub points: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
}

enum Source {
    Own(Arc<Surface>),
    Model {
        name: String,
        loaded: Weak<Model>,
        store: Arc<AssetStore>,
    },
}

impl Surface {
    fn new<'a>(meshes: impl Iterator<Item = &'a Mesh> + Clone) -> Self {
        let count = meshes.clone().map(|mesh| mesh.vertices.len()).sum();
        let corners = meshes.clone().map(|mesh| mesh.indices.len() / 3).sum();
        let (mut points, mut triangles) = (Vec::with_capacity(count), Vec::with_capacity(corners));
        for mesh in meshes {
            let first = points.len() as u32;
            points.extend(mesh.vertices.iter().map(|vertex| Vec3::from(vertex.position)));
            let corners = mesh.indices.as_chunks::<3>().0;
            triangles.extend(corners.iter().map(|corners| corners.map(|index| index + first)));
        }
        Self { points, triangles }
    }

    fn of(model: &Model) -> Arc<Self> {
        Arc::new(Self::new(model.parts.iter().map(|part| &part.mesh)))
    }

    fn grown(&self, size: Vec3) -> Vec<Vector> {
        self.points.iter().map(|point| vector(*point * size)).collect()
    }
}

impl Solid {
    fn new(source: Source) -> Self {
        Self {
            source,
            made: Mutex::default(),
            hulls: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub fn own(mesh: &Mesh) -> Self {
        Self::new(Source::Own(Arc::new(Surface::new(std::iter::once(mesh)))))
    }

    pub fn of(name: &str, model: &Arc<Model>, store: &Arc<AssetStore>) -> Self {
        Self::new(Source::Model {
            name: name.to_owned(),
            loaded: Arc::downgrade(model),
            store: store.clone(),
        })
    }

    pub fn given(surface: Surface) -> Self {
        Self::new(Source::Own(Arc::new(surface)))
    }

    pub(super) fn surface(&self) -> Option<Arc<Surface>> {
        match &self.source {
            Source::Own(surface) => Some(surface.clone()),
            Source::Model { name, loaded, store } => match loaded.upgrade() {
                Some(model) => Some(Surface::of(&model)),
                None => coarse::load(store, name).ok().map(|model| Surface::of(&model)),
            },
        }
    }

    pub(super) fn mesh(&self, size: Vec3) -> Option<SharedShape> {
        kept(&self.made, size, || {
            let surface = self.surface()?;
            SharedShape::trimesh(surface.grown(size), surface.triangles.clone()).ok()
        })
    }

    pub(super) fn hull(&self, size: Vec3) -> Option<SharedShape> {
        kept(&self.hulls, size, || {
            SharedShape::convex_hull(&self.surface()?.grown(size))
        })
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
        let surface = Surface {
            points: vec![Vec3::ZERO, Vec3::X, Vec3::Z],
            triangles: vec![[0, 1, 2]],
        };
        let solid = Solid::new(Source::Own(Arc::new(surface)));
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

    #[test]
    fn a_shape_is_read_again_after_its_model_was_let_go() {
        let root = std::env::temp_dir().join(format!("thrust-shape-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let points = [Vec3::ZERO, Vec3::X, Vec3::Z];
        let bytes: Vec<u8> = points
            .iter()
            .flat_map(|point| point.to_array())
            .flat_map(f32::to_le_bytes)
            .chain([0u32, 1, 2].into_iter().flat_map(u32::to_le_bytes))
            .collect();
        std::fs::write(root.join("a.bin"), bytes).unwrap();
        let text = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],
            "nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":0},"indices":1}]}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3",
            "min":[0,0,0],"max":[1,0,1]},{"bufferView":1,"componentType":5125,"count":3,"type":"SCALAR"}],"bufferViews":[{"buffer":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":12}],
            "buffers":[{"byteLength":48,"uri":"a.bin"}]}"#;
        std::fs::write(root.join("a.gltf"), text).unwrap();
        let store = Arc::new(AssetStore::folder(&root, &root.join("cache")));
        let model = Arc::new(coarse::load(&store, "a.gltf").unwrap());
        let solid = Solid::of("a.gltf", &model, &store);
        let before = solid.surface().unwrap();
        drop(model);
        let after = solid.surface().unwrap();
        assert_eq!(before.points.len(), 3);
        assert_eq!(before.points, after.points);
        assert_eq!(before.triangles, after.triangles);
        std::fs::remove_dir_all(root).unwrap();
    }
}

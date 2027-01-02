use crate::coarse;
use crate::physics::Surface;
use crate::shapes;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use thrust_asset::{
    AssetStore, MaterialSource, Mesh, Model, ModelPart, Shard, Vertex, decode_normal, encode_normal, seeds,
    shatter,
};
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_play::Shape;

const MARK: &str = "#shards:";
const PLAIN: [(&str, Shape); 4] = [
    ("Box", Shape::Box),
    ("Ball", Shape::Ball),
    ("Cylinder", Shape::Cylinder),
    ("Cone", Shape::Cone),
];
pub const MOST: u32 = 64;
const KEPT: usize = 8;
const FRESH: Duration = Duration::from_secs(10);
const SLACK: f32 = 0.97;

pub type Shards = Arc<Vec<Shard>>;

static MADE: Mutex<VecDeque<(String, Instant, Shards)>> = Mutex::new(VecDeque::new());

#[derive(Clone, PartialEq, Debug)]
pub struct Whole {
    pub shape: Shape,
    pub model: String,
    pub size: Vec3,
    pub count: u32,
    pub seed: u32,
}

pub fn is_piece(model: &str) -> bool {
    model.starts_with(MARK)
}

pub fn source(model: &str) -> &str {
    let parts = model.strip_prefix(MARK).map(|rest| rest.splitn(5, ':'));
    parts.and_then(|mut parts| parts.nth(4)).unwrap_or(model)
}

pub fn is_plain(model: &str) -> bool {
    is_piece(model) && source(model).starts_with('=')
}

impl Whole {
    fn title(&self) -> String {
        let plain = PLAIN.iter().find(|(_, shape)| *shape == self.shape);
        match plain {
            Some((name, _)) => format!("={name}"),
            None => self.model.clone(),
        }
    }

    pub fn name(&self, index: usize) -> String {
        let [x, y, z] = self.size.to_array();
        let (count, seed) = (self.count, self.seed);
        format!("{MARK}{count}:{seed}:{x}x{y}x{z}:{index}:{}", self.title())
    }

    pub fn parse(name: &str) -> Option<(Self, usize)> {
        let mut parts = name.strip_prefix(MARK)?.splitn(5, ':');
        let count = parts.next()?.parse().ok()?;
        let seed = parts.next()?.parse().ok()?;
        let mut sides = parts.next()?.split('x').map(str::parse::<f32>);
        let mut side = || sides.next()?.ok();
        let size = Vec3::new(side()?, side()?, side()?);
        let index = parts.next()?.parse().ok()?;
        let title = parts.next()?;
        let (shape, model) = match title.strip_prefix('=') {
            Some(plain) => (PLAIN.iter().find(|(name, _)| *name == plain)?.1, ""),
            None => (Shape::Model, title),
        };
        let whole = Self {
            shape,
            model: model.to_owned(),
            size,
            count,
            seed,
        };
        Some((whole, index))
    }

    fn cut(&self, mesh: &Mesh) -> Vec<Shard> {
        let size = self.size.max(Vec3::splat(1e-3));
        let vertices = mesh.vertices.iter().map(|vertex| {
            let normal = Vec3::from(decode_normal(vertex.normal)) / size;
            Vertex {
                position: (Vec3::from(vertex.position) * size).to_array(),
                normal: encode_normal(normal.normalize_or(Vec3::Y).to_array()),
                uv: vertex.uv,
            }
        });
        let mesh = Mesh {
            vertices: vertices.collect(),
            indices: mesh.indices.clone(),
        };
        let seeds = seeds(
            &mesh,
            self.count.clamp(2, MOST) as usize,
            None,
            u64::from(self.seed),
        );
        shatter(&mesh, &seeds)
    }

    fn plain(&self) -> Option<Mesh> {
        PLAIN
            .iter()
            .any(|(_, shape)| *shape == self.shape)
            .then(|| shapes::build(self.shape))
    }

    pub fn of_surface(&self, surface: Option<&Surface>) -> Option<Shards> {
        if let Some(mesh) = self.plain() {
            return Some(self.kept(|| self.cut(&mesh)));
        }
        let surface = surface?;
        let vertices = surface.points.iter().map(|point| Vertex {
            position: point.to_array(),
            normal: encode_normal([0.0, 1.0, 0.0]),
            uv: [0.0; 2],
        });
        let mesh = Mesh {
            vertices: vertices.collect(),
            indices: surface.triangles.iter().flatten().copied().collect(),
        };
        Some(Arc::new(self.cut(&mesh)))
    }

    fn kept(&self, make: impl FnOnce() -> Vec<Shard>) -> Shards {
        let name = self.name(0);
        let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
        made.retain(|(_, since, _)| since.elapsed() < FRESH);
        if let Some((_, _, shards)) = made.iter().find(|(known, ..)| *known == name) {
            return shards.clone();
        }
        let shards = Arc::new(make());
        if made.len() >= KEPT {
            made.pop_front();
        }
        made.push_back((name, Instant::now(), shards.clone()));
        shards
    }
}

fn bare() -> MaterialSource {
    MaterialSource {
        name: String::new(),
        albedo: None,
        normal: None,
        arm: None,
        cutout: false,
        transparent: false,
        color: [1.0; 3],
        roughness: 1.0,
        metal: 1.0,
        emissive: [0.0; 3],
    }
}

fn join(meshes: impl Iterator<Item = Mesh>) -> Mesh {
    let mut whole = Mesh::default();
    for mesh in meshes {
        let first = whole.vertices.len() as u32;
        whole.vertices.extend(mesh.vertices);
        whole
            .indices
            .extend(mesh.indices.iter().map(|index| index + first));
    }
    whole
}

fn whole_of(shard: &Shard) -> Mesh {
    join([&shard.outside, &shard.inside].into_iter().cloned())
}

pub fn surface(shard: &Shard) -> Surface {
    let mesh = whole_of(shard);
    let points = mesh.vertices.iter();
    Surface {
        points: points.map(|point| Vec3::from(point.position) * SLACK).collect(),
        triangles: mesh.indices.as_chunks::<3>().0.to_vec(),
    }
}

pub fn load(store: &AssetStore, whole: &Whole, index: usize) -> Result<Model> {
    let base = match whole.plain() {
        Some(mesh) => Model {
            materials: vec![bare()],
            parts: vec![ModelPart {
                node: 0,
                material: 0,
                mesh,
            }],
        },
        None => coarse::load(store, &whole.model)?,
    };
    let material = base.parts.first().map_or(0, |part| part.material);
    let materials = base.materials.get(material).cloned();
    let mesh = join(base.parts.into_iter().map(|part| part.mesh));
    let shards = whole.kept(|| whole.cut(&mesh));
    Ok(Model {
        materials: vec![materials.unwrap_or_else(bare)],
        parts: vec![ModelPart {
            node: 0,
            material: 0,
            mesh: shards.get(index).map(whole_of).unwrap_or_default(),
        }],
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_name_tells_the_whole_piece() {
        let mut whole = Whole {
            shape: Shape::Box,
            model: String::new(),
            size: Vec3::new(3.0, 2.25, 0.1),
            count: 12,
            seed: 5,
        };
        assert_eq!(Whole::parse(&whole.name(7)), Some((whole.clone(), 7)));
        assert!(is_plain(&whole.name(7)));
        (whole.shape, whole.model) = (Shape::Model, "a/vase: old.glb".into());
        let name = whole.name(3);
        assert_eq!(Whole::parse(&name), Some((whole, 3)));
        assert_eq!((source(&name), is_plain(&name)), ("a/vase: old.glb", false));
        assert!(!is_piece("a/vase.glb") && Whole::parse("#shards:1:x").is_none());
    }

    #[test]
    fn every_plain_shape_falls_into_pieces_that_fill_it() {
        let size = Vec3::new(2.0, 1.0, 1.0);
        let pi = std::f32::consts::PI;
        for (shape, volume) in [
            (Shape::Box, 2.0),
            (Shape::Ball, 2.0 * pi / 6.0),
            (Shape::Cylinder, 2.0 * pi / 4.0),
            (Shape::Cone, 2.0 * pi / 12.0),
        ] {
            let whole = Whole {
                shape,
                model: String::new(),
                size,
                count: 20,
                seed: 3,
            };
            let shards = whole.of_surface(None).unwrap();
            let sum: f32 = shards.iter().map(|shard| shard.volume).sum();
            assert!(shards.len() > 12, "{shape:?} {}", shards.len());
            assert!((sum - volume).abs() < volume * 0.03, "{shape:?} {sum} {volume}");
        }
    }
}

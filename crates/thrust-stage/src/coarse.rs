use crate::shards::{self, Whole};
use std::collections::HashMap;
use thrust_asset::{AssetStore, Detail, Mesh, Model, ModelPart, Vertex, load_model};
use thrust_core::Result;
use thrust_core::math::Vec3;

pub const LEVELS: usize = 3;
const MARK: char = '|';
const WORTH: usize = 1500;
const LOOSE: usize = 48;
const FEW: usize = 8;
const MOST_NEAR_BY: f32 = 90_000.0;
const SHARES: [f32; 2] = [1.0 / 10.0, 1.0 / 40.0];
const CELLS: [f32; 2] = [0.012, 0.03];
const WIDEST: f32 = 3.5;
const LARGEST: f32 = 8.0;
const COOK: u32 = 1;

pub fn name(model: &str, level: usize) -> String {
    format!("{model}{MARK}{level}")
}

pub fn parted(name: &str) -> (&str, usize) {
    match name.rsplit_once(MARK) {
        Some((model, level)) => (model, level.parse().unwrap_or(0)),
        None => (name, 0),
    }
}

pub fn is_worth(model: &Model) -> bool {
    triangles(model) >= WORTH
}

fn triangles(model: &Model) -> usize {
    model.parts.iter().map(|part| part.mesh.indices.len() / 3).sum()
}

pub fn radius(model: &Model) -> f32 {
    let spots = model.parts.iter().flat_map(|part| &part.mesh.vertices);
    spots
        .map(|vertex| vertex.position[0].hypot(vertex.position[2]))
        .fold(0.0, f32::max)
}

pub fn thin(model: &Model, level: usize) -> Model {
    let step = level.clamp(1, SHARES.len()) - 1;
    let most = MOST_NEAR_BY / triangles(model).max(1) as f32;
    let share = SHARES[step].min(most);
    let spots = model.parts.iter().flat_map(|part| &part.mesh.vertices);
    let reach = spots
        .map(|vertex| Vec3::from(vertex.position).length())
        .fold(0.0, f32::max);
    let parts = model.parts.iter().map(|part| ModelPart {
        mesh: thinned(&part.mesh, share, (reach * CELLS[step]).max(1e-4)),
        ..part.clone()
    });
    Model {
        materials: model.materials.clone(),
        parts: parts.collect(),
    }
}

fn write(model: &Model) -> Vec<u8> {
    let mut bytes = Vec::new();
    for part in &model.parts {
        let (vertices, indices) = (&part.mesh.vertices, &part.mesh.indices);
        for count in [vertices.len(), indices.len()] {
            bytes.extend((count as u32).to_le_bytes());
        }
        bytes.extend_from_slice(bytemuck::cast_slice(vertices));
        bytes.extend_from_slice(bytemuck::cast_slice(indices));
    }
    bytes
}

fn read(mut bytes: &[u8], mut model: Model) -> Option<Model> {
    let mut take = |count: usize| {
        let (own, rest) = bytes.split_at_checked(count)?;
        bytes = rest;
        Some(own)
    };
    for part in &mut model.parts {
        let [vertices, indices]: [u32; 2] = bytemuck::pod_read_unaligned(take(8)?);
        let vertices = (vertices as usize).checked_mul(size_of::<Vertex>())?;
        part.mesh.vertices = bytemuck::pod_collect_to_vec(take(vertices)?);
        part.mesh.indices = bytemuck::pod_collect_to_vec(take((indices as usize).checked_mul(4)?)?);
        let last = part.mesh.vertices.len() as u32;
        if part.mesh.indices.iter().any(|index| *index >= last) {
            return None;
        }
    }
    Some(model)
}

pub fn load(store: &AssetStore, name: &str) -> Result<Model> {
    if let Some((whole, index)) = Whole::parse(name) {
        return shards::load(store, &whole, index);
    }
    let (path, level) = parted(name);
    let model = load_model(store, path, Detail::Full)?;
    if level == 0 || model.parts.is_empty() {
        return Ok(model);
    }
    let bytes = store.cooked(path, &format!("coarse {level} {COOK}"), |_| {
        Ok(write(&thin(&model, level)))
    });
    let bytes = match bytes {
        Err(_) if store.is_pack() => return Ok(thin(&model, level)),
        bytes => bytes?,
    };
    let bare = Model {
        materials: model.materials.clone(),
        parts: model.parts.clone(),
    };
    Ok(read(&bytes, bare).unwrap_or_else(|| thin(&model, level)))
}

fn root(parents: &mut [u32], mut index: u32) -> u32 {
    while parents[index as usize] != index {
        parents[index as usize] = parents[parents[index as usize] as usize];
        index = parents[index as usize];
    }
    index
}

fn pieces(mesh: &Mesh) -> Vec<Vec<[u32; 3]>> {
    let mut welded: HashMap<[u32; 3], u32> = HashMap::with_capacity(mesh.vertices.len());
    let mut parents: Vec<u32> = (0..mesh.vertices.len() as u32).collect();
    for (index, vertex) in mesh.vertices.iter().enumerate() {
        let spot = vertex.position.map(f32::to_bits);
        parents[index] = *welded.entry(spot).or_insert(index as u32);
    }
    let corners = mesh.indices.as_chunks::<3>().0;
    for [first, others @ ..] in corners {
        for other in others {
            let (one, two) = (root(&mut parents, *first), root(&mut parents, *other));
            parents[two as usize] = one;
        }
    }
    let mut numbers: HashMap<u32, usize> = HashMap::new();
    let mut pieces: Vec<Vec<[u32; 3]>> = Vec::new();
    for corner in corners {
        let fresh = pieces.len();
        let number = *numbers.entry(root(&mut parents, corner[0])).or_insert(fresh);
        if number == fresh {
            pieces.push(Vec::new());
        }
        pieces[number].push(*corner);
    }
    pieces
}

fn chance(index: usize) -> f32 {
    let mixed = (index as u32 ^ 0x9e37).wrapping_mul(0x9e37_79b1);
    let mixed = (mixed ^ mixed >> 15).wrapping_mul(0x85eb_ca77);
    ((mixed ^ mixed >> 13) >> 8) as f32 / (1u32 << 24) as f32
}

fn spread(corners: [Vec3; 3]) -> Vec3 {
    (corners[1] - corners[0]).cross(corners[2] - corners[0])
}

fn thinned(mesh: &Mesh, share: f32, cell: f32) -> Mesh {
    let mut output = Mesh::default();
    for (index, piece) in pieces(mesh).iter().enumerate() {
        if piece.len() > LOOSE {
            merge(mesh, piece, cell, &mut output);
        } else {
            keep(mesh, piece, share, chance(index), &mut output);
        }
    }
    if output.indices.is_empty() {
        return mesh.clone();
    }
    output
}

fn merge(mesh: &Mesh, piece: &[[u32; 3]], cell: f32, output: &mut Mesh) {
    let mut cells: HashMap<[i32; 3], u32> = HashMap::new();
    for corner in piece {
        let [a, b, c] = corner.map(|index| {
            let vertex = mesh.vertices[index as usize];
            let place = vertex.position.map(|value| (value / cell).round() as i32);
            *cells.entry(place).or_insert_with(|| {
                output.vertices.push(vertex);
                output.vertices.len() as u32 - 1
            })
        });
        if a != b && b != c && c != a {
            output.indices.extend([a, b, c]);
        }
    }
}

fn keep(mesh: &Mesh, piece: &[[u32; 3]], share: f32, chance: f32, output: &mut Mesh) {
    let spot = |index: u32| Vec3::from(mesh.vertices[index as usize].position);
    let mut known: Vec<u32> = Vec::new();
    for index in piece.as_flattened() {
        if !known.iter().any(|other| spot(*other) == spot(*index)) {
            known.push(*index);
        }
    }
    let single = (piece.len() > 1 && known.len() <= FEW).then(|| largest(&known, spot, piece[0]));
    let (piece, share) = match &single {
        Some(single) => (std::slice::from_ref(single), share * piece.len() as f32),
        None => (piece, share),
    };
    if chance >= share {
        return;
    }
    let middle = known.iter().map(|index| spot(*index)).sum::<Vec3>() / known.len() as f32;
    let farthest = |from: Vec3| {
        let far = known.iter().map(|index| spot(*index));
        far.fold(from, |best, next| {
            if next.distance_squared(from) > best.distance_squared(from) {
                next
            } else {
                best
            }
        })
    };
    let end = farthest(middle);
    let axis = (farthest(end) - end).normalize_or_zero();
    let across = known
        .iter()
        .map(|index| (spot(*index) - middle).reject_from(axis).length());
    let width = across.fold(0.0, f32::max);
    let slim = farthest(end).distance(end) > width * 6.0;
    let grown = if slim {
        (1.0 / share).clamp(1.0, WIDEST)
    } else {
        (1.0 / share).sqrt().clamp(1.0, LARGEST)
    };
    let mut own: Vec<(u32, u32)> = Vec::new();
    for index in piece.as_flattened() {
        let known = own.iter().find(|known| known.0 == *index);
        let index = known.map(|known| known.1).unwrap_or_else(|| {
            let away = spot(*index) - middle;
            let along = if slim { axis * away.dot(axis) } else { Vec3::ZERO };
            let position = middle + along + (away - along) * grown;
            output.vertices.push(Vertex {
                position: position.into(),
                ..mesh.vertices[*index as usize]
            });
            let place = output.vertices.len() as u32 - 1;
            own.push((*index, place));
            place
        });
        output.indices.push(index);
    }
}

fn largest(known: &[u32], spot: impl Fn(u32) -> Vec3, first: [u32; 3]) -> [u32; 3] {
    let facing = spread(first.map(&spot));
    let (mut best, mut size) = (first, facing.length());
    for (a, one) in known.iter().enumerate() {
        for (b, two) in known.iter().enumerate().skip(a + 1) {
            for three in &known[b + 1..] {
                let area = spread([*one, *two, *three].map(&spot));
                if area.length() > size {
                    size = area.length();
                    best = if area.dot(facing) < 0.0 {
                        [*one, *three, *two]
                    } else {
                        [*one, *two, *three]
                    };
                }
            }
        }
    }
    best
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn blades(count: usize) -> Mesh {
        let mut mesh = Mesh::default();
        for number in 0..count {
            let (x, start) = (number as f32, mesh.vertices.len() as u32);
            let spots = [
                [x, 0.0, 0.0],
                [x + 0.02, 0.0, 0.0],
                [x, 0.3, 0.05],
                [x + 0.02, 0.3, 0.05],
                [x + 0.01, 0.6, 0.15],
            ];
            mesh.vertices.extend(spots.map(|position| Vertex {
                position,
                ..Vertex::default()
            }));
            let corners = [0, 1, 2, 2, 1, 3, 2, 3, 4];
            mesh.indices.extend(corners.map(|corner| corner + start));
        }
        mesh
    }

    #[test]
    fn blades_become_fewer_and_wider_but_stay_as_tall() {
        let full = blades(6000);
        let thin = thinned(&full, 1.0 / 6.0, 0.01);
        let (before, after) = (full.indices.len(), thin.indices.len());
        assert!(after * 5 < before && after * 7 > before, "{before} to {after}");
        let tall = |mesh: &Mesh| {
            mesh.vertices
                .iter()
                .fold(0.0f32, |top, one| top.max(one.position[1]))
        };
        assert!((tall(&full) - tall(&thin)).abs() < 0.1);
        let first = &thin.vertices[..3];
        let wide =
            |axis: fn(f32, f32) -> f32, from| first.iter().fold(from, |sum, one| axis(sum, one.position[0]));
        assert!(wide(f32::max, f32::MIN) - wide(f32::min, f32::MAX) > 0.03);
    }

    #[test]
    fn a_large_piece_keeps_its_outline() {
        let mut mesh = Mesh::default();
        for index in 0..40 * 40 {
            mesh.vertices.push(Vertex {
                position: [(index % 40) as f32, 0.0, (index / 40) as f32],
                ..Vertex::default()
            });
        }
        for index in (0..39 * 40).filter(|index| index % 40 != 39) {
            mesh.indices
                .extend([index, index + 40, index + 1, index + 1, index + 40, index + 41]);
        }
        let thin = thinned(&mesh, 0.1, 4.0);
        assert!(thin.indices.len() * 8 < mesh.indices.len());
        let far = thin
            .vertices
            .iter()
            .fold(0.0f32, |far, one| far.max(one.position[0]));
        assert!(far >= 36.0);
    }

    #[test]
    fn nothing_becomes_empty() {
        for share in [0.5, 1e-6] {
            assert!(!thinned(&blades(1), share, 0.01).indices.is_empty());
        }
    }

    #[test]
    fn a_thinned_model_is_the_same_after_it_was_stored() {
        let model = || Model {
            materials: Vec::new(),
            parts: vec![ModelPart {
                node: 0,
                material: 0,
                mesh: blades(300),
            }],
        };
        let thin = thin(&model(), 1);
        let bytes = write(&thin);
        let same = read(&bytes, model()).unwrap();
        assert_eq!(same.parts[0].mesh.vertices, thin.parts[0].mesh.vertices);
        assert_eq!(same.parts[0].mesh.indices, thin.parts[0].mesh.indices);
        assert!(read(&bytes[..bytes.len() - 1], model()).is_none());
    }

    #[test]
    fn names_of_levels_are_read_back() {
        assert_eq!(parted(&name("world/a.gltf", 2)), ("world/a.gltf", 2));
        assert_eq!(parted("world/a.gltf"), ("world/a.gltf", 0));
    }
}

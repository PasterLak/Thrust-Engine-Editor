use super::Show;
use super::painter::Painter;
use crate::eye::matrix_of;
use crate::finish::linear;
use std::collections::HashMap;
use thrust_asset::{Mesh, Vertex, encode_normal};
use thrust_core::Result;
use thrust_core::math::{Affine3A, Vec3};
use thrust_ecs::{Entity, World};
use thrust_gl::{Instance, Material, MaterialFlags, Motion, SceneMesh, SurfaceShader, Visibility};
use thrust_play::{Land, Relief};
use thrust_scene::{InstanceId, MaterialId, MeshId};

const PATCH: usize = 16;
const TALL: f32 = 0.32;
const MOST_BLADES: f32 = 24.0;
const MOWN: f32 = 0.55;
#[cfg(feature = "live")]
const MEAN: [f32; 3] = [0.08, 0.12, 0.022];

const MEADOW: &str = "
vec3 meadowOf(vec2 p) {
    float wide = fbm(p * 0.035 + 9.0) * 0.875;
    vec3 green = mix(vec3(0.042, 0.066, 0.013), vec3(0.085, 0.1, 0.021), valueNoise(p * 0.45));
    vec3 color = mix(green, vec3(0.16, 0.12, 0.045), ramp(0.52, 0.72, wide + valueNoise(p * 0.45) * 0.12) * 0.55);
    return color * vec3(1.1, 1.45, 1.0);
}
";

const SOIL: &str = "
void dressSurface(inout Dress dress) {
    vec2 p = dress.place.xz;
    float near = ramp(60.0, 8.0, dress.away);
    float fine = mix(0.5, fbm(p * 9.0), near);
    float grain = mix(0.5, valueNoise(p * 55.0), ramp(18.0, 3.0, dress.away));
    float rough = (fbm(p * 1.7) - 0.5) * 0.7 + (fine - 0.5) * 0.35;
    vec3 grass = meadowOf(p) * (0.55 + 0.5 * fine + 0.4 * grain) * surface.values[0].xyz;
    vec3 earth = mix(vec3(0.085, 0.05, 0.028), vec3(0.17, 0.11, 0.065), fine) * (0.75 + 0.5 * grain);
    float ripple = sin((p.x + fbm(p * 0.5) * 4.0) * 9.0 + p.y * 2.0) * near;
    vec3 sand = mix(vec3(0.42, 0.32, 0.19), vec3(0.55, 0.44, 0.28), fine + ripple * 0.12) * (0.88 + 0.24 * grain);
    vec3 q = dress.place;
    float crack = abs(fbm(vec2(q.x + q.z * 0.6, q.y * 2.2 + q.z * 0.2) * 1.1) - 0.5) * 2.0;
    vec3 stone = mix(vec3(0.075, 0.072, 0.068), vec3(0.24, 0.225, 0.205), ramp(0.0, 0.5, crack) * 0.6 + fine * 0.4);
    vec3 snow = vec3(0.78, 0.82, 0.88) * (0.94 + 0.06 * grain);
    float isEarth = ramp(0.38, 0.62, dress.uv.x + rough);
    float isSand = ramp(0.38, 0.62, -dress.uv.x + rough);
    float slope = 1.0 - dress.normal.y;
    float steep = ramp(surface.values[0].w - 0.05, surface.values[0].w + 0.06, slope + rough * 0.16);
    float isStone = max(ramp(0.38, 0.62, dress.uv.y + rough), steep);
    float isSnow = ramp(0.38, 0.62, -dress.uv.y + rough) * (1.0 - steep * 0.85);
    vec3 color = mix(mix(mix(grass, earth, isEarth), sand, isSand), stone, isStone);
    dress.color = mix(color, snow, isSnow);
    float bump = mix(mix(0.5, 0.25, isSand), 1.1, isStone) * (1.0 - isSnow * 0.8) * near;
    dress.normal += (vec3(fbm(p * 5.0 + 3.0), 0.5, fbm(p * 5.0 + 31.0)) - 0.5) * bump;
    dress.roughness = mix(mix(0.95, 0.8, isStone), 0.6, isSnow);
    dress.metal = 0.0;
    dress.shade *= mix(0.75, 1.0, fine);
}";

const BLADES: &str = "
void dressSurface(inout Dress dress) {
    float up = dress.uv.y;
    dress.color = meadowOf(dress.place.xz) * surface.values[0].xyz * mix(0.45, 1.5, up) * mix(0.75, 1.25, dress.uv.x);
    dress.normal = normalize(mix(dress.normal, vec3(0.0, 1.0, 0.0), 0.85));
    dress.roughness = 0.7;
    dress.metal = 0.0;
    dress.shade = mix(0.45, 1.0, up);
}";

pub fn looks() -> [SurfaceShader; 2] {
    [("land", SOIL), ("land grass", BLADES)].map(|(name, source)| SurfaceShader {
        name: name.into(),
        source: format!("{MEADOW}{source}").into(),
    })
}

struct Patch {
    mesh: MeshId,
    instance: InstanceId,
}

struct Laid {
    heights: String,
    paint: String,
    numbers: [u32; 4],
    color: [u32; 4],
    relief: Relief,
    matrix: Affine3A,
    materials: [MaterialId; 2],
    patches: Vec<Option<Patch>>,
    seen: u32,
}

#[derive(Default)]
pub struct Grounds {
    laid: HashMap<Entity, Laid>,
    shaders: Option<[usize; 2]>,
    #[cfg(feature = "live")]
    pub cover: bool,
    #[cfg(feature = "live")]
    spare: Option<[usize; 2]>,
}

fn weights(layer: u8) -> [f32; 2] {
    match layer {
        1 => [1.0, 0.0],
        2 => [-1.0, 0.0],
        3 => [0.0, 1.0],
        4 => [0.0, -1.0],
        _ => [0.0, 0.0],
    }
}

fn chance(seed: u32) -> f32 {
    let mut value = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    value = (value ^ value >> 15).wrapping_mul(0x2C1B_3C6D);
    value = (value ^ value >> 12).wrapping_mul(0x297A_2D39);
    ((value ^ value >> 15) & 0xFFFF) as f32 / 65_536.0
}

fn soil(relief: &Relief, [left, up]: [usize; 2]) -> Mesh {
    let [right, down] = [left, up].map(|from| (from + PATCH).min(relief.side - 1));
    let mut mesh = Mesh::default();
    for row in up..=down {
        for column in left..=right {
            mesh.vertices.push(Vertex {
                position: relief.point(column, row).to_array(),
                normal: encode_normal(relief.normal(column, row).to_array()),
                uv: weights(relief.paint[row * relief.side + column]),
            });
        }
    }
    let wide = (right - left + 1) as u32;
    for row in 0..(down - up) as u32 {
        for column in 0..wide - 1 {
            let first = row * wide + column;
            let below = first + wide;
            mesh.indices
                .extend([first, below, first + 1, first + 1, below, below + 1]);
        }
    }
    mesh
}

fn blades(relief: &Relief, [left, up]: [usize; 2], dense: f32, steep: f32, mesh: &mut Mesh) {
    let [right, down] = [left, up].map(|from| (from + PATCH).min(relief.side - 1));
    let cell = relief.cell();
    let count = (dense.clamp(0.0, MOST_BLADES) * cell * cell).ceil() as u32;
    for row in up..down {
        for column in left..right {
            let index = row * relief.side + column;
            let corners = [index, index + 1, index + relief.side, index + relief.side + 1];
            let grown = corners.map(|corner| f32::from(u8::from(relief.paint[corner] == 0)));
            if grown == [0.0; 4] || 1.0 - relief.normal(column, row).y > steep * 0.8 {
                continue;
            }
            let corner = relief.point(column, row);
            for blade in 0..count {
                let seed = (index as u32).wrapping_mul(977).wrapping_add(blade * 7);
                let [x, z, turn, size, tone] = [0, 1, 2, 3, 4].map(|salt| chance(seed + salt * 7919));
                let share = (grown[0] * (1.0 - x) + grown[1] * x) * (1.0 - z)
                    + (grown[2] * (1.0 - x) + grown[3] * x) * z;
                if share < MOWN {
                    continue;
                }
                let place = [corner.x + x * cell, corner.z + z * cell];
                let root = Vec3::new(place[0], relief.height(place[0], place[1]) - 0.02, place[1]);
                let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
                let tall = TALL * (0.45 + 0.75 * size) * (0.5 + 0.5 * share);
                let side = Vec3::new(cos, 0.0, sin) * 0.022;
                let tip = root + Vec3::new(-sin * 0.35, 1.0, cos * 0.35) * tall;
                let first = mesh.vertices.len() as u32;
                let normal = encode_normal(Vec3::new(-sin, 0.6, cos).normalize_or(Vec3::Y).to_array());
                for (point, height) in [(root - side, 0.0), (root + side, 0.0), (tip, 1.0)] {
                    mesh.vertices.push(Vertex {
                        position: point.to_array(),
                        normal,
                        uv: [tone, height],
                    });
                }
                mesh.indices
                    .extend([first, first + 1, first + 2, first + 1, first, first + 2]);
            }
        }
    }
}

fn numbers(land: &Land) -> [u32; 4] {
    [
        land.size.to_bits(),
        land.cells,
        land.steep.to_bits(),
        land.grass.to_bits(),
    ]
}

fn slope(land: &Land) -> f32 {
    1.0 - land.steep.clamp(1.0, 90.0).to_radians().cos()
}

impl Laid {
    fn remove(self, renderer: &mut Painter) -> Result<()> {
        for patch in self.patches.into_iter().flatten() {
            renderer.remove_instance(patch.instance)?;
            renderer.remove_mesh(patch.mesh)?;
        }
        let [soil, blades] = self.materials;
        renderer.remove_material(soil)?;
        renderer.remove_material(blades)
    }
}

impl Grounds {
    pub fn forget(&mut self) {
        self.laid.clear();
    }

    #[cfg(feature = "live")]
    pub fn cover(&mut self, covered: bool) {
        if self.cover == covered {
            return;
        }
        self.cover = covered;
        std::mem::swap(&mut self.shaders, &mut self.spare);
        self.laid.values_mut().for_each(|laid| laid.color = [u32::MAX; 4]);
    }

    #[cfg(feature = "live")]
    pub fn hits(&self, from: Vec3, way: Vec3) -> impl Iterator<Item = (Entity, f32)> {
        self.laid.iter().filter_map(move |(entity, laid)| {
            let back = laid.matrix.inverse();
            let distance = laid
                .relief
                .hit(back.transform_point3(from), back.transform_vector3(way))?;
            Some((*entity, distance))
        })
    }

    #[cfg(feature = "live")]
    pub fn shapes(&self) -> impl Iterator<Item = (Entity, [f32; 3], Affine3A, Mesh)> {
        self.laid.iter().flat_map(|(entity, laid)| {
            let across = (laid.relief.side - 1).div_ceil(PATCH);
            let color = laid.color.map(f32::from_bits);
            let color = [0, 1, 2].map(|side| MEAN[side] * color[side]);
            (0..across * across).map(move |patch| {
                let corner = [patch % across * PATCH, patch / across * PATCH];
                (*entity, color, laid.matrix, soil(&laid.relief, corner))
            })
        })
    }

    #[cfg(feature = "live")]
    pub fn bounds(&self, entity: Entity) -> Option<(Affine3A, [Vec3; 2])> {
        let laid = self.laid.get(&entity)?;
        let half = laid.relief.size * 0.5;
        let heights = laid.relief.heights.iter();
        let [low, high] = heights.fold([f32::MAX, f32::MIN], |[low, high], height| {
            [low.min(*height), high.max(*height)]
        });
        Some((
            laid.matrix,
            [Vec3::new(-half, low, -half), Vec3::new(half, high, half)],
        ))
    }

    fn shaders(&mut self, renderer: &mut Painter) -> Result<[usize; 2]> {
        if let Some(shaders) = self.shaders {
            return Ok(shaders);
        }
        let [soil, blades] = looks();
        #[cfg(feature = "live")]
        let [soil, blades] = if self.cover && !renderer.is_fixed() {
            [soil, blades].map(super::cover::wrapped)
        } else {
            [soil, blades]
        };
        let soil = renderer.add_surface_shader(&soil)?;
        let blades = renderer.add_surface_shader(&blades)?;
        self.shaders = Some([soil, blades]);
        Ok([soil, blades])
    }

    fn enter(&mut self, renderer: &mut Painter, land: &Land, matrix: Affine3A) -> Result<Laid> {
        self.shaders(renderer)?;
        let material = Material {
            roughness: 1.0,
            ..Material::default()
        };
        let soil = renderer.add_material(&material)?;
        let blades = renderer.add_material(&Material {
            flags: MaterialFlags::FOLIAGE,
            ..material
        })?;
        let relief = land.relief();
        let across = (relief.side - 1).div_ceil(PATCH);
        Ok(Laid {
            heights: land.heights.clone(),
            paint: land.paint.clone(),
            numbers: numbers(land),
            color: [0; 4],
            relief,
            matrix,
            materials: [soil, blades],
            patches: (0..across * across).map(|_| None).collect(),
            seen: 0,
        })
    }

    fn show(
        &mut self,
        renderer: &mut Painter,
        entity: Entity,
        land: &Land,
        matrix: Affine3A,
        round: u32,
    ) -> Result<()> {
        if self
            .laid
            .get(&entity)
            .is_some_and(|laid| laid.numbers != numbers(land))
            && let Some(old) = self.laid.remove(&entity)
        {
            old.remove(renderer)?;
        }
        if !self.laid.contains_key(&entity) {
            let laid = self.enter(renderer, land, matrix)?;
            self.laid.insert(entity, laid);
        }
        let shaders = self.shaders(renderer)?;
        let Some(laid) = self.laid.get_mut(&entity) else {
            return Ok(());
        };
        laid.seen = round;
        let [red, green, blue] = linear(land.color).to_array();
        let look = [red, green, blue, slope(land)];
        if laid.color != look.map(f32::to_bits) {
            laid.color = look.map(f32::to_bits);
            let mut values = [0.0; 8];
            values[..4].copy_from_slice(&look);
            for (material, shader) in laid.materials.into_iter().zip(shaders) {
                renderer.dress(material, Some(shader), values)?;
            }
        }
        if laid.matrix != matrix {
            laid.matrix = matrix;
            for patch in laid.patches.iter().flatten() {
                renderer.guide(patch.instance, Some(matrix));
            }
        }
        let changed = laid.heights != land.heights || laid.paint != land.paint;
        let old = changed.then(|| std::mem::replace(&mut laid.relief, land.relief()));
        if changed {
            laid.heights.clone_from(&land.heights);
            laid.paint.clone_from(&land.paint);
        }
        if !changed && laid.patches.iter().all(Option::is_some) {
            return Ok(());
        }
        let across = (laid.relief.side - 1).div_ceil(PATCH);
        for index in 0..laid.patches.len() {
            let from = [index % across * PATCH, index / across * PATCH];
            let same = old.as_ref().is_none_or(|old| same(old, &laid.relief, from));
            if laid.patches[index].is_some() && same {
                continue;
            }
            let mut parts = vec![(laid.materials[0], soil(&laid.relief, from))];
            if land.grass > 0.0 {
                let mut mesh = Mesh::default();
                blades(&laid.relief, from, land.grass, slope(land), &mut mesh);
                if !mesh.indices.is_empty() {
                    parts.push((laid.materials[1], mesh));
                }
            }
            let mesh = renderer.add_mesh(&SceneMesh {
                parts,
                flexible: false,
            })?;
            let instance = renderer.add_instance(&Instance {
                mesh,
                transform: matrix,
                visibility: Visibility::Solid,
                motion: Motion::Guided,
            })?;
            renderer.guide(instance, Some(matrix));
            if let Some(old) = laid.patches[index].replace(Patch { mesh, instance }) {
                renderer.remove_instance(old.instance)?;
                renderer.remove_mesh(old.mesh)?;
            }
        }
        Ok(())
    }
}

fn same(old: &Relief, new: &Relief, [left, up]: [usize; 2]) -> bool {
    let side = new.side;
    let [left, right] = [left.saturating_sub(1), (left + PATCH + 2).min(side)];
    (up.saturating_sub(1)..(up + PATCH + 2).min(side)).all(|row| {
        let row = row * side + left..row * side + right;
        old.heights[row.clone()] == new.heights[row.clone()] && old.paint[row.clone()] == new.paint[row]
    })
}

impl Show {
    pub(super) fn lay_grounds(&mut self, world: &mut World, places: &crate::eye::Known) -> Result<()> {
        let mut query = world.query::<(Entity, &Land), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        for entity in entities {
            let matrix = matrix_of(world, places, entity);
            if let Some(land) = world.get::<Land>(entity) {
                self.grounds
                    .show(&mut self.renderer, entity, land, matrix, self.round)?;
            }
        }
        let laid = self.grounds.laid.iter();
        let gone: Vec<_> = laid
            .filter(|(_, laid)| laid.seen != self.round)
            .map(|(entity, _)| *entity)
            .collect();
        for entity in gone {
            if let Some(laid) = self.grounds.laid.remove(&entity) {
                laid.remove(&mut self.renderer)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_patches_near_a_change_are_made_again() {
        let old = Relief::read(64.0, 64, "", "");
        let mut new = old.clone();
        new.heights[8 * 65 + 8] = 1.0;
        assert!(!same(&old, &new, [0, 0]));
        assert!(same(&old, &new, [16, 0]) && same(&old, &new, [48, 48]));
        new.heights[8 * 65 + 16] = 1.0;
        assert!(!same(&old, &new, [16, 0]));
    }

    #[test]
    fn grass_grows_only_where_it_is_painted() {
        let mut relief = Relief::read(16.0, 16, "", "");
        let mut mesh = Mesh::default();
        blades(&relief, [0, 0], 4.0, 0.3, &mut mesh);
        assert_eq!(mesh.triangle_count(), 16 * 16 * 4 * 2);
        relief.paint.fill(2);
        let mut bare = Mesh::default();
        blades(&relief, [0, 0], 4.0, 0.3, &mut bare);
        assert_eq!(bare.triangle_count(), 0);
        assert_eq!(soil(&relief, [0, 0]).triangle_count(), 16 * 16 * 2);
    }
}

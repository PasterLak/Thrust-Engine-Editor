use super::key::Key;
use super::painter::Painter;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use thrust_asset::{Mesh, Vertex, encode_normal};
use thrust_core::Result;
use thrust_core::math::{Affine3A, Mat3, Vec2, Vec3};
use thrust_ecs::Entity;
use thrust_gl::{Instance, Material, Motion, SceneDesc, SceneMesh, Visibility};
use thrust_physics::{Cloth as Weave, ClothDesc, Wind};
use thrust_play::{Cloth, Folds, Shape, Weaves};
use thrust_scene::{InstanceId, MaterialId, MeshId};

const AWAY: Vec3 = Vec3::new(0.0, -5000.0, 0.0);
const SETTLING: u32 = 240;
const STEP: f32 = 1.0 / 60.0;
const MOST: u32 = 64;
const SHORTEST: f32 = 0.01;
const TURNED: f32 = 1e-3;
const LOOMS: usize = 3;

pub type Worn = Option<(usize, [f32; 8])>;

#[derive(Clone, Copy)]
struct Knot {
    first: u32,
    share: Vec2,
    out: f32,
}

enum Sim {
    Settles(Receiver<Weave>),
    Hangs(Box<Weave>),
    Sways(Receiver<Box<Weave>>),
    Given(Arc<Folds>),
    Lost,
}

struct Gust {
    weave: Box<Weave>,
    delta: f32,
    wind: Wind,
    back: Sender<Box<Weave>>,
}

struct Part {
    material: usize,
    mesh: Mesh,
    knots: Vec<Knot>,
}

pub struct Drape {
    pub entity: Entity,
    pub key: Key,
    #[cfg(feature = "live")]
    solid: (Shape, String),
    pub matrix: Affine3A,
    desc: ClothDesc,
    frame: Mat3,
    materials: Vec<(Material, Worn)>,
    parts: Vec<Part>,
    stride: usize,
    sim: Sim,
    wind: Wind,
    reach: f32,
    first_material: usize,
    slot: Option<(MeshId, InstanceId)>,
    hidden: bool,
    seen: bool,
    fresh: bool,
    ready: bool,
    solid_sim: bool,
}

#[derive(Default)]
pub struct Drapes {
    pub list: Vec<Drape>,
    looms: Vec<Sender<Gust>>,
}

pub struct Bolt {
    pub ready: bool,
    pub materials: Vec<(Material, Worn)>,
    pub parts: Vec<(usize, Mesh)>,
}

pub fn describe(own: &Cloth, matrix: &Affine3A) -> Option<ClothDesc> {
    let [hoist, edge, fly] = [own.hoist, own.edge, own.fly].map(|way| matrix.transform_vector3(way));
    let size = Vec2::new(fly.length(), edge.length());
    let sound = size.min_element() > SHORTEST && size.is_finite() && hoist.is_finite();
    let desc = ClothDesc {
        cells: [own.cells_out, own.cells_along].map(|count| count.clamp(2, MOST) as usize),
        size,
        mass_per_area: own.weight.max(0.02),
        bend_compliance: own.bend.max(0.0),
        hoist,
        edge: edge.normalize_or_zero(),
        fly: fly.normalize_or_zero(),
        pole_radius: own.pole.max(0.0),
    };
    (sound && desc.edge.cross(desc.fly).length() > 0.5).then_some(desc)
}

pub fn same(one: &ClothDesc, two: &ClothDesc) -> bool {
    let near = |a: Vec3, b: Vec3| a.abs_diff_eq(b, TURNED);
    one.cells == two.cells
        && one.size.abs_diff_eq(two.size, TURNED)
        && near(one.hoist, two.hoist)
        && near(one.edge, two.edge)
        && near(one.fly, two.fly)
        && [one.mass_per_area, one.bend_compliance, one.pole_radius]
            == [two.mass_per_area, two.bend_compliance, two.pole_radius]
}

fn tie(desc: &ClothDesc, mesh: &Mesh, frame: &Mat3) -> Vec<Knot> {
    let [columns, rows] = desc.cells;
    let out = desc.edge.cross(desc.fly).normalize_or_zero();
    let axes = Mat3::from_cols(desc.fly * desc.size.x, desc.edge * desc.size.y, out).inverse();
    let knot = |vertex: &Vertex| {
        let own = axes * (*frame * Vec3::from(vertex.position) - desc.hoist);
        let spot = own.truncate().clamp(Vec2::ZERO, Vec2::ONE) * Vec2::new(columns as f32, rows as f32);
        let cell = spot
            .floor()
            .min(Vec2::new(columns as f32 - 1.0, rows as f32 - 1.0));
        Knot {
            first: cell.y as u32 * (columns as u32 + 1) + cell.x as u32,
            share: spot - cell,
            out: own.z,
        }
    };
    mesh.vertices.iter().map(knot).collect()
}

pub fn sheet(own: &Cloth) -> Mesh {
    let [columns, rows] = [own.cells_out, own.cells_along].map(|count| count.clamp(2, MOST));
    let mut mesh = Mesh::default();
    for row in 0..=rows {
        for column in 0..=columns {
            let share = Vec2::new(column as f32 / columns as f32, row as f32 / rows as f32);
            let place = own.hoist + own.fly * share.x + own.edge * share.y;
            mesh.vertices.push(Vertex {
                position: place.to_array(),
                normal: encode_normal(own.fly.cross(own.edge).normalize_or(Vec3::Z).to_array()),
                uv: share.to_array(),
            });
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let a = row * (columns + 1) + column;
            let (b, c, d) = (a + 1, a + columns + 1, a + columns + 2);
            mesh.indices.extend([a, b, c, b, d, c]);
        }
    }
    mesh
}

fn settle(desc: ClothDesc, wind: Wind) -> Sim {
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        let mut weave = Weave::new(desc);
        (0..SETTLING).for_each(|_| weave.advance(STEP, wind));
        let _ = sender.send(weave);
    });
    Sim::Settles(receiver)
}

fn loom() -> Sender<Gust> {
    let (sender, gusts) = channel::<Gust>();
    std::thread::spawn(move || {
        for mut gust in gusts {
            gust.weave.advance(gust.delta, gust.wind);
            let _ = gust.back.send(gust.weave);
        }
    });
    sender
}

impl Drape {
    #[cfg(feature = "live")]
    pub fn solid(&self) -> (Shape, String) {
        self.solid.clone()
    }

    pub fn breeze(own: &Cloth) -> Wind {
        Wind {
            velocity: own.wind,
            turbulence: own.turbulence.max(0.0),
        }
    }

    fn stand(&self) -> Affine3A {
        let place = if self.hidden {
            AWAY
        } else {
            self.matrix.translation.into()
        };
        Affine3A::from_translation(place)
    }

    fn catch(&mut self) -> bool {
        match &mut self.sim {
            Sim::Settles(coming) => {
                match coming.try_recv() {
                    Ok(weave) => self.sim = Sim::Hangs(Box::new(weave)),
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => self.sim = Sim::Lost,
                }
                self.fresh = true;
                true
            }
            Sim::Sways(coming) => {
                self.sim = coming.recv().map_or(Sim::Lost, Sim::Hangs);
                self.fresh = true;
                false
            }
            Sim::Hangs(_) | Sim::Given(_) | Sim::Lost => false,
        }
    }

    fn sway(&mut self, eye: Vec3, delta: f32, loom: &Sender<Gust>) {
        let near = eye.distance(self.matrix.translation.into()) <= self.reach;
        if !near || self.solid_sim || self.hidden || delta <= 0.0 {
            return;
        }
        self.sim = match std::mem::replace(&mut self.sim, Sim::Lost) {
            Sim::Hangs(weave) => {
                let (back, coming) = channel();
                let wind = self.wind;
                let gust = Gust {
                    weave,
                    delta,
                    wind,
                    back,
                };
                match loom.send(gust) {
                    Ok(()) => Sim::Sways(coming),
                    Err(refused) => Sim::Hangs(refused.0.weave),
                }
            }
            sim => sim,
        };
    }

    fn show(&mut self, renderer: &mut Painter) {
        let (Some((mesh, _)), true) = (self.slot, self.fresh) else {
            return;
        };
        let weave = match &self.sim {
            Sim::Hangs(weave) => (weave.positions(), weave.normals()),
            Sim::Given(folds) => (&folds.positions[..], &folds.normals[..]),
            _ => return,
        };
        for (part, own) in self.parts.iter().enumerate() {
            if let Some(vertices) = renderer.pose(mesh, part) {
                bend(vertices, &own.knots, weave, self.stride);
            }
        }
        self.fresh = false;
    }
}

fn bend(vertices: &mut [Vertex], knots: &[Knot], (positions, normals): (&[Vec3], &[Vec3]), stride: usize) {
    for (vertex, knot) in vertices.iter_mut().zip(knots) {
        let first = knot.first as usize;
        let mix = |list: &[Vec3]| {
            let above = list[first].lerp(list[first + 1], knot.share.x);
            let below = list[first + stride].lerp(list[first + stride + 1], knot.share.x);
            above.lerp(below, knot.share.y)
        };
        let normal = mix(normals).normalize_or(Vec3::Z);
        let side = if knot.out > SHORTEST * 0.1 { -1.0 } else { 1.0 };
        vertex.position = (mix(positions) - normal * knot.out).to_array();
        vertex.normal = encode_normal((normal * side).to_array());
    }
}

impl Drapes {
    pub fn begin(&mut self) {
        self.list.iter_mut().for_each(|drape| drape.seen = false);
    }

    pub fn keep(&mut self, entity: Entity, own: &Cloth, key: &Key, matrix: Affine3A, hidden: bool) -> bool {
        let Some(drape) = self.list.iter_mut().find(|drape| drape.entity == entity) else {
            return false;
        };
        let fits = drape.ready
            && drape.solid_sim == own.is_solid()
            && drape.key == *key
            && describe(own, &matrix).is_some_and(|desc| same(&desc, &drape.desc));
        if fits {
            (drape.seen, drape.hidden, drape.matrix) = (true, hidden, matrix);
            (drape.wind, drape.reach) = (Drape::breeze(own), own.reach);
        }
        fits
    }

    pub fn hang(
        &mut self,
        entity: Entity,
        own: &Cloth,
        (key, solid): (Key, (Shape, String)),
        matrix: Affine3A,
        bolt: Bolt,
    ) -> bool {
        let Some(desc) = describe(own, &matrix) else {
            return false;
        };
        let frame = Mat3::from(matrix.matrix3);
        let parts = bolt.parts.into_iter().map(|(material, mesh)| Part {
            material,
            knots: tie(&desc, &mesh, &frame),
            mesh,
        });
        let parts = parts.collect();
        let wind = Drape::breeze(own);
        let old = self.list.iter().position(|drape| drape.entity == entity);
        let old = old.map(|index| self.list.swap_remove(index));
        #[cfg(not(feature = "live"))]
        drop(solid);
        let sim = match old {
            Some(old) if same(&old.desc, &desc) && old.solid_sim == own.is_solid() => old.sim,
            _ if own.is_solid() => Sim::Hangs(Box::new(Weave::new(desc))),
            _ => settle(desc, wind),
        };
        self.list.push(Drape {
            entity,
            key,
            #[cfg(feature = "live")]
            solid,
            matrix,
            desc,
            frame,
            materials: bolt.materials,
            parts,
            stride: desc.cells[0] + 1,
            sim,
            wind,
            reach: own.reach,
            first_material: 0,
            slot: None,
            hidden: false,
            seen: true,
            fresh: true,
            ready: bolt.ready,
            solid_sim: own.is_solid(),
        });
        true
    }

    pub fn end(&mut self, renderer: &mut Painter) -> bool {
        for drape in self.list.iter().filter(|drape| !drape.seen) {
            if let Some((_, instance)) = drape.slot {
                renderer.guide(instance, Some(Affine3A::from_translation(AWAY)));
            }
        }
        self.list.retain(|drape| drape.seen);
        self.list.iter().any(|drape| drape.slot.is_none())
    }

    pub fn enter(&mut self, desc: &mut SceneDesc) {
        for drape in &mut self.list {
            drape.first_material = desc.materials.len();
            let materials = drape.materials.iter().map(|(material, _)| material.clone());
            desc.materials.extend(materials);
            let first = drape.first_material;
            let frame = Affine3A::from_mat3(drape.frame);
            let rest = |part: &Part| {
                let mut mesh = part.mesh.clone();
                for vertex in &mut mesh.vertices {
                    let place = frame.transform_point3(Vec3::from(vertex.position));
                    vertex.position = place.to_array();
                }
                (MaterialId(first + part.material), mesh)
            };
            drape.slot = Some((MeshId(desc.meshes.len()), InstanceId(desc.instances.len())));
            desc.meshes.push(SceneMesh {
                parts: drape.parts.iter().map(rest).collect(),
                flexible: true,
            });
            desc.instances.push(Instance {
                mesh: MeshId(desc.meshes.len() - 1),
                transform: drape.stand(),
                visibility: Visibility::Solid,
                motion: Motion::Guided,
            });
            drape.fresh = true;
        }
    }

    pub fn dress(&self, renderer: &mut Painter) -> Result<()> {
        for drape in self.list.iter().filter(|drape| drape.slot.is_some()) {
            for (index, (_, dress)) in drape.materials.iter().enumerate() {
                if let Some((shader, values)) = dress {
                    renderer.dress(MaterialId(drape.first_material + index), Some(*shader), *values)?;
                }
            }
        }
        Ok(())
    }

    pub fn take(&mut self, weaves: Option<&Weaves>) {
        for drape in self.list.iter_mut().filter(|drape| drape.solid_sim) {
            let given = weaves.and_then(|weaves| weaves.0.get(&drape.entity));
            let count = drape.stride * (drape.desc.cells[1] + 1);
            let Some(given) = given.filter(|given| given.positions.len() == count) else {
                if matches!(drape.sim, Sim::Given(_)) {
                    drape.sim = Sim::Hangs(Box::new(Weave::new(drape.desc)));
                    drape.fresh = true;
                }
                continue;
            };
            if !matches!(&drape.sim, Sim::Given(old) if old.step == given.step) {
                (drape.sim, drape.fresh) = (Sim::Given(given.clone()), true);
            }
        }
    }

    pub fn play(&mut self, renderer: &mut Painter, eye: Vec3, delta: f32) -> bool {
        let mut coming = false;
        if self.looms.is_empty() && !self.list.is_empty() {
            self.looms = (0..LOOMS).map(|_| loom()).collect();
        }
        for (index, drape) in self.list.iter_mut().enumerate() {
            coming |= drape.catch();
            if let Some((_, instance)) = drape.slot {
                renderer.guide(instance, Some(drape.stand()));
            }
            drape.show(renderer);
            drape.sway(eye, delta, &self.looms[index % LOOMS]);
        }
        coming
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_model_lies_on_the_cloth_and_goes_with_it() {
        let own = Cloth {
            fly: Vec3::X * 2.0,
            ..Cloth::default()
        };
        let matrix = Affine3A::from_rotation_y(0.7);
        let desc = describe(&own, &matrix).unwrap();
        let frame = Mat3::from(matrix.matrix3);
        let mut mesh = sheet(&Cloth {
            cells_out: 5,
            cells_along: 3,
            fly: own.fly,
            ..Cloth::default()
        });
        let knots = tie(&desc, &mesh, &frame);
        let weave = Weave::new(desc);
        let before = mesh.vertices.clone();
        bend(
            &mut mesh.vertices,
            &knots,
            (weave.positions(), weave.normals()),
            desc.cells[0] + 1,
        );
        for (vertex, old) in mesh.vertices.iter().zip(&before) {
            let place = frame * Vec3::from(old.position);
            assert!(place.distance(Vec3::from(vertex.position)) < 0.03);
        }
        let held = frame * own.hoist;
        assert!(held.distance(Vec3::from(mesh.vertices[0].position)) < 1e-4);
    }

    #[test]
    fn a_cloth_sways_aside_and_stands_while_time_stands() {
        let desc = describe(&Cloth::default(), &Affine3A::IDENTITY).unwrap();
        let mut world = thrust_ecs::World::new(thrust_ecs::WorldLimits::default());
        let mut drape = Drape {
            entity: world.spawn(()).unwrap(),
            key: Key::of(&thrust_play::Look::default(), 0),
            #[cfg(feature = "live")]
            solid: (Shape::Box, String::new()),
            matrix: Affine3A::IDENTITY,
            desc,
            frame: Mat3::IDENTITY,
            materials: Vec::new(),
            parts: Vec::new(),
            stride: 1,
            sim: Sim::Hangs(Box::new(Weave::new(desc))),
            wind: Drape::breeze(&Cloth::default()),
            reach: 10.0,
            first_material: 0,
            slot: None,
            hidden: false,
            seen: true,
            fresh: false,
            ready: true,
            solid_sim: false,
        };
        let loom = loom();
        drape.sway(Vec3::ZERO, 0.0, &loom);
        assert!(matches!(drape.sim, Sim::Hangs(_)));
        drape.sway(Vec3::X * 1000.0, STEP, &loom);
        assert!(matches!(drape.sim, Sim::Hangs(_)));
        drape.sway(Vec3::ZERO, STEP, &loom);
        assert!(matches!(drape.sim, Sim::Sways(_)));
        drape.catch();
        assert!(matches!(drape.sim, Sim::Hangs(_)) && drape.fresh);
    }

    #[test]
    fn a_cloth_without_width_is_refused() {
        let flat = Cloth {
            fly: Vec3::NEG_Y,
            ..Cloth::default()
        };
        assert!(describe(&flat, &Affine3A::IDENTITY).is_none());
    }
}

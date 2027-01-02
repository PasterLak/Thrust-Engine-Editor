mod blows;
pub(crate) mod colliders;
mod cords;
pub mod draping;
mod float;
mod joints;
mod layers;
mod near;
mod oneway;
mod pieces;
mod reading;
mod solid;
mod stride;
mod wheels;

use crate::eye::{Above, Known, matrix_of, places};
pub use blows::Blow;
use rapier3d::prelude::{
    ActiveCollisionTypes, ColliderBuilder, ColliderHandle, InteractionGroups, PhysicsWorld, Pose,
    RigidBodyBuilder, RigidBodyHandle, Rotation, SharedShape, TriMeshFlags, Vector,
};
use reading::{Loose, Reader, Row};
pub use solid::{Solid, Surface};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use thrust_core::math::{Affine3A, Quat, Vec3};
use thrust_core::{QuickMap, QuickSet, Result};
use thrust_ecs::{Entity, Without, World};
use thrust_play::{
    Body, Car, CharacterController, Collider, Elsewhere, Figure, Gravity, Land, Look, Motion, Place, Polygon,
    Relief, Shape, Shatters, Space, Sprite, Thing, TileKind, Tiles, Touch, Touches,
};

const THICK: f32 = 0.05;
const STEEPEST: f32 = 0.6;
const SMALLEST: f32 = 0.001;
const FLAT: f32 = 0.5;
const ROUNDING: f32 = 1e-5;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Form {
    Solid(Shape),
    Flat(Figure),
    Polygon,
    Tiles,
    Character { tall: f32, radius: f32, lift: f32 },
    Land(f32, u32),
    Chassis(Vec3, bool),
}

#[derive(Clone, PartialEq)]
pub(crate) struct Key {
    form: Form,
    own: Option<Collider>,
    model: String,
    kinds: String,
    size: Vec3,
    motion: Motion,
    numbers: [f32; 4],
    weight: [f32; 2],
    upright: bool,
    trigger: bool,
    one_way: bool,
    layers: InteractionGroups,
    edition: u32,
    away: bool,
    pieces: Vec<pieces::Piece>,
}

#[derive(Clone, Copy, PartialEq)]
struct State {
    place: (Vec3, Quat),
    velocity: Vec3,
    spin: Vec3,
}

struct Kept {
    handle: RigidBodyHandle,
    key: Key,
    state: State,
    shown: (Vec3, Vec3),
    round: u32,
    buoyancy: f32,
    reach: f32,
    kin: near::Kin,
    known: bool,
}

struct Found {
    entity: Entity,
    key: Key,
    state: State,
    shown: (Vec3, Vec3),
    nested: bool,
    through: bool,
    asleep: bool,
    buoyancy: f32,
}

#[derive(Default)]
pub struct Physics {
    world: PhysicsWorld,
    kept: QuickMap<Entity, Kept>,
    owners: QuickMap<ColliderHandle, Entity>,
    pairs: HashSet<(Entity, Entity)>,
    met: Vec<stride::Met>,
    solids: HashMap<String, Arc<Solid>>,
    ties: joints::Ties,
    cords: cords::Cords,
    blows: Vec<Blow>,
    dozing: Vec<RigidBodyHandle>,
    layers: layers::Layers,
    edition: u32,
    #[cfg(feature = "live")]
    prepared: u32,
    round: u32,
    flat: bool,
}

impl Form {
    fn is_flat(self) -> bool {
        matches!(
            self,
            Self::Flat(_) | Self::Polygon | Self::Tiles | Self::Chassis(_, true)
        )
    }
}

fn vector(value: Vec3) -> Vector {
    Vector::from_array(value.to_array())
}

fn plain(value: Vector) -> Vec3 {
    Vec3::from_array(value.to_array())
}

fn pose((position, turn): (Vec3, Quat)) -> Pose {
    Pose::from_parts(vector(position), Rotation::from_array(turn.to_array()))
}

fn flat(figure: Figure, half: Vec3) -> Option<ColliderBuilder> {
    Some(match figure {
        Figure::Square | Figure::Rounded => ColliderBuilder::cuboid(half.x, half.y, FLAT),
        Figure::Circle => ColliderBuilder::ball(half.x.max(half.y)),
        Figure::Triangle => {
            let corners = [(-half.x, -half.y), (half.x, -half.y), (0.0, half.y)];
            let points: Vec<_> = corners
                .iter()
                .flat_map(|(x, y)| [-FLAT, FLAT].map(|z| Vector::new(*x, *y, z)))
                .collect();
            ColliderBuilder::new(SharedShape::convex_hull(&points)?)
        }
    })
}

fn slope(corners: [thrust_core::math::Vec2; 4], scale: Vec3) -> Option<SharedShape> {
    let points: Vec<_> = corners
        .iter()
        .flat_map(|corner| [-FLAT, FLAT].map(|z| vector((*corner * scale.truncate()).extend(z))))
        .collect();
    SharedShape::convex_hull(&points)
}

fn polygon(key: &Key) -> Option<ColliderBuilder> {
    let numbers: Vec<f32> = key
        .model
        .split(' ')
        .filter_map(|word| word.parse().ok())
        .collect();
    let points: Vec<_> = numbers
        .as_chunks::<2>()
        .0
        .iter()
        .map(|point| (*point).into())
        .collect();
    let pieces = thrust_play::triangles(&points).into_iter().filter_map(|corners| {
        let points: Vec<_> = corners
            .iter()
            .flat_map(|corner| [-FLAT, FLAT].map(|z| vector((*corner * key.size.truncate()).extend(z))))
            .collect();
        Some((
            pose((Vec3::ZERO, Quat::IDENTITY)),
            SharedShape::convex_hull(&points)?,
        ))
    });
    let pieces: Vec<_> = pieces.collect();
    (!pieces.is_empty()).then(|| ColliderBuilder::compound(pieces))
}

fn tiles(key: &Key, wanted: TileKind) -> Option<ColliderBuilder> {
    let scale = key.size.abs().max(Vec3::splat(SMALLEST));
    let blocks = Tiles::blocks_of(&key.model, |cell| TileKind::of(&key.kinds, cell) == wanted);
    let slopes = if wanted == TileKind::Solid {
        Tiles::slopes(&key.model, &key.kinds)
    } else {
        Vec::new()
    };
    let slopes = slopes.into_iter().filter_map(|corners| {
        let place = pose((Vec3::ZERO, Quat::IDENTITY));
        Some((place, slope(corners, scale)?))
    });
    let shapes: Vec<_> = blocks
        .into_iter()
        .map(|[low, high]| {
            let half = (high - low) * 0.5 * scale.truncate();
            let middle = (low + high) * 0.5 * scale.truncate();
            let place = pose((middle.extend(0.0), Quat::IDENTITY));
            (place, SharedShape::cuboid(half.x, half.y, FLAT))
        })
        .chain(slopes)
        .collect();
    (!shapes.is_empty()).then(|| ColliderBuilder::compound(shapes))
}

fn land(key: &Key, wide: f32, cells: u32) -> Option<ColliderBuilder> {
    let (points, triangles) = Relief::read(wide, cells, &key.model, "").surface();
    let points = points.iter().map(|point| vector(*point * key.size)).collect();
    ColliderBuilder::trimesh_with_flags(points, triangles, TriMeshFlags::FIX_INTERNAL_EDGES).ok()
}

fn shape(key: &Key, solid: Option<&Solid>) -> Option<ColliderBuilder> {
    let size = key.size.abs().max(Vec3::splat(SMALLEST));
    let half = size * 0.5;
    let round = half.x.max(half.z);
    let shape = match key.form {
        Form::Solid(shape) => shape,
        Form::Flat(figure) => return flat(figure, half),
        Form::Polygon => return polygon(key),
        Form::Tiles => return tiles(key, TileKind::Solid),
        Form::Land(wide, cells) => return land(key, wide, cells),
        Form::Chassis(own, flat) => {
            let half = (own * key.size).abs().max(Vec3::splat(SMALLEST)) * 0.5;
            let deep = if flat { FLAT } else { half.z };
            return Some(ColliderBuilder::cuboid(half.x, half.y, deep));
        }
        Form::Character { tall, radius, lift } => {
            let low = lift * size.y + stride::SKIN;
            let high = (low + tall * size.y - stride::SKIN).max(low + SMALLEST * 4.0);
            let wide = (radius * size.x.max(size.z)).clamp(SMALLEST, (high - low) * 0.5 - SMALLEST);
            let [low, high] = [low + wide, high - wide].map(|y| vector(Vec3::Y * y));
            return Some(ColliderBuilder::new(SharedShape::capsule(low, high, wide)));
        }
    };
    Some(match shape {
        Shape::Box => ColliderBuilder::cuboid(half.x, half.y, half.z),
        Shape::Ball => ColliderBuilder::ball(half.max_element()),
        Shape::Cylinder => ColliderBuilder::cylinder(half.y, round),
        Shape::Cone => ColliderBuilder::cone(half.y, round),
        Shape::Plane => ColliderBuilder::cuboid(half.x, THICK, half.z).translation(vector(Vec3::Y * -THICK)),
        Shape::Model => {
            let solid = solid?;
            ColliderBuilder::new(
                if key.motion == Motion::Free || crate::shards::is_piece(&key.model) {
                    solid.hull(key.size)?
                } else {
                    solid.mesh(key.size)?
                },
            )
        }
    })
}

fn split(matrix: &Affine3A) -> (Vec3, (Vec3, Quat)) {
    let (size, turn, position) = matrix.to_scale_rotation_translation();
    (size, (position, turn.normalize()))
}

impl Physics {
    pub fn knows(&self, model: &str) -> bool {
        self.solids.contains_key(model)
    }

    pub fn solid(&self, model: &str) -> Option<Arc<Surface>> {
        self.solids.get(model)?.surface()
    }

    pub fn learn(&mut self, model: String, solid: Arc<Solid>) {
        self.edition += 1;
        self.solids.insert(model, solid);
    }

    pub fn clear(&mut self) {
        let (solids, edition) = (std::mem::take(&mut self.solids), self.edition);
        *self = Self {
            solids,
            edition,
            ..Self::default()
        };
    }

    fn gather(&mut self, world: &mut World) -> Result<(Vec<Found>, std::sync::Arc<Known>)> {
        let mut query = world.query::<(Entity, &CharacterController), ()>()?;
        let characters = query.on(world)?;
        let characters = characters.iter().map(|(entity, own)| {
            let form = Form::Character {
                tall: own.stature,
                radius: own.radius,
                lift: own.feet,
            };
            (entity, form)
        });
        let characters: QuickMap<_, _> = characters.collect();
        let mut query = world.query::<(Entity, &Collider), ()>()?;
        let shapes = query.on(world)?;
        let shapes: QuickMap<_, _> = shapes.iter().map(|(entity, own)| (entity, *own)).collect();
        let flat = world.resource::<Space>().is_some_and(|space| space.flat);
        let mut reader = Reader {
            characters,
            shapes,
            flat,
            edition: self.edition,
            layers: std::mem::take(&mut self.layers),
            nested: false,
        };
        let mut query = world.query::<Row, ()>()?;
        let mut found: Vec<_> = query.on(world)?.iter().map(|row| reader.read(row)).collect();
        let bodies = found.len();
        if !reader.shapes.is_empty() {
            let mut query = world.query::<Loose, Without<Body>>()?;
            let fixed = Body {
                motion: Motion::Fixed,
                ..Body::default()
            };
            let loose = query.on(world)?;
            let loose = loose
                .iter()
                .map(|(entity, place, _, look, thing, sprite, tiles, text)| {
                    reader.read((entity, place, &fixed, look, thing, sprite, tiles, text))
                });
            found.extend(loose);
        }
        let nested = reader.nested;
        self.layers = reader.layers;
        let known = if nested {
            places(world)?
        } else {
            Default::default()
        };
        if nested && found.len() > bodies {
            pieces::join(world, &known, &mut found, bodies);
        }
        let mut above = Above::default();
        for found in found.iter_mut().filter(|_| nested) {
            if world
                .get::<Thing>(found.entity)
                .is_some_and(|thing| thing.parent != 0)
            {
                (found.key.size, found.state.place) = split(&above.matrix(world, &known, found.entity));
                found.nested = true;
            }
        }
        let mut query = world.query::<(Entity, &Car, Option<&Look>, Option<&Sprite>), ()>()?;
        let cars = query.on(world)?;
        let bare = cars
            .iter()
            .filter(|(_, _, look, sprite)| look.is_none() && sprite.is_none());
        let cars: QuickMap<_, _> = bare.map(|(entity, car, ..)| (entity, car.size)).collect();
        let mut query = world.query::<(Entity, &Polygon), ()>()?;
        let polygons = query.on(world)?;
        let polygons = polygons.iter().map(|(entity, polygon)| {
            let points = polygon
                .points
                .iter()
                .map(|point| format!("{} {}", point.x, point.y));
            (entity, points.collect::<Vec<_>>().join(" "))
        });
        let mut polygons: QuickMap<_, _> = polygons.collect();
        let mut query = world.query::<(Entity, &Shatters), ()>()?;
        let gone = query.on(world)?;
        let gone: QuickSet<_> = gone
            .iter()
            .filter(|(_, own)| own.done)
            .map(|(entity, _)| entity)
            .collect();
        found.retain(|found| !gone.contains(&found.entity));
        let mut query = world.query::<(Entity, &Elsewhere), ()>()?;
        let away = query.on(world)?;
        let away: QuickSet<_> = away.iter().map(|(entity, _)| entity).collect();
        for found in found.iter_mut().filter(|_| !away.is_empty()) {
            if found.key.motion != Motion::Fixed && away.contains(&found.entity) {
                (found.key.motion, found.key.away) = (Motion::Carried, true);
            }
        }
        let mut query = world.query::<(Entity, &Land), ()>()?;
        let lands = query.on(world)?;
        let lands: QuickMap<_, _> = lands.iter().collect();
        for found in &mut found {
            if found.key.own.is_none()
                && !matches!(found.key.form, Form::Character { .. })
                && let Some(points) = polygons.remove(&found.entity)
            {
                (found.key.form, found.key.model) = (Form::Polygon, points);
            }
            if let Some(size) = cars.get(&found.entity).filter(|_| found.key.own.is_none()) {
                found.key.form = Form::Chassis(*size, flat);
            }
            if let Some(land) = lands.get(&found.entity) {
                found.key.form = Form::Land(land.size, land.cells);
                found.key.own = None;
                found.key.model.clone_from(&land.heights);
                found.key.motion = Motion::Fixed;
            }
            if found.key.form.is_flat() {
                found.state.place.0.z = 0.0;
            }
        }
        Ok((found, known))
    }

    fn insert(&mut self, found: &Found) -> Option<RigidBodyHandle> {
        let key = &found.key;
        let whole = colliders::build(key, self.solids.get(&key.model).map(Arc::as_ref));
        let own = whole.map(|collider| (collider, key.one_way));
        let open = (key.form == Form::Tiles)
            .then(|| tiles(key, TileKind::OneWay))
            .flatten();
        let colliders: Vec<_> = own
            .into_iter()
            .chain(open.map(|collider| (collider, true)))
            .chain(
                pieces::build(key, &self.solids)
                    .into_iter()
                    .map(|own| (own, key.one_way)),
            )
            .collect();
        if colliders.is_empty() {
            return None;
        }
        let [density, friction, bounce, drag] = key.numbers.map(|value| value.max(0.0));
        let [mass, spin_drag] = key.weight;
        let rests = found.asleep && [found.state.velocity, found.state.spin] == [Vec3::ZERO; 2];
        let builder = match key.motion {
            Motion::Fixed => RigidBodyBuilder::fixed(),
            Motion::Free => RigidBodyBuilder::dynamic(),
            Motion::Carried => RigidBodyBuilder::kinematic_position_based(),
        };
        let mut builder = builder
            .pose(pose(found.state.place))
            .linvel(vector(found.state.velocity))
            .angvel(vector(found.state.spin.map(f32::to_radians)))
            .linear_damping(drag)
            .angular_damping(if spin_drag < 0.0 { drag } else { spin_drag })
            .ccd_enabled(key.motion == Motion::Free);
        if key.upright {
            builder = builder.lock_rotations();
        }
        if key.form.is_flat() {
            builder =
                builder
                    .enabled_translations(true, true, false)
                    .enabled_rotations(false, false, !key.upright);
        }
        if key.motion != Motion::Free {
            self.cords.stir();
        }
        let handle = self.world.bodies.insert(builder);
        if rests && key.motion == Motion::Free {
            self.dozing.push(handle);
        }
        let shapes: Vec<_> = colliders.iter().map(|(own, _)| own.clone()).collect();
        let shares = pieces::weigh(&shapes, mass);
        for ((collider, open), share) in colliders.into_iter().zip(shares) {
            let collider = if mass > 0.0 {
                collider.mass(share)
            } else {
                collider.density(density.max(SMALLEST))
            };
            let collider = collider
                .friction(friction)
                .restitution(bounce)
                .collision_groups(key.layers)
                .sensor(key.trigger);
            let collider = if key.away || matches!(key.form, Form::Character { .. }) {
                collider.active_collision_types(ActiveCollisionTypes::all())
            } else {
                collider
            };
            let collider = oneway::mark(collider, open);
            let world = &mut self.world;
            let collider = world
                .colliders
                .insert_with_parent(collider, handle, &mut world.bodies);
            self.owners.insert(collider, found.entity);
        }
        Some(handle)
    }

    fn remove(&mut self, handle: RigidBodyHandle) {
        self.cords.stir();
        if let Some(body) = self.world.bodies.get(handle) {
            for collider in body.colliders() {
                self.owners.remove(collider);
            }
        }
        self.world.remove_body(handle);
    }

    fn put(&mut self, mut found: Found) {
        let known = self.kept.get_mut(&found.entity);
        if let Some(kept) = &known
            && found.nested
            && (kept.key.size - found.key.size).length() <= kept.key.size.length() * ROUNDING
        {
            found.key.size = kept.key.size;
        }
        let same = known.filter(|kept| kept.key == found.key);
        let Some(kept) = same else {
            if let Some(old) = self.kept.remove(&found.entity) {
                self.remove(old.handle);
            }
            if let Some(handle) = self.insert(&found) {
                let Found {
                    entity,
                    key,
                    state,
                    shown,
                    buoyancy,
                    ..
                } = found;
                let round = self.round;
                let reach = self.reach(handle);
                self.kept.insert(
                    entity,
                    Kept {
                        handle,
                        key,
                        state,
                        shown,
                        round,
                        buoyancy,
                        reach,
                        kin: near::Kin::default(),
                        known: false,
                    },
                );
            }
            return;
        };
        kept.round = self.round;
        kept.buoyancy = found.buoyancy;
        let Some(body) = self.world.bodies.get_mut(kept.handle) else {
            return;
        };
        oneway::let_through(body, found.through);
        let moved = if found.nested {
            found.state.place.0.distance(kept.state.place.0) > 1e-4
                || found.state.place.1.angle_between(kept.state.place.1) > 1e-3
        } else {
            found.shown != kept.shown
        };
        if moved {
            let character = !kept.key.away && matches!(kept.key.form, Form::Character { .. });
            if kept.key.motion == Motion::Carried && !character {
                body.set_next_kinematic_position(pose(found.state.place));
            } else {
                body.set_position(pose(found.state.place), true);
            }
            (kept.state.place, kept.shown) = (found.state.place, found.shown);
        }
        if kept.key.motion == Motion::Free {
            if found.state.velocity != kept.state.velocity {
                body.set_linvel(vector(found.state.velocity), true);
            }
            if found.state.spin != kept.state.spin {
                body.set_angvel(vector(found.state.spin.map(f32::to_radians)), true);
            }
        }
    }

    fn contacts(&mut self, grounded: &mut HashSet<Entity>) -> [Vec<Touch>; 2] {
        let mut touches = Vec::new();
        let mut pairs = HashSet::with_capacity(self.pairs.len());
        for pair in self.world.narrow_phase.contact_pairs() {
            if !pair.has_any_active_contact() || oneway::is_passed(&self.world.colliders, pair) {
                continue;
            }
            let owner = |collider| self.owners.get(&collider).copied();
            let Some((mut first, mut second)) = owner(pair.collider1).zip(owner(pair.collider2)) else {
                continue;
            };
            let mut normal = Vec3::ZERO;
            for manifold in pair.manifolds() {
                normal = plain(manifold.data.normal);
                if normal.y > STEEPEST {
                    grounded.insert(second);
                } else if normal.y < -STEEPEST {
                    grounded.insert(first);
                }
            }
            if self.is_character(second) && (!self.is_character(first) || second < first) {
                (first, second) = (second, first);
            }
            if !self.pairs.contains(&(first, second)) {
                let speed = |entity| {
                    self.kept
                        .get(&entity)
                        .map_or(Vec3::ZERO, |kept| kept.state.velocity)
                };
                touches.push(Touch {
                    first,
                    second,
                    speed: (speed(first) - speed(second)).dot(normal).abs(),
                });
            }
            pairs.insert((first, second));
        }
        for met in &self.met {
            let (mut first, mut second) = met.pair;
            if self.is_character(second) && second < first {
                (first, second) = (second, first);
            }
            if pairs.insert((first, second)) && !self.pairs.contains(&(first, second)) {
                touches.push(Touch {
                    first,
                    second,
                    speed: met.speed,
                });
            }
        }
        for (one, two, inside) in self.world.narrow_phase.intersection_pairs() {
            let owner = |collider| self.owners.get(&collider).copied();
            if inside && let Some((first, second)) = owner(one).zip(owner(two)) {
                if !self.pairs.contains(&(first, second)) {
                    touches.push(Touch {
                        first,
                        second,
                        speed: 0.0,
                    });
                }
                pairs.insert((first, second));
            }
        }
        let mut over: Vec<_> = self.pairs.difference(&pairs).collect();
        over.sort_unstable();
        let ended = over.into_iter().map(|(first, second)| Touch {
            first: *first,
            second: *second,
            speed: 0.0,
        });
        let ended = ended.collect();
        self.pairs = pairs;
        [touches, ended]
    }

    pub fn step(&mut self, world: &mut World, delta: f32) -> Result<()> {
        let (found, known) = self.gather(world)?;
        self.know_shards(&found);
        self.round = self.round.wrapping_add(1).max(1);
        if found.is_empty() && self.kept.is_empty() {
            return Ok(());
        }
        found.into_iter().for_each(|found| self.put(found));
        let round = self.round;
        let gone: Vec<_> = self.kept.extract_if(|_, kept| kept.round != round).collect();
        for (_, kept) in gone {
            self.remove(kept.handle);
        }
        self.know_kin(world);
        self.tie(world)?;
        self.lay(world)?;
        let pull = world
            .resource::<Gravity>()
            .map_or(Vec3::ZERO, |gravity| gravity.pull);
        self.world.gravity = vector(pull);
        self.float(world, pull, delta);
        self.world.integration_parameters.dt = delta;
        self.stride(world, pull, delta)?;
        let axles = wheels::axles(world)?;
        self.drive(world, &axles, delta);
        self.cords.step(&mut self.world, delta);
        self.world.step_with_events(&oneway::Hooks, &());
        self.hush();
        let mut grounded = HashSet::new();
        let [list, ended] = self.contacts(&mut grounded);
        self.feel_blows(world)?;
        for (entity, kept) in &mut self.kept {
            let Some(body) = self.world.bodies.get(kept.handle) else {
                continue;
            };
            let character = !kept.key.away && matches!(kept.key.form, Form::Character { .. });
            if kept.key.motion != Motion::Free && !(character && kept.key.motion == Motion::Carried) {
                continue;
            }
            let on_ground = grounded.contains(entity);
            let still =
                body.is_sleeping() && kept.state.velocity == Vec3::ZERO && kept.state.spin == Vec3::ZERO;
            if still {
                continue;
            }
            let position = body.position();
            let turn = Quat::from_array(position.rotation.to_array()).normalize();
            let (velocity, spin) = if character {
                (kept.state.velocity, Vec3::ZERO)
            } else if body.is_sleeping() {
                (Vec3::ZERO, Vec3::ZERO)
            } else {
                (plain(body.linvel()), plain(body.angvel()).map(f32::to_degrees))
            };
            kept.state = State {
                place: (plain(position.translation), turn),
                velocity,
                spin,
            };
            let above = world.get::<Thing>(*entity).map_or(0, |thing| thing.parent);
            let above = known.get(&above).map(|parent| matrix_of(world, &known, *parent));
            if let Some(mut place) = world.get_mut::<Place>(*entity) {
                match above {
                    Some(above) => {
                        let global = Affine3A::from_scale_rotation_translation(
                            kept.key.size,
                            turn,
                            kept.state.place.0,
                        );
                        let (_, (position, turn)) = split(&(above.inverse() * global));
                        place.position = position;
                        place.set_turn(turn);
                    }
                    None => {
                        let depth = place.position.z;
                        place.position = kept.state.place.0;
                        if kept.key.form.is_flat() {
                            place.position.z = depth;
                        }
                        if !kept.key.upright {
                            place.set_turn(turn);
                        }
                    }
                }
                kept.shown = (place.position, place.rotation);
            }
            if let Some(mut own) = world.get_mut::<Body>(*entity) {
                let on_ground = if character { own.grounded } else { on_ground };
                (own.velocity, own.spin, own.grounded) = (velocity, spin, on_ground);
            }
        }
        self.roll(world, &axles);
        self.feel(world, delta);
        self.show_cords(world);
        if let Some(mut touches) = world.resource_mut::<Touches>() {
            (touches.list, touches.ended) = (list, ended);
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

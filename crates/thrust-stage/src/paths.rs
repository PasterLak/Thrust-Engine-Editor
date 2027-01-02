use crate::eye::{matrix_of, places};
use crate::flat_ways::Plane;
use crate::physics::Physics;
use crate::shapes;
use std::collections::HashMap;
use thrust_core::Result;
use thrust_core::math::{Affine3A, Quat, Vec3};
use thrust_ecs::{Entity, World};
use thrust_navigation::{
    Builder, Crowd, GROUND, Gait, ItemId, Mesh, Obstacle, Scenery, Shape as Size, State, WalkerId,
};
use thrust_play::{
    Actor, Body, CharacterController, Land, Look, Motion, Name, Place, Shape, Space, Thing, Walker, is_meant,
};

const MOST_TILES: usize = 16_384;
const MOST_WALKERS: usize = 512;
const MOST_NODES: usize = 8192;
const LOOK_AGAIN: u32 = 15;
const AT_ONCE: usize = 4;
const MANY: usize = 24;
const REACH: Vec3 = Vec3::new(1.5, 3.0, 1.5);
const QUICK: f32 = 8.0;
const WIDEST: f32 = 1.5;
const BRAKE: f32 = 3.0;
const SLOWEST: f32 = 0.25;

struct Laid {
    matrix: Affine3A,
    shape: Shape,
    model: String,
    item: ItemId,
    seen: u32,
}

pub struct Paths {
    scenery: Scenery,
    mesh: Mesh,
    builder: Builder,
    crowd: Crowd,
    laid: HashMap<Entity, Laid>,
    walkers: HashMap<Entity, WalkerId>,
    round: u32,
}

struct Seen {
    entity: Entity,
    id: WalkerId,
    ground: Vec3,
}

impl Paths {
    fn new() -> Result<Self> {
        let size = Size::default();
        Ok(Self {
            scenery: Scenery::new(size),
            mesh: Mesh::new(size, MOST_TILES)?,
            builder: Builder::new(size),
            crowd: Crowd::new(MOST_WALKERS, MOST_NODES),
            laid: HashMap::new(),
            walkers: HashMap::new(),
            round: 0,
        })
    }

    fn lay(&mut self, world: &mut World, places: &crate::eye::Known, physics: &Physics) -> Result<()> {
        let mut query = world.query::<(Entity, &Body, &Look), ()>()?;
        let found = query.on(world)?;
        let still = found.iter().filter(|(_, body, look)| {
            body.motion == Motion::Fixed
                && !body.trigger
                && (look.shape != Shape::Model || physics.knows(&look.model))
        });
        let mut still: Vec<_> = still
            .map(|(entity, _, look)| (entity, look.shape, look.model.clone()))
            .collect();
        let mut query = world.query::<(Entity, &Body, &Land), ()>()?;
        let lands = query.on(world)?;
        let lands = lands.iter().filter(|(_, body, _)| !body.trigger);
        still.extend(lands.map(|(entity, _, land)| {
            let name = format!("{} {} {}", land.size, land.cells, land.heights);
            (entity, Shape::Plane, name)
        }));
        let mut surfaces = HashMap::new();
        for (entity, shape, model) in still {
            let matrix = matrix_of(world, places, entity);
            if let Some(laid) = self.laid.get_mut(&entity) {
                laid.seen = self.round;
                if laid.matrix == matrix && laid.shape == shape && laid.model == model {
                    continue;
                }
                self.scenery.remove(laid.item);
            }
            let relief = world.get::<Land>(entity).map(Land::relief);
            let item = if let Some(relief) = relief {
                let (points, triangles) = relief.surface();
                let points: Vec<_> = points
                    .iter()
                    .map(|point| matrix.transform_point3(*point))
                    .collect();
                self.scenery.add(&points, &triangles, GROUND)
            } else if shape == Shape::Model {
                let known = surfaces.entry(model.clone());
                let Some(surface) = known.or_insert_with(|| physics.solid(&model)) else {
                    continue;
                };
                let points: Vec<_> = surface
                    .points
                    .iter()
                    .map(|point| matrix.transform_point3(*point))
                    .collect();
                self.scenery.add(&points, &surface.triangles, GROUND)
            } else {
                let mesh = shapes::build(shape);
                let points = mesh.vertices.iter();
                let points: Vec<_> = points
                    .map(|vertex| matrix.transform_point3(Vec3::from(vertex.position)))
                    .collect();
                self.scenery.add(&points, mesh.indices.as_chunks::<3>().0, GROUND)
            };
            let laid = Laid {
                matrix,
                shape,
                model,
                item,
                seen: self.round,
            };
            self.laid.insert(entity, laid);
        }
        let (scenery, round) = (&mut self.scenery, self.round);
        self.laid.retain(|_, laid| {
            let stays = laid.seen == round;
            if !stays {
                scenery.remove(laid.item);
            }
            stays
        });
        Ok(())
    }

    fn obstacles(&self, world: &mut World, places: &crate::eye::Known) -> Result<Vec<Obstacle>> {
        let mut query =
            world.query::<(Entity, &Body, Option<&CharacterController>, Option<&Walker>), ()>()?;
        let found = query.on(world)?;
        let loose = found
            .iter()
            .filter(|(_, body, _, walker)| body.motion != Motion::Fixed && !body.trigger && walker.is_none());
        let loose: Vec<_> = loose
            .map(|(entity, body, person, _)| (entity, body.velocity, person.map(|own| own.radius)))
            .collect();
        let near = loose.into_iter().filter_map(|(entity, velocity, person)| {
            let (size, _, place) = matrix_of(world, places, entity).to_scale_rotation_translation();
            let radius = size.x.max(size.z) * person.unwrap_or(0.5);
            (radius <= WIDEST).then_some(Obstacle {
                place,
                velocity,
                radius,
            })
        });
        Ok(near.collect())
    }

    fn height(&self, place: Vec3) -> Option<f32> {
        self.mesh.nearest(place, REACH).map(|spot| spot.place.y)
    }
}

pub fn goal_of(
    world: &mut World,
    places: &crate::eye::Known,
    name: &str,
    from: Vec3,
) -> Result<Option<Vec3>> {
    let mut query = world.query::<(Entity, &Name), ()>()?;
    let found = query.on(world)?;
    let named: Vec<_> = found.iter().map(|(entity, _)| entity).collect();
    let called = named.into_iter().filter(|entity| is_meant(world, *entity, name));
    let called: Vec<_> = called.collect();
    let spots = called
        .into_iter()
        .map(|entity| Vec3::from(matrix_of(world, places, entity).translation));
    Ok(spots.min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from))))
}

#[derive(Default)]
pub struct Ways {
    paths: Option<Box<Paths>>,
    plane: Option<Box<Plane>>,
    round: u32,
}

impl Ways {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn step(&mut self, world: &mut World, physics: &Physics, delta: f32) -> Result<()> {
        let mut query = world.query::<(Entity, &Walker), thrust_ecs::Without<thrust_play::Elsewhere>>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        if entities.is_empty() {
            self.clear();
            return Ok(());
        }
        if world.resource::<Space>().is_some_and(|space| space.flat) {
            let plane = self.plane.get_or_insert_default();
            let round = self.round;
            self.round = round.wrapping_add(1);
            return plane.step(world, &entities, round, delta);
        }
        let first = self.paths.is_none();
        if first {
            self.paths = Some(Box::new(Paths::new()?));
        }
        let Some(paths) = &mut self.paths else {
            return Ok(());
        };
        let places = places(world)?;
        if first || paths.round.is_multiple_of(LOOK_AGAIN) {
            paths.lay(world, &places, physics)?;
        }
        paths.round = paths.round.wrapping_add(1);
        if paths.scenery.changes() > MANY {
            paths.mesh.build(&mut paths.scenery)?;
        } else if paths.scenery.changes() > 0 {
            paths
                .mesh
                .refresh(&mut paths.scenery, &mut paths.builder, AT_ONCE)?;
        }
        let crowd = &mut paths.crowd;
        paths
            .walkers
            .retain(|entity, id| entities.contains(entity) || !crowd.remove(*id));
        let mut seen = Vec::with_capacity(entities.len());
        for entity in entities {
            seen.extend(aim(paths, world, &places, entity, delta)?);
        }
        let obstacles = paths.obstacles(world, &places)?;
        paths.crowd.step(&paths.mesh, &[], &obstacles, delta);
        for walker in seen {
            walk(paths, world, &walker, delta);
        }
        Ok(())
    }
}

fn aim(
    paths: &mut Paths,
    world: &mut World,
    places: &crate::eye::Known,
    entity: Entity,
    delta: f32,
) -> Result<Option<Seen>> {
    let position = Vec3::from(matrix_of(world, places, entity).translation);
    let number = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
    let (gait, follow, last, moved) = {
        let Some(mut walker) = world.get_mut::<Walker>(entity) else {
            return Ok(None);
        };
        let moved = std::mem::take(&mut walker.wish);
        walker.stroll(position, number, delta, false);
        let gait = Gait {
            radius: walker.radius.clamp(0.1, WIDEST),
            speed: walker.speed.max(0.0),
            ..Gait::default()
        };
        (gait, walker.follow.clone(), walker.arrived || walker.lost, moved)
    };
    let Some(spot) = paths.mesh.nearest(position, REACH) else {
        return Ok(None);
    };
    let id = match paths.walkers.get(&entity) {
        Some(id) => *id,
        None => {
            let Some(id) = paths.crowd.add(spot, gait) else {
                return Ok(None);
            };
            paths.walkers.insert(entity, id);
            id
        }
    };
    let ground = Vec3::new(position.x, spot.place.y, position.z);
    if paths
        .crowd
        .place(id)
        .is_some_and(|known| known.distance(ground) > 1.0)
    {
        paths.crowd.remove(id);
        paths.walkers.remove(&entity);
        return Ok(None);
    }
    let velocity = world.get::<Body>(entity).map(|body| body.velocity);
    paths.crowd.put(id, ground, velocity.unwrap_or(moved));
    let followed = if follow.is_empty() {
        None
    } else {
        goal_of(world, places, &follow, position)?
    };
    let Some(mut walker) = world.get_mut::<Walker>(entity) else {
        return Ok(None);
    };
    let goal = if follow.is_empty() {
        walker.going.then_some(walker.goal)
    } else {
        followed
    };
    let Some(goal) = goal else {
        paths.crowd.stop(id);
        return Ok(Some(Seen { entity, id, ground }));
    };
    walker.goal = goal;
    let away = ((goal - position) * Vec3::new(1.0, 0.0, 1.0)).length();
    let near = walker.near.max(0.1) * if last && !follow.is_empty() { 1.4 } else { 1.0 };
    let below = (goal.y - ground.y).abs() < REACH.y;
    walker.arrived = away <= near && below;
    if walker.arrived {
        walker.lost = false;
        walker.going = false;
        paths.crowd.stop(id);
    } else {
        let brake = (2.0 * BRAKE * (away - near).max(0.0)).sqrt() + SLOWEST;
        paths.crowd.set_gait(
            id,
            Gait {
                speed: gait.speed.min(brake),
                ..gait
            },
        );
        paths.crowd.go(id, goal);
    }
    Ok(Some(Seen { entity, id, ground }))
}

fn walk(paths: &Paths, world: &mut World, seen: &Seen, delta: f32) {
    let state = paths.crowd.state(seen.id);
    let arrived = world
        .get::<Walker>(seen.entity)
        .is_some_and(|walker| walker.arrived);
    let wish = if arrived {
        Vec3::ZERO
    } else {
        paths.crowd.wish(seen.id)
    };
    if let Some(mut walker) = world.get_mut::<Walker>(seen.entity) {
        walker.wish = wish;
        walker.lost = matches!(state, State::Lost | State::Nearest) && !walker.arrived;
    }
    let free = world
        .get::<Body>(seen.entity)
        .is_some_and(|body| body.motion == Motion::Free);
    if free && let Some(mut body) = world.get_mut::<Body>(seen.entity) {
        (body.velocity.x, body.velocity.z) = (wish.x, wish.z);
    }
    let turns = world
        .get::<Walker>(seen.entity)
        .is_some_and(|walker| walker.turns);
    let model = world.get::<Actor>(seen.entity).is_some();
    let Some(mut place) = world.get_mut::<Place>(seen.entity) else {
        return;
    };
    if !free {
        let next = seen.ground + wish * delta;
        let rise = paths.height(next).map_or(0.0, |height| height - seen.ground.y);
        place.position += wish * delta + Vec3::Y * rise;
    }
    if turns && wish.length() > 0.2 {
        let toward = if model { wish } else { -wish };
        let wanted = Quat::from_rotation_y(toward.x.atan2(toward.z));
        let turn = place.turn().slerp(wanted, (delta * QUICK).min(1.0));
        place.set_turn(turn);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_ecs::WorldLimits;

    fn block(world: &mut World, position: Vec3, scale: Vec3) {
        let place = Place {
            position,
            scale,
            ..Place::default()
        };
        let body = Body {
            motion: Motion::Fixed,
            ..Body::default()
        };
        world.spawn((place, body, Look::default())).unwrap();
    }

    #[test]
    fn a_walker_goes_around_a_wall() {
        let mut world = World::new(WorldLimits::default());
        block(&mut world, Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 1.0, 20.0));
        block(&mut world, Vec3::new(0.0, 1.0, 0.0), Vec3::new(8.0, 2.0, 0.5));
        let mut walker = Walker {
            speed: 3.0,
            ..Walker::default()
        };
        walker.go(Vec3::new(0.0, 0.0, -4.0));
        let place = Place {
            position: Vec3::new(0.0, 0.0, 4.0),
            ..Place::default()
        };
        let entity = world.spawn((place, walker)).unwrap();
        let (mut ways, physics) = (Ways::default(), Physics::default());
        let mut widest = 0.0f32;
        for _ in 0..600 {
            ways.step(&mut world, &physics, 1.0 / 60.0).unwrap();
            widest = widest.max(world.get::<Place>(entity).unwrap().position.x.abs());
        }
        let walker = world.get::<Walker>(entity).unwrap();
        let position = world.get::<Place>(entity).unwrap().position;
        assert!(walker.arrived && widest > 4.0, "{position} {widest}");
        assert!(position.distance(Vec3::new(0.0, 0.0, -4.0)) < 0.8, "{position}");
    }
}

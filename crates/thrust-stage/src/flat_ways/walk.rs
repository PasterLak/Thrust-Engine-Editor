use super::{Plane, Trail};
use crate::eye::{matrix_of, places};
use crate::paths::goal_of;
use thrust_core::Result;
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::{Body, Gravity, Motion, Place, Sprite, Thing, Walker};

const LOOK_AGAIN: u32 = 15;
const AT_ONCE: usize = 4;
const FRESH: u32 = 12;
const OLD: u32 = 60;
const BRAKE: f32 = 6.0;
const SLOWEST: f32 = 0.25;

struct Going {
    entity: Entity,
    at: Vec2,
    goal: Option<Vec2>,
    radius: f32,
    speed: f32,
    falls: bool,
}

fn aim(world: &mut World, entity: Entity, pulled: bool, delta: f32) -> Result<Option<Going>> {
    let places = places(world)?;
    let position = Vec3::from(matrix_of(world, &places, entity).translation);
    let number = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
    let free = world
        .get::<Body>(entity)
        .is_some_and(|body| body.motion == Motion::Free);
    let follow = {
        let Some(mut walker) = world.get_mut::<Walker>(entity) else {
            return Ok(None);
        };
        walker.stroll(position, number, delta, true);
        walker.follow.clone()
    };
    let followed = if follow.is_empty() {
        None
    } else {
        goal_of(world, &places, &follow, position)?
    };
    let Some(mut walker) = world.get_mut::<Walker>(entity) else {
        return Ok(None);
    };
    let goal = if follow.is_empty() {
        walker.going.then_some(walker.goal)
    } else {
        followed
    };
    let falls = pulled && free;
    let mut going = Going {
        entity,
        at: position.truncate(),
        goal: None,
        radius: walker.radius.clamp(0.05, 20.0),
        speed: walker.speed.max(0.0),
        falls,
    };
    let Some(goal) = goal else {
        return Ok(Some(going));
    };
    walker.goal = goal;
    let way = goal.truncate() - going.at;
    let away = if falls { way.x.abs() } else { way.length() };
    let last = walker.arrived && !follow.is_empty();
    let near = walker.near.max(0.02) * if last { 1.4 } else { 1.0 };
    walker.arrived = away <= near;
    if walker.arrived {
        (walker.lost, walker.going) = (false, false);
    } else {
        let brake = (2.0 * BRAKE * (away - near).max(0.0)).sqrt() + SLOWEST;
        going.speed = going.speed.min(brake);
        going.goal = Some(goal.truncate());
    }
    Ok(Some(going))
}

impl Plane {
    fn way(&mut self, own: &Going, goal: Vec2, finds: &mut usize) -> (Vec2, bool) {
        if own.falls {
            return (Vec2::new((goal.x - own.at.x).signum(), 0.0), false);
        }
        let known = self.trails.get(&own.entity);
        let old = known.is_none_or(|trail| {
            let moved = trail.goal.distance(goal) > own.radius.max(0.1);
            trail.age > OLD || trail.age > FRESH && (moved || trail.spots.is_empty())
        });
        if old && *finds < AT_ONCE {
            *finds += 1;
            let (spots, lost) = self.grid(own.radius).find(own.at, goal);
            let trail = Trail {
                goal,
                spots,
                lost,
                age: 0,
            };
            self.trails.insert(own.entity, trail);
        }
        let Some(trail) = self.trails.get_mut(&own.entity) else {
            return (Vec2::ZERO, false);
        };
        trail.age = trail.age.saturating_add(1);
        let close = (own.radius * 0.4).max(0.05);
        while trail.spots.len() > 1 && trail.spots[0].distance(own.at) < close {
            trail.spots.remove(0);
        }
        let way = trail.spots.first().map(|spot| *spot - own.at);
        (way.unwrap_or_default().normalize_or_zero(), trail.lost)
    }

    pub fn step(&mut self, world: &mut World, entities: &[Entity], round: u32, delta: f32) -> Result<()> {
        let pulled = world
            .resource::<Gravity>()
            .is_none_or(|gravity| gravity.pull.y.abs() > 1e-3);
        let mut all = Vec::with_capacity(entities.len());
        for entity in entities {
            all.extend(aim(world, *entity, pulled, delta)?);
        }
        if round.is_multiple_of(LOOK_AGAIN) {
            let places = places(world)?;
            let shapes = self.solids.shapes(world, &places, true)?;
            let spots = all.iter().flat_map(|own| [Some(own.at), own.goal]).flatten();
            self.renew(shapes, spots);
            self.trails.retain(|entity, _| entities.contains(entity));
        }
        let mut finds = 0;
        for own in &all {
            let (way, lost) = own
                .goal
                .map_or((Vec2::ZERO, false), |goal| self.way(own, goal, &mut finds));
            let mut wish = way * own.speed;
            let others = all.iter().filter(|other| other.entity != own.entity);
            for other in others.filter(|_| own.goal.is_some() && !own.falls) {
                let gap = own.at - other.at;
                let room = own.radius + other.radius;
                if gap.length() < room {
                    let side = if gap == Vec2::ZERO {
                        Vec2::X
                    } else {
                        gap.normalize()
                    };
                    wish += (side + way.perp() * 0.5) * own.speed * (1.0 - gap.length() / room);
                }
            }
            put(world, own, wish.clamp_length_max(own.speed), lost, delta);
        }
        Ok(())
    }
}

fn put(world: &mut World, own: &Going, wish: Vec2, lost: bool, delta: f32) {
    let mut turns = false;
    if let Some(mut walker) = world.get_mut::<Walker>(own.entity) {
        walker.wish = wish.extend(0.0);
        walker.lost = lost && !walker.arrived;
        turns = walker.turns;
    }
    let free = world
        .get::<Body>(own.entity)
        .is_some_and(|body| body.motion == Motion::Free);
    if free {
        if let Some(mut body) = world.get_mut::<Body>(own.entity) {
            body.velocity.x = wish.x;
            if !own.falls {
                body.velocity.y = wish.y;
            }
        }
    } else if wish != Vec2::ZERO
        && let Some(mut place) = world.get_mut::<Place>(own.entity)
    {
        place.position += (wish * delta).extend(0.0);
    }
    if turns
        && wish.x.abs() > 0.05
        && let Some(mut sprite) = world.get_mut::<Sprite>(own.entity)
        && sprite.mirror != (wish.x < 0.0)
    {
        sprite.mirror = wish.x < 0.0;
    }
}

#[cfg(test)]
mod tests {
    use crate::paths::Ways;
    use crate::physics::Physics;
    use thrust_core::math::Vec3;
    use thrust_ecs::{World, WorldLimits};
    use thrust_play::{Body, Gravity, Motion, Place, Space, Sprite, Walker};

    #[test]
    fn a_flat_walker_goes_around_a_wall_and_looks_where_it_goes() {
        let mut world = World::new(WorldLimits::default());
        world.insert_resource(Space {
            flat: true,
            ..Space::default()
        });
        world.insert_resource(Gravity {
            pull: Vec3::ZERO,
            ..Gravity::default()
        });
        let place = |position: Vec3, scale: Vec3| Place {
            position,
            scale,
            ..Place::default()
        };
        let still = Body {
            motion: Motion::Fixed,
            ..Body::default()
        };
        let wall = place(Vec3::ZERO, Vec3::new(1.0, 8.0, 1.0));
        world.spawn((wall, still, Sprite::default())).unwrap();
        let mut walker = Walker {
            speed: 4.0,
            near: 0.1,
            ..Walker::default()
        };
        walker.go(Vec3::new(-3.0, 0.0, 0.0));
        let own = (place(Vec3::X * 3.0, Vec3::ONE), walker, Sprite::default());
        let entity = world.spawn(own).unwrap();
        let (mut ways, physics) = (Ways::default(), Physics::default());
        let mut highest = 0.0f32;
        for _ in 0..500 {
            ways.step(&mut world, &physics, 1.0 / 60.0).unwrap();
            highest = highest.max(world.get::<Place>(entity).unwrap().position.y.abs());
        }
        let position = world.get::<Place>(entity).unwrap().position;
        let arrived = world.get::<Walker>(entity).unwrap().arrived;
        assert!(arrived && position.distance(Vec3::X * -3.0) < 0.2, "{position}");
        assert!(highest > 4.2, "{highest}");
        assert!(world.get::<Sprite>(entity).unwrap().mirror);
    }
}

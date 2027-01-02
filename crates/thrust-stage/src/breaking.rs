use crate::eye::{Known, matrix_of, places};
use crate::physics::{Blow, Physics};
use crate::shards::{MOST, Shards, Whole};
use thrust_core::math::{Affine3A, Quat, Vec3};
use thrust_core::{QuickMap, Result};
use thrust_ecs::{Entity, World};
use thrust_play::blocks::is_numbered_copy;
use thrust_play::{
    Body, Look, Motion, Name, Place, Shape, ShatterHold, ShatterPiece, Shatters, Space, Thing,
};

const TOUCHES: f32 = 0.02;
const FASTEST: f32 = 30.0;
const DEEPEST: usize = 64;

struct Part {
    index: usize,
    place: Vec3,
    mass: f32,
    pinned: bool,
    loose: bool,
    speed: Vec3,
}

pub fn whole_of(look: &Look, own: &Shatters, size: Vec3) -> Option<Whole> {
    let solid = match look.shape {
        Shape::Plane => false,
        Shape::Model => !look.model.is_empty() && !crate::shards::is_piece(&look.model),
        _ => true,
    };
    let size = size.abs();
    (solid && size.is_finite() && size.min_element() > 1e-3).then(|| Whole {
        shape: look.shape,
        model: if look.shape == Shape::Model {
            look.model.clone()
        } else {
            String::new()
        },
        size,
        count: own.pieces.clamp(2, MOST),
        seed: own.seed,
    })
}

fn scatter(index: usize) -> Vec3 {
    let mut state = (index as u32 + 1).wrapping_mul(0x9e37_79b1);
    let mut side = || {
        state = (state ^ (state >> 15)).wrapping_mul(0x85eb_ca6b);
        (state >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    };
    Vec3::new(side(), side(), side())
}

fn near(place: Vec3, blow: &Blow, around: f32) -> f32 {
    if around <= 0.0 {
        return 1.0;
    }
    (1.0 - place.distance(blow.place) / around).max(0.0)
}

fn pinned(shards: &Shards, holds: ShatterHold, size: Vec3, turn: Quat) -> Vec<bool> {
    let corners = || {
        shards
            .iter()
            .flat_map(|shard| shard.corners.iter().map(|corner| *corner + shard.center))
    };
    let low = corners().fold(Vec3::INFINITY, Vec3::min);
    let high = corners().fold(Vec3::NEG_INFINITY, Vec3::max);
    let down = turn.inverse() * Vec3::NEG_Y;
    let depth = |corner: Vec3| corner.dot(down);
    let deepest = corners().map(depth).fold(f32::MIN, f32::max);
    let thin = size.min_element();
    let sides: [bool; 3] = size.to_array().map(|side| side > thin);
    let edge = |corner: Vec3| {
        let (corner, low, high) = (corner.to_array(), low.to_array(), high.to_array());
        (0..3).any(|axis| {
            let slack = (high[axis] - low[axis]) * TOUCHES;
            sides[axis] && (corner[axis] < low[axis] + slack || corner[axis] > high[axis] - slack)
        })
    };
    let holds = |corner: Vec3| match holds {
        ShatterHold::Bottom => depth(corner) > deepest - size.max_element() * TOUCHES,
        ShatterHold::Edges => edge(corner),
    };
    let one = |shard: &thrust_asset::Shard| shard.corners.iter().any(|own| holds(*own + shard.center));
    shards.iter().map(one).collect()
}

fn strike(parts: &mut [Part], blows: &[Hit], strength: f32, around: f32) -> Vec<Vec3> {
    for (blow, _) in blows {
        let force = blow.push.length();
        for part in parts.iter_mut() {
            part.loose |= force * near(part.place, blow, around) > strength;
        }
        let away = |part: &&mut Part| part.place.distance_squared(blow.place);
        let nearest = parts.iter_mut().min_by(|a, b| away(a).total_cmp(&away(b)));
        if let Some(part) = nearest.filter(|_| force > strength) {
            part.loose = true;
        }
    }
    let mut kept = Vec::with_capacity(blows.len());
    for (blow, weight) in blows {
        let loose = || {
            parts
                .iter()
                .filter(|part| part.loose)
                .map(|part| (near(part.place, blow, around), part.mass))
        };
        let freed: f32 = loose()
            .filter(|(near, _)| *near > 0.0)
            .map(|(_, mass)| mass)
            .sum();
        let fastest = weight.map_or(FASTEST, |weight| blow.push.length() / weight.max(1e-6));
        let weight = weight.unwrap_or(0.0);
        let share = weight / (weight + freed).max(1e-6);
        let sum = loose().map(|(near, _)| near).sum::<f32>().max(1.0);
        for part in parts.iter_mut().filter(|part| part.loose) {
            let given = near(part.place, blow, around) / sum * (1.0 - share);
            let speed = blow.push * (given / part.mass.max(1e-6));
            part.speed += speed.clamp_length_max(fastest.min(FASTEST));
        }
        kept.push(blow.push * (share / weight.max(1e-6)));
    }
    kept
}

fn drop_unheld(parts: &mut [Part], shards: &Shards) {
    let known: QuickMap<usize, usize> = parts
        .iter()
        .enumerate()
        .filter(|(_, part)| !part.loose)
        .map(|(place, part)| (part.index, place))
        .collect();
    let mut held = vec![false; parts.len()];
    let pins = parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.pinned && !part.loose);
    let mut next: Vec<usize> = pins.map(|(place, _)| place).collect();
    while let Some(place) = next.pop() {
        if std::mem::replace(&mut held[place], true) {
            continue;
        }
        let bonds = shards
            .get(parts[place].index)
            .map_or(&[][..], |shard| &shard.bonds);
        next.extend(bonds.iter().filter_map(|bond| known.get(&bond.shard)));
    }
    for (part, held) in parts.iter_mut().zip(held) {
        part.loose |= !held;
    }
}

fn hide_all(world: &mut World, known: &Known, top: Entity) {
    let under = |world: &World, mut entity: Entity| {
        for _ in 0..DEEPEST {
            if entity == top {
                return true;
            }
            let parent = world
                .get::<Thing>(entity)
                .and_then(|thing| known.get(&thing.parent));
            match parent {
                Some(parent) => entity = *parent,
                None => return false,
            }
        }
        false
    };
    let all: Vec<_> = known.values().copied().collect();
    let all: Vec<_> = all.into_iter().filter(|entity| under(world, *entity)).collect();
    for entity in all.into_iter().chain([top]) {
        if let Some(mut look) = world.get_mut::<Look>(entity) {
            look.hidden = true;
        }
        if let Some(mut body) = world.get_mut::<Body>(entity) {
            (body.trigger, body.motion) = (true, Motion::Fixed);
            (body.velocity, body.spin) = (Vec3::ZERO, Vec3::ZERO);
        }
    }
}

fn last_id(world: &World) -> u32 {
    let ids = world
        .entities()
        .filter_map(|own| Some(world.get::<Thing>(own)?.id));
    ids.filter(|id| !is_numbered_copy(*id)).max().unwrap_or(0)
}

type Hit = (Blow, Option<f32>);

struct Struck {
    entity: Entity,
    blows: Vec<Hit>,
}

fn apart(world: &mut World, physics: &mut Physics, known: &Known, struck: &Struck) -> Result<()> {
    let entity = struck.entity;
    let matrix = matrix_of(world, known, entity);
    let (size, turn, from) = matrix.to_scale_rotation_translation();
    let turn = turn.normalize();
    let (Some(own), Some(look)) = (world.get::<Shatters>(entity), world.get::<Look>(entity)) else {
        return Ok(());
    };
    let whole = whole_of(look, own, size);
    let (strength, around, stays) = (own.strength, own.around.max(0.0), own.stays.max(0.0));
    let (holds, burst) = (own.holds, own.burst);
    let fixed = Body {
        motion: Motion::Fixed,
        ..Body::default()
    };
    let body = world.get::<Body>(entity).unwrap_or(&fixed);
    let stood = body.motion != Motion::Free && around > 0.0 && !struck.blows.is_empty();
    let Some(whole) = whole else {
        return finish(world, entity);
    };
    let (density, mass) = (body.density.max(1e-3), body.mass);
    let motion = body.motion;
    let (velocity, spin) = (body.velocity, body.spin.map(f32::to_radians));
    let body = |mass: f32, loose: bool, speed: Vec3, spin: Vec3| Body {
        motion: if loose { Motion::Free } else { Motion::Fixed },
        density: body.density,
        mass,
        friction: body.friction,
        bounce: body.bounce,
        drag: body.drag,
        spin_drag: body.spin_drag,
        buoyancy: body.buoyancy,
        group: body.group.clone(),
        passes: body.passes.clone(),
        velocity: speed.clamp_length_max(FASTEST),
        spin: spin.map(f32::to_degrees),
        ..Body::default()
    };
    let Some(shards) = physics.learn_shards(&whole).filter(|shards| shards.len() > 1) else {
        return Ok(());
    };
    let volume: f32 = shards.iter().map(|shard| shard.volume).sum();
    let pins = pinned(&shards, holds, whole.size, turn);
    let parts = shards.iter().zip(pins).enumerate();
    let mut parts: Vec<_> = parts
        .map(|(index, (shard, pinned))| Part {
            index,
            place: from + turn * shard.center,
            mass: if mass > 0.0 {
                mass * shard.volume / volume
            } else {
                density * shard.volume
            },
            pinned,
            loose: !stood,
            speed: Vec3::ZERO,
        })
        .collect();
    let given = if motion == Motion::Free {
        Vec::new()
    } else {
        strike(&mut parts, &struck.blows, strength, around)
    };
    if stood {
        drop_unheld(&mut parts, &shards);
    }
    let middle = struck.blows.first().map_or(from, |(blow, _)| blow.place);
    let name = world.get::<Name>(entity).map_or("", |name| &name.text);
    let name = format!("{name} *");
    let id = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
    let mut made = Vec::with_capacity(parts.len());
    for part in &parts {
        let arm = part.place - from;
        let tossed = scatter(part.index) * burst;
        let out = (part.place - middle).normalize_or_zero() * burst + tossed;
        let speed = if part.loose {
            velocity + spin.cross(arm) + part.speed + out
        } else {
            Vec3::ZERO
        };
        let mut place = Place::at(part.place);
        place.set_turn(turn);
        let look = Look {
            shape: Shape::Model,
            model: whole.name(part.index),
            material: look.material.clone(),
            texture: look.texture.clone(),
            hidden: look.hidden,
            ..*look
        };
        let weight = if mass > 0.0 { part.mass } else { 0.0 };
        let turns = if part.loose { spin + tossed } else { Vec3::ZERO };
        let piece = ShatterPiece {
            whole: id,
            stands: !part.loose,
            pinned: part.pinned,
            strength,
            around,
            stays,
            gone: 0.0,
        };
        made.push((place, look, body(weight, part.loose, speed, turns), piece));
    }
    let first = last_id(world) + 1;
    for (id, (place, look, body, piece)) in (first..).zip(made) {
        let (thing, name) = (Thing { id, parent: 0 }, Name { text: name.clone() });
        let spawned = world.spawn((place, look, body, thing, name))?;
        world.insert(spawned, piece)?;
    }
    give_back(physics, &struck.blows, &given);
    finish(world, entity)?;
    hide_all(world, known, entity);
    Ok(())
}

fn finish(world: &mut World, entity: Entity) -> Result<()> {
    if let Some(mut own) = world.get_mut::<Shatters>(entity) {
        (own.broken, own.done) = (true, true);
    }
    Ok(())
}

fn give_back(physics: &mut Physics, blows: &[Hit], given: &[Vec3]) {
    for ((blow, weight), change) in blows.iter().zip(given) {
        if weight.is_some() {
            physics.speed_up(blow.by, *change);
        }
    }
}

fn loosen(world: &mut World, physics: &mut Physics, whole: u32, struck: &[Hit]) -> Result<()> {
    let mut query = world.query::<(Entity, &ShatterPiece, &Place, &Look), ()>()?;
    let found = query.on(world)?;
    let found = found
        .iter()
        .filter(|(_, own, ..)| own.whole == whole && own.stands);
    let (mut parts, mut entities) = (Vec::new(), Vec::new());
    let (mut kind, mut strength, mut around) = (None, 0.0, 0.0);
    for (entity, own, place, look) in found {
        let Some((named, index)) = Whole::parse(&look.model) else {
            continue;
        };
        kind.get_or_insert(named);
        (strength, around) = (own.strength, own.around);
        entities.push(entity);
        parts.push(Part {
            index,
            place: place.position,
            mass: 0.0,
            pinned: own.pinned,
            loose: false,
            speed: Vec3::ZERO,
        });
    }
    let Some(shards) = kind.and_then(|kind| physics.learn_shards(&kind)) else {
        return Ok(());
    };
    for (part, entity) in parts.iter_mut().zip(&entities) {
        let volume = shards.get(part.index).map_or(0.0, |shard| shard.volume);
        part.mass = world.get::<Body>(*entity).map_or(volume, |body| {
            if body.mass > 0.0 {
                body.mass
            } else {
                body.density.max(1e-3) * volume
            }
        });
    }
    let given = strike(&mut parts, struck, strength, around);
    drop_unheld(&mut parts, &shards);
    for (part, entity) in parts.iter().zip(&entities).filter(|(part, _)| part.loose) {
        if let Some(mut own) = world.get_mut::<ShatterPiece>(*entity) {
            own.stands = false;
        }
        if let Some(mut body) = world.get_mut::<Body>(*entity) {
            body.motion = Motion::Free;
            body.velocity = part.speed.clamp_length_max(FASTEST);
        }
    }
    give_back(physics, struck, &given);
    Ok(())
}

fn age(world: &mut World, delta: f32) -> Result<()> {
    let mut query = world.query::<(Entity, &ShatterPiece), ()>()?;
    let found = query.on(world)?;
    let found = found.iter().filter(|(_, own)| !own.stands && own.stays > 0.0);
    let found: Vec<_> = found.map(|(entity, _)| entity).collect();
    for entity in found {
        let Some(mut own) = world.get_mut::<ShatterPiece>(entity) else {
            continue;
        };
        own.gone += delta;
        let over = own.gone >= own.stays;
        if over {
            world.despawn(entity);
        }
    }
    Ok(())
}

pub fn step(world: &mut World, physics: &mut Physics, delta: f32) -> Result<()> {
    if world.resource::<Space>().is_some_and(|space| space.flat) {
        return Ok(());
    }
    age(world, delta)?;
    let mut struck: Vec<Struck> = Vec::new();
    let mut walls: Vec<(u32, Vec<Hit>)> = Vec::new();
    for blow in physics.blows() {
        let hit = (*blow, physics.weight(blow.by));
        if let Some(piece) = world.get::<ShatterPiece>(blow.entity) {
            match walls.iter_mut().find(|(whole, _)| *whole == piece.whole) {
                Some((_, blows)) => blows.push(hit),
                None => walls.push((piece.whole, vec![hit])),
            }
        } else {
            match struck.iter_mut().find(|own| own.entity == blow.entity) {
                Some(own) => own.blows.push(hit),
                None => struck.push(Struck {
                    entity: blow.entity,
                    blows: vec![hit],
                }),
            }
        }
    }
    let mut query = world.query::<(Entity, &Shatters), ()>()?;
    let told = query.on(world)?;
    let told = told.iter().filter(|(_, own)| own.broken && !own.done);
    for (entity, _) in told {
        struck.retain(|own| own.entity != entity);
        struck.push(Struck {
            entity,
            blows: Vec::new(),
        });
    }
    for (whole, blows) in walls {
        loosen(world, physics, whole, &blows)?;
    }
    if !struck.is_empty() {
        let known = places(world)?;
        for own in &struck {
            apart(world, physics, &known, own)?;
        }
    }
    Ok(())
}

pub fn wanted(world: &World, known: &Known, entity: Entity) -> Option<Whole> {
    let (own, look) = (world.get::<Shatters>(entity)?, world.get::<Look>(entity)?);
    if own.done || look.hidden {
        return None;
    }
    let matrix: Affine3A = matrix_of(world, known, entity);
    whole_of(look, own, matrix.to_scale_rotation_translation().0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "breaking/tests.rs"]
mod tests;

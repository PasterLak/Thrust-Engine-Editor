use super::{Form, Key, Solid, colliders, pose, split};
use crate::eye::Known;
use rapier3d::prelude::ColliderBuilder;
use std::collections::HashMap;
use std::sync::Arc;
use thrust_core::QuickMap;
use thrust_core::math::Affine3A;
use thrust_ecs::{Entity, World};
use thrust_play::{Body, Motion, Place, Thing};

const DEEPEST: usize = 64;

#[derive(Clone, PartialEq)]
pub struct Piece {
    key: Key,
    place: Affine3A,
}

fn holder(world: &World, known: &Known, entity: Entity) -> Option<(Entity, Affine3A)> {
    let mut at = entity;
    let mut place = Affine3A::IDENTITY;
    for _ in 0..DEEPEST {
        place = world.get::<Place>(at)?.matrix() * place;
        at = *known.get(&world.get::<Thing>(at)?.parent)?;
        if let Some(body) = world.get::<Body>(at) {
            return (body.motion == Motion::Free).then_some((at, place));
        }
    }
    None
}

pub fn join(world: &World, known: &Known, found: &mut Vec<super::Found>, loose: usize) {
    let mut pieces: QuickMap<Entity, Vec<Piece>> = QuickMap::default();
    let mut at = 0;
    found.retain(|own| {
        at += 1;
        let holder = (at > loose).then(|| holder(world, known, own.entity)).flatten();
        let Some((holder, place)) = holder else {
            return true;
        };
        pieces.entry(holder).or_default().push(Piece {
            key: own.key.clone(),
            place,
        });
        false
    });
    if pieces.is_empty() {
        return;
    }
    for own in found {
        if let Some(pieces) = pieces.remove(&own.entity) {
            own.key.pieces = pieces;
        }
    }
}

pub fn build(key: &Key, solids: &HashMap<String, Arc<Solid>>) -> Vec<ColliderBuilder> {
    let scale = Affine3A::from_scale(key.size);
    let one = |piece: &Piece| {
        let (size, place) = split(&(scale * piece.place));
        let own = Key {
            size,
            motion: Motion::Free,
            ..piece.key.clone()
        };
        if own.form.is_flat() != key.form.is_flat() || own.form == Form::Tiles {
            return None;
        }
        let solid = solids.get(&own.model).map(Arc::as_ref);
        let mut made = colliders::build(&own, solid)?;
        made.position = pose(place) * made.position;
        Some(made)
    };
    key.pieces.iter().filter_map(one).collect()
}

pub fn weigh(all: &[ColliderBuilder], mass: f32) -> Vec<f32> {
    let volumes: Vec<_> = all
        .iter()
        .map(|own| own.shape.mass_properties(1.0).mass().max(1e-6))
        .collect();
    let whole: f32 = volumes.iter().sum();
    volumes.iter().map(|own| mass * own / whole).collect()
}

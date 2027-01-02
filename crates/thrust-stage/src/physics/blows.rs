use super::{Found, Physics, Solid, plain, vector};
use crate::shards::{self, Whole};
use std::sync::Arc;
use thrust_core::math::Vec3;
use thrust_core::{QuickMap, QuickSet, Result};
use thrust_ecs::{Entity, World};
use thrust_play::{Motion, ShatterPiece, Shatters};

#[derive(Clone, Copy, Debug)]
pub struct Blow {
    pub entity: Entity,
    pub by: Entity,
    pub place: Vec3,
    pub push: Vec3,
}

impl Physics {
    pub(super) fn know_shards(&mut self, found: &[Found]) {
        let mut asked = QuickSet::default();
        for found in found {
            let model = &found.key.model;
            if !shards::is_piece(model) || self.solids.contains_key(model) {
                continue;
            }
            let Some((whole, _)) = Whole::parse(model) else {
                continue;
            };
            if asked.insert(whole.name(0)) {
                self.learn_shards(&whole);
            }
        }
    }

    pub(crate) fn learn_shards(&mut self, whole: &Whole) -> Option<shards::Shards> {
        let surface = self.solid(&whole.model);
        let made = whole.of_surface(surface.as_deref())?;
        for (index, shard) in made.iter().enumerate() {
            let solid = || Arc::new(Solid::given(shards::surface(shard)));
            self.solids.entry(whole.name(index)).or_insert_with(solid);
        }
        Some(made)
    }

    pub(super) fn feel_blows(&mut self, world: &mut World) -> Result<()> {
        self.blows.clear();
        if self.flat {
            return Ok(());
        }
        let mut query = world.query::<(Entity, &Shatters), ()>()?;
        let whole = query.on(world)?;
        let whole = whole.iter().filter(|(_, own)| !own.done && own.strength > 0.0);
        let mut weak: QuickMap<_, _> = whole.map(|(entity, own)| (entity, own.strength)).collect();
        let mut query = world.query::<(Entity, &ShatterPiece), ()>()?;
        let pieces = query.on(world)?;
        let pieces = pieces.iter().filter(|(_, own)| own.stands && own.strength > 0.0);
        weak.extend(pieces.map(|(entity, own)| (entity, own.strength)));
        if weak.is_empty() {
            return Ok(());
        }
        for pair in self.world.narrow_phase.contact_pairs() {
            let owners = [pair.collider1, pair.collider2].map(|own| self.owners.get(&own).copied());
            let [Some(first), Some(second)] = owners else {
                continue;
            };
            let strength = |entity| weak.get(&entity).copied().unwrap_or(f32::MAX);
            let force = pair.total_impulse_magnitude();
            if force <= strength(first).min(strength(second)) {
                continue;
            }
            let points = pair.manifolds().iter().flat_map(|manifold| &manifold.points);
            let point = points.max_by(|a, b| a.data.impulse.total_cmp(&b.data.impulse));
            let holder = self.world.colliders.get(pair.collider1);
            let (Some(point), Some(holder)) = (point, holder) else {
                continue;
            };
            let place = plain(holder.position() * point.local_p1);
            let push = plain(pair.max_impulse().1) * force;
            for (entity, by, push) in [(first, second, -push), (second, first, push)] {
                if force > strength(entity) {
                    self.blows.push(Blow {
                        entity,
                        by,
                        place,
                        push,
                    });
                }
            }
        }
        Ok(())
    }

    pub(crate) fn blows(&self) -> &[Blow] {
        &self.blows
    }

    pub(crate) fn weight(&self, entity: Entity) -> Option<f32> {
        let kept = self.kept.get(&entity)?;
        let body = self.world.bodies.get(kept.handle)?;
        (kept.key.motion == Motion::Free).then(|| body.mass())
    }

    pub(crate) fn speed_up(&mut self, entity: Entity, change: Vec3) {
        let kept = self.kept.get(&entity);
        let body = kept.and_then(|kept| self.world.bodies.get_mut(kept.handle));
        if let Some(body) = body.filter(|body| body.is_dynamic() && change.is_finite()) {
            body.set_linvel(body.linvel() + vector(change), true);
        }
    }
}

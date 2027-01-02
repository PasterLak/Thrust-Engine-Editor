use crate::coarse;
use crate::physics::Physics;
use crate::screen::{Screen, is_flat};
use crate::session::Session;
use crate::shards;
use std::time::{Duration, Instant};
use thrust_core::Result;
use thrust_ecs::World;
use thrust_play::{Body, Collider, Look, Shape};

const PATIENCE: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Footing {
    since: Option<Instant>,
    is_sure: bool,
}

pub fn stops(look: &Look, body: Option<&Body>, own: Option<&Collider>) -> bool {
    let stops = own.map_or(body.is_some(), |own| own.shape == Shape::Model);
    stops && look.shape == Shape::Model && !look.model.is_empty()
}

fn unknown(world: &mut World, physics: &Physics) -> Result<Vec<String>> {
    let mut query = world.query::<(&Look, Option<&Body>, Option<&Collider>), ()>()?;
    let rows = query.on(world)?;
    let mut models: Vec<_> = rows
        .iter()
        .filter(|(look, body, own)| stops(look, *body, *own))
        .map(|(look, ..)| &look.model)
        .filter(|model| coarse::parted(model).1 == 0 && !shards::is_piece(model) && !physics.knows(model))
        .cloned()
        .collect();
    models.sort_unstable();
    models.dedup();
    Ok(models)
}

impl Session {
    pub fn waits(&mut self, show: &mut Screen) -> Result<bool> {
        if self.footing.is_sure || self.at() > 0 {
            return Ok(false);
        }
        for (model, shape) in show.shapes.drain(..) {
            self.physics.learn(model, shape);
        }
        let since = *self.footing.since.get_or_insert_with(Instant::now);
        let models = if is_flat(&self.world) {
            Vec::new()
        } else {
            unknown(&mut self.world, &self.physics)?
        };
        let waits = !models.is_empty() && since.elapsed() < PATIENCE && show.fetch(&models);
        self.footing.is_sure = !waits;
        Ok(waits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::Solid;
    use std::sync::Arc;
    use thrust_ecs::WorldLimits;
    use thrust_play::Place;

    fn look(model: &str) -> Look {
        Look {
            shape: Shape::Model,
            model: model.into(),
            hidden: true,
            ..Look::default()
        }
    }

    #[test]
    fn only_models_that_stop_others_and_are_not_known_are_waited_for() {
        let mut world = World::new(WorldLimits::default());
        let own = |shape| Collider {
            shape,
            ..Collider::default()
        };
        world
            .spawn((Place::default(), look("floor.gltf"), Body::default()))
            .unwrap();
        world
            .spawn((Place::default(), look("floor.gltf"), Body::default()))
            .unwrap();
        world
            .spawn((Place::default(), look("wall.gltf"), own(Shape::Model)))
            .unwrap();
        world.spawn((Place::default(), look("seen.gltf"))).unwrap();
        world
            .spawn((
                Place::default(),
                look("crate.gltf"),
                Body::default(),
                own(Shape::Box),
            ))
            .unwrap();
        world
            .spawn((Place::default(), look(""), Body::default()))
            .unwrap();
        world
            .spawn((Place::default(), Look::default(), Body::default()))
            .unwrap();
        let mut physics = Physics::default();
        assert_eq!(
            unknown(&mut world, &physics).unwrap(),
            ["floor.gltf", "wall.gltf"]
        );
        let mesh = crate::shapes::build(Shape::Box);
        physics.learn("floor.gltf".into(), Arc::new(Solid::own(&mesh)));
        assert_eq!(unknown(&mut world, &physics).unwrap(), ["wall.gltf"]);
    }
}

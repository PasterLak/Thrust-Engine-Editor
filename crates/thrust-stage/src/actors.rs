use crate::eye::{matrix_of, places};
use crate::session::{STEP, Session};
use std::collections::HashMap;
use thrust_core::Result;
use thrust_ecs::Entity;
use thrust_play::{Actor, Body, Look};

pub struct Moves {
    pub clips: Vec<(String, f32)>,
    #[cfg(feature = "live")]
    pub joints: Vec<String>,
}

#[derive(Default)]
pub struct Actors {
    known: HashMap<String, HashMap<String, f32>>,
}

impl Actors {
    pub fn learn(&mut self, model: String, moves: Moves) {
        self.known.insert(model, moves.clips.into_iter().collect());
    }
}

impl Session {
    pub(crate) fn act(&mut self) -> Result<()> {
        let (world, registry) = self.parts();
        thrust_play::follow_moves(world, registry)?;
        let mut query = self.world.query::<(Entity, &Actor), ()>()?;
        let actors: Vec<_> = query
            .on(&mut self.world)?
            .iter()
            .map(|(entity, _)| entity)
            .collect();
        if actors.is_empty() {
            return Ok(());
        }
        let places = places(&mut self.world)?;
        for entity in actors {
            let position = matrix_of(&self.world, &places, entity).translation.into();
            let model = self.world.get::<Look>(entity).map(|look| look.model.as_str());
            let known = model.and_then(|model| self.actors.known.get(model));
            let aloft = self.world.get::<Body>(entity).is_some_and(|body| !body.grounded);
            if let Some(mut actor) = self.world.get_mut::<Actor>(entity) {
                actor.advance(STEP, position, aloft, |clip| known?.get(clip).copied());
            }
        }
        Ok(())
    }
}

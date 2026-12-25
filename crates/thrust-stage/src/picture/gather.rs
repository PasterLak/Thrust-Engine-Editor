use super::cast::Playing;
use super::key::Key;
use super::{Show, worn};
use crate::eye::matrix_of;
use crate::finish::Finish;
use crate::loader::Wanted;
use std::collections::HashMap;
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_play::{Actor, Clock, Look, Shape};

impl Show {
    pub(super) fn gather_actors(&mut self, world: &mut World, places: &HashMap<u32, Entity>) -> Result<()> {
        self.cast.playing.clear();
        self.previews = false;
        let mut query = world.query::<(Entity, &Actor, &Look), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, ..)| entity).collect();
        let editing = world.resource::<Clock>().is_none_or(|clock| clock.step == 0);
        for entity in entities {
            let (Some(actor), Some(look)) = (world.get::<Actor>(entity), world.get::<Look>(entity)) else {
                continue;
            };
            if look.hidden || look.shape != Shape::Model || look.model.is_empty() {
                continue;
            }
            self.loader.ask(Wanted::Rig(look.model.clone()));
            let edition = self.edition_of(look);
            let key = Key::of(look, edition);
            let found = (self.models.get(&look.model), self.bodies.get(&look.model));
            let (Some(model), Some(body)) = found else {
                self.loader.ask(Wanted::Model(look.model.clone()));
                continue;
            };
            let (model, body) = (model.clone(), body.clone());
            self.solid(look);
            if !self.cast.has(&key) {
                let named = self.finishes.get(&look.material).map(|known| known.1.clone());
                let own = named.is_none();
                let finish = named.unwrap_or_else(|| Finish::of(look));
                let used = finish.surfaces();
                let ready = self.known.contains(&used);
                if !own && !used.plain() && !ready {
                    self.loader.ask(Wanted::Surfaces(used));
                }
                let materials = worn(look, &model, own, &finish, ready);
                let dress = self.dresses.worn(&finish);
                self.cast.join(key, body.clone(), materials, dress);
            }
            let matrix = matrix_of(world, places, entity);
            let mut playing = Playing::new(entity, matrix, look, edition, actor);
            if editing {
                let moves = self.near == Some(entity) && actor.playing;
                let time = if moves {
                    self.begun.elapsed().as_secs_f32()
                } else {
                    0.0
                };
                self.previews |= moves;
                playing.preview(actor.first(), time * actor.pace.max(0.0), &body);
            }
            self.cast.playing.push(playing);
        }
        Ok(())
    }
}

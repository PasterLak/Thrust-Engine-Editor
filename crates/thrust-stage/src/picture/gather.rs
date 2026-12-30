use super::Show;
use super::cast::Playing;
use super::drapes::{Bolt, sheet};
use super::key::Key;
use crate::eye::matrix_of;
use crate::loader::Wanted;
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_play::{Actor, Bones, Camera, Clock, Cloth, Fingers, Look, RealFingers, Shape};

impl Show {
    pub(super) fn gather_cloths(&mut self, world: &mut World, places: &crate::eye::Known) -> Result<()> {
        let mut query = world.query::<(Entity, &Cloth, &Look), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, ..)| entity).collect();
        self.drapes.begin();
        for entity in entities {
            let (Some(own), Some(look)) = (world.get::<Cloth>(entity), world.get::<Look>(entity)) else {
                continue;
            };
            let modelled = look.shape == Shape::Model;
            let model = self.models.get(&look.model).filter(|_| modelled).cloned();
            if modelled && model.is_none() {
                if !look.model.is_empty() {
                    self.loader.ask(Wanted::Model(look.model.clone()));
                }
                continue;
            }
            let key = Key::of(look, self.edition_of(look));
            let matrix = matrix_of(world, places, entity);
            self.solid(look);
            if self.drapes.keep(entity, own, &key, matrix, look.hidden) {
                continue;
            }
            if modelled {
                self.flesh(&look.model)?;
            }
            let model = model.and_then(|_| self.models.get(&look.model).cloned());
            let (mut materials, mut ready) = (Vec::new(), true);
            for garb in self.garb(look, model.as_deref()) {
                if let Some(used) = garb.wants {
                    ready = false;
                    self.loader.ask(Wanted::Surfaces(used));
                }
                materials.push((garb.material, self.dresses.worn(&garb.finish)));
            }
            let parts = match &model {
                Some(model) => {
                    let parts = model.parts.iter();
                    parts.map(|part| (part.material, part.mesh.clone())).collect()
                }
                None => vec![(0, sheet(own))],
            };
            let bolt = Bolt {
                materials,
                parts,
                ready,
            };
            let model = if modelled {
                look.model.clone()
            } else {
                String::new()
            };
            self.drapes
                .hang(entity, own, (key, (look.shape, model)), matrix, bolt);
        }
        self.stale |= self.drapes.end(&mut self.renderer);
        Ok(())
    }

    pub(super) fn play_cloths(
        &mut self,
        world: &mut World,
        places: &crate::eye::Known,
        delta: f32,
    ) -> Result<()> {
        if self.drapes.list.is_empty() {
            return Ok(());
        }
        let editing = world.resource::<Clock>().is_none_or(|clock| clock.step == 0);
        let mut query = world.query::<(Entity, &Camera), ()>()?;
        let cameras = query.on(world)?;
        let active = cameras.iter().find(|(_, camera)| camera.active);
        let active = active.map(|(entity, _)| entity);
        let eye = active.map(|entity| matrix_of(world, places, entity).translation.into());
        let delta = if editing { 0.0 } else { delta };
        self.drapes
            .take(world.resource::<thrust_play::Weaves>().filter(|_| !editing));
        self.previews |= self
            .drapes
            .play(&mut self.renderer, eye.unwrap_or_default(), delta);
        Ok(())
    }

    pub(super) fn gather_actors(&mut self, world: &mut World, places: &crate::eye::Known) -> Result<()> {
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
                let mut materials = Vec::new();
                for garb in self.garb(look, Some(&model)) {
                    if let Some(used) = garb.wants {
                        self.loader.ask(Wanted::Surfaces(used));
                    }
                    materials.push((garb.material, self.dresses.worn(&garb.finish)));
                }
                self.cast.join(key, body.clone(), materials);
            }
            let matrix = matrix_of(world, places, entity);
            let mut playing = Playing::new(entity, matrix, look, edition, actor);
            if let Some(bones) = world.get::<Bones>(entity) {
                playing.bend(bones);
            } else if let Some(fingers) = world.get::<Fingers>(entity) {
                playing.bend_fingers(fingers, &body, world.resource::<RealFingers>());
            }
            if editing {
                let moves = self.near == Some(entity) && actor.playing;
                let time = if moves {
                    self.begun.elapsed().as_secs_f32()
                } else {
                    0.0
                };
                self.previews |= moves;
                playing.preview(actor, time * actor.pace.max(0.0), &body);
            }
            self.cast.playing.push(playing);
        }
        Ok(())
    }
}

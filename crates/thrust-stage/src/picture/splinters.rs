use super::Show;
use crate::breaking::wanted;
use crate::loader::Wanted;
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_play::{Clock, Shatters};

impl Show {
    pub(super) fn ask_shards(&mut self, world: &mut World, places: &crate::eye::Known) -> Result<()> {
        if world.resource::<Clock>().is_none_or(|clock| clock.step == 0) {
            return Ok(());
        }
        let mut query = world.query::<(Entity, &Shatters), ()>()?;
        let found = query.on(world)?;
        let found: Vec<_> = found.iter().map(|(entity, _)| entity).collect();
        for entity in found {
            let Some(whole) = wanted(world, places, entity) else {
                continue;
            };
            if !self.asked_shards.insert(whole.name(0)) {
                continue;
            }
            for index in 0..whole.count as usize {
                self.loader.ask(Wanted::Model(whole.name(index)));
            }
        }
        Ok(())
    }
}

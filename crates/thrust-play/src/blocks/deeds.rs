use super::Me;
use crate::Mind;

impl Me<'_> {
    pub fn think(&mut self, mind: &str) {
        self.needs::<Mind>();
        self.change::<Mind>(|own| own.think(mind));
    }

    pub fn doing(&self) -> String {
        let own = self.world.get::<Mind>(self.own);
        own.map(|own| own.doing.clone()).unwrap_or_default()
    }

    pub fn is_doing(&self, deed: &str) -> bool {
        let own = self.world.get::<Mind>(self.own);
        own.is_some_and(|own| own.is_doing(deed))
    }

    pub fn deed_word(&self, place: f32) -> String {
        let own = self.world.get::<Mind>(self.own);
        let place = (place - 1.0).max(0.0) as usize;
        own.and_then(|own| own.given.get(place).cloned())
            .unwrap_or_default()
    }

    pub fn end_deed(&mut self, good: bool) {
        self.change::<Mind>(|own| own.end(good));
    }
}

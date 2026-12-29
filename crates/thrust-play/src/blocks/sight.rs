use super::Me;
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, Resource, World};

pub trait Eyes: Send + Sync {
    fn is_free(&self, world: &World, from: (Entity, Vec3), to: (Entity, Vec3)) -> bool;
}

pub struct Sight(pub std::sync::Arc<dyn Eyes>);

impl Resource for Sight {}

impl Me<'_> {
    pub fn sees(&self, name: &str, reach: f32) -> bool {
        let others = self.named(name);
        others
            .filter_map(|other| Some((other, self.spot_at(other)?)))
            .any(|other| self.sees_at(other, reach))
    }

    pub(crate) fn sees_at(&self, (other, spot): (Entity, Vec3), reach: f32) -> bool {
        let own = self.position();
        let way = spot - own;
        let away = if self.flat {
            way.truncate().length()
        } else {
            way.length()
        };
        let sight = self.world.resource::<Sight>();
        let looks = |sight: &Sight| sight.0.is_free(self.world, (self.own, own), (other, spot));
        away <= reach && other != self.own && sight.is_some_and(looks)
    }
}

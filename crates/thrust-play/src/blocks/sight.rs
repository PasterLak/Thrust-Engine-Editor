use super::Me;
use serde_json::Value;
use std::sync::Arc;
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, Resource, World};
use thrust_reflect::Reflect;

pub trait Eyes: Send + Sync {
    fn is_free(&self, world: Option<&World>, from: (Entity, Vec3), to: (Entity, Vec3)) -> bool;
    fn meets(&self, world: &World, from: (Entity, Vec3), way: Vec3) -> Option<(Entity, f32)>;
}

pub struct Sight(pub Arc<dyn Eyes>);

impl Resource for Sight {}

struct Closed;

impl Eyes for Closed {
    fn is_free(&self, _: Option<&World>, _: (Entity, Vec3), _: (Entity, Vec3)) -> bool {
        false
    }

    fn meets(&self, _: &World, _: (Entity, Vec3), _: Vec3) -> Option<(Entity, f32)> {
        None
    }
}

impl Default for Sight {
    fn default() -> Self {
        Self(Arc::new(Closed))
    }
}

impl Reflect for Sight {
    fn kind() -> String {
        "{}".into()
    }

    fn show(&self) -> Value {
        Value::Object(serde_json::Map::new())
    }

    fn parse(_: &Value) -> Result<Self> {
        Ok(Self::default())
    }

    fn encode(&self, _: &mut Vec<u8>) {}

    fn decode(_: &mut &[u8]) -> Result<Self> {
        Ok(Self::default())
    }

    fn adapt(_: Option<&Value>) -> Result<Self> {
        Ok(Self::default())
    }

    fn patch(&mut self, _: &Value) -> Result<()> {
        Ok(())
    }
}

impl Sight {
    pub fn sees(&self, own: (Entity, Vec3), other: (Entity, Vec3), reach: f32) -> bool {
        own.0 != other.0 && own.1.distance(other.1) <= reach && self.0.is_free(None, own, other)
    }
}

pub fn sees(world: &mut World, own: Entity, name: &str, [reach, angle]: [f32; 2]) -> bool {
    Me::fresh(world, own).sees(name, reach, angle)
}

impl Me<'_> {
    pub fn sees(&self, name: &str, reach: f32, angle: f32) -> bool {
        let others = self.named(name);
        others
            .filter_map(|other| Some((other, self.spot_at(other)?)))
            .any(|other| self.sees_at(other, reach, angle))
    }

    pub(crate) fn sees_at(&self, (other, spot): (Entity, Vec3), reach: f32, angle: f32) -> bool {
        let own = self.position();
        let way = spot - own;
        let way = if self.flat { way.with_z(0.0) } else { way };
        let ahead = || {
            let turned = self.ahead().angle_between(way).to_degrees();
            angle >= 360.0 || turned <= angle * 0.5
        };
        let sight = self.world.resource::<Sight>();
        let looks = |sight: &Sight| sight.0.is_free(Some(self.world), (self.own, own), (other, spot));
        other != self.own && way.length() <= reach && ahead() && sight.is_some_and(looks)
    }
}

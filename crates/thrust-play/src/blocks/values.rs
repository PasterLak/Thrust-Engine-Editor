use super::Me;
use crate::Body;
use crate::seek::{is_yes, look_up, plain, recalled, value_of, write_back};
use thrust_core::EventLog;
use thrust_core::math::Vec3;
use thrust_reflect::{Registry, Value};

const AHEAD: f32 = 12.0;

impl Me<'_> {
    fn found(&self, registry: &Registry, path: &str) -> Option<Value> {
        crate::seek::own_value(self.world, registry, self.own, path)
            .or_else(|| look_up(self.world, registry, path))
            .or_else(|| recalled(self.world, path))
    }

    pub fn value_at(&self, path: &str) -> String {
        let found = self.found(crate::seek::known_types(), path);
        found.as_ref().map(plain).unwrap_or_default()
    }

    pub fn is_on(&self, path: &str) -> bool {
        let found = self.found(crate::seek::known_types(), path);
        found.as_ref().is_some_and(is_yes)
    }

    pub fn data_at(&self, path: &str) -> Option<Value> {
        self.found(crate::seek::known_types(), path)
    }

    pub fn put_value(&mut self, path: &str, words: &str) {
        self.put_data(path, &value_of(words));
    }

    pub(super) fn put_data(&mut self, path: &str, value: &Value) {
        self.forget_names();
        let registry = crate::seek::known_types();
        let own = crate::seek::set_own(self.world, registry, (self.own, path), value);
        if own
            .or_else(|| write_back(self.world, registry, path, value))
            .is_none()
            && let Some(mut log) = self.world.resource_mut::<EventLog>()
        {
            log.push(
                "value.unknown",
                format!("{path} cannot be set to {}", plain(value)),
            );
        }
    }

    pub fn push_deep(&mut self, z: f32) {
        self.push(0.0, 0.0);
        self.change::<Body>(|body| body.velocity.z += z);
    }

    pub fn pull_ahead(&mut self, id: f32, away: f32) -> bool {
        let to = self.from_own(Vec3::NEG_Z * away);
        self.pull_body(id.max(0.0) as u32, to, AHEAD)
    }

    pub fn throw_ahead(&mut self, id: f32, speed: f32) -> bool {
        let way = self.from_own(Vec3::NEG_Z) - self.position();
        self.throw_body(id.max(0.0) as u32, way * speed)
    }
}

use super::{COPIED, Me, twin};
use crate::seek::known_types;
use crate::{Body, Controls, Name, Radio, Thing};
use std::sync::LazyLock;
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_ecs::{Component, Entity, World};
use thrust_reflect::{Reflect, Registry, Value};

static OF_ENGINE: LazyLock<Registry> = LazyLock::new(|| {
    let mut registry = Registry::default();
    crate::engine_types(&mut registry);
    registry
});

fn anew(mut value: Value) -> Value {
    let memory = value.as_object_mut().and_then(|fields| fields.get_mut("memory"));
    if let Some(Value::Object(memory)) = memory
        && memory.contains_key("fresh")
        && memory.contains_key("flows")
    {
        memory.insert("fresh".to_owned(), COPIED.into());
        memory.insert("flows".to_owned(), Value::Array(Vec::new()));
    }
    value
}

pub(super) fn copy_rest(world: &mut World, from: Entity, twin: Entity) {
    for kind in known_types().components() {
        if OF_ENGINE.find_component(kind.name).is_err()
            && let Some(value) = (kind.pick)(world, from, &[])
        {
            let _ = (kind.patch)(world, twin, &anew(value));
        }
    }
}

impl Me<'_> {
    pub fn each<T: Component + Reflect + Default>(
        world: &mut World,
        mut work: impl FnMut(&mut T, &mut Me),
    ) -> Result<()> {
        let mut query = world.query::<(Entity, &T), ()>()?;
        let mut mine: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        crate::multiplayer::here(world, &mut mine);
        super::names::look(world);
        for entity in mine {
            let own = world.get_mut::<T>(entity);
            let Some(mut own) = own.map(|mut own| std::mem::take(&mut *own)) else {
                continue;
            };
            let copied = Self::is_copy(world, entity);
            let mut me = Me::new(world, entity, &[], [false, copied]);
            me.alone = true;
            work(&mut own, &mut me);
            for copy in std::mem::take(&mut me.twins) {
                world.insert(copy, (twin(&own)?,))?;
            }
            if let Some(mut place) = world.get_mut::<T>(entity) {
                *place = own;
            }
        }
        Ok(())
    }

    pub fn exactly(entity: Entity) -> String {
        format!("\u{1}{}", entity.to_bits())
    }

    pub fn entity(&self) -> Entity {
        self.own
    }

    pub fn other(&mut self, entity: Entity) -> Me<'_> {
        Me::outside(&mut *self.world, entity)
    }

    pub fn name(&self) -> String {
        let name = self.world.get::<Name>(self.own);
        name.map(|name| name.text.clone()).unwrap_or_default()
    }

    pub fn nearest(&self, name: &str) -> Option<Entity> {
        self.find(name).or_else(|| self.itself(name))
    }

    pub fn all(&self, name: &str) -> Vec<Entity> {
        self.itself(name).into_iter().chain(self.named(name)).collect()
    }

    pub fn remove(&mut self) {
        self.gone = true;
        if self.alone {
            self.world.despawn(self.own);
        }
    }

    pub fn steer(&self) -> Vec3 {
        let controls = self.world.resource::<Controls>();
        controls.map(|controls| controls.walk()).unwrap_or_default()
    }

    pub fn set_velocity(&mut self, velocity: Vec3) {
        self.needs::<Body>();
        self.drive(|body| body.velocity = velocity);
    }

    pub fn messages(&self) -> Vec<String> {
        self.all_heard()
    }

    pub fn list_at(&self, path: &str) -> Vec<String> {
        match self.data_at(path) {
            Some(Value::Array(items)) => items.iter().map(super::orders::exact).collect(),
            _ => Vec::new(),
        }
    }

    pub fn put_list(&mut self, path: &str, items: &[String]) {
        let items = items.iter().map(|item| item.as_str().into()).collect();
        self.put_data(path, &Value::Array(items));
    }

    pub(super) fn is_copy(world: &World, own: Entity) -> bool {
        let radio = world.resource::<Radio>();
        radio.is_some_and(|radio| radio.is_copied(own))
    }

    pub(super) fn tell_of(&mut self, twin: Entity) {
        if let Some(mut radio) = self.world.resource_mut::<Radio>() {
            radio.copy(twin);
        }
    }

    pub(super) fn shadow(&mut self, name: &str) -> Option<(Entity, Entity)> {
        let from = if name.is_empty() {
            self.own
        } else {
            self.find(name)?
        };
        let parent = self.world.get::<Thing>(from).map_or(0, |thing| thing.parent);
        self.forget_names();
        let twin = self.world.spawn((Thing { id: 0, parent },)).ok()?;
        Some((from, twin))
    }
}

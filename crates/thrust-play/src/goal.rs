use crate::blocks::Me;
use crate::lua::slots::part_name;
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_reflect::{ComponentType, Registry, ResourceType, Value};

pub enum Goal<'r> {
    Part(&'r ComponentType, Entity),
    World(&'r ResourceType),
}

fn placed<'p>(path: &[&'p str]) -> Vec<&'p str> {
    let digit = |(place, name): (usize, &&'p str)| match *name {
        "x" if place > 0 => "0",
        "y" if place > 0 => "1",
        "z" if place > 0 => "2",
        name => name,
    };
    path.iter().enumerate().map(digit).collect()
}

impl<'r> Goal<'r> {
    pub fn of_me(registry: &'r Registry, me: &Me, path: &str) -> Option<(Self, Vec<String>)> {
        let path: Vec<_> = path.split('.').map(|part| part.trim().to_owned()).collect();
        let part = |entity: Entity, name: &str| {
            let mut kinds = registry.components().iter();
            kinds.find(|kind| part_name(kind) == name && (kind.has)(me.world, entity))
        };
        let (first, rest) = path.split_first().filter(|(_, rest)| !rest.is_empty())?;
        if let Some(kind) = part(me.own, first) {
            return Some((Self::Part(kind, me.own), rest.to_vec()));
        }
        if rest.len() > 1
            && let Some(entity) = me.find(first)
        {
            return Some((Self::Part(part(entity, &rest[0])?, entity), rest[1..].to_vec()));
        }
        let kind = registry.resources().iter().find(|kind| kind.name == first)?;
        Some((Self::World(kind), rest.to_vec()))
    }

    pub fn pick(&self, world: &World, path: &[&str]) -> Option<Value> {
        match self {
            Self::Part(kind, entity) => (kind.pick)(world, *entity, path),
            Self::World(kind) => (kind.pick)(world, path),
        }
    }

    pub fn patch(&self, world: &mut World, change: &Value) -> Result<()> {
        match self {
            Self::Part(kind, entity) => (kind.patch)(world, *entity, change),
            Self::World(kind) => (kind.patch)(world, change),
        }
    }

    pub fn number(&self, world: &World, path: &str) -> Option<f32> {
        let mut parts = [""; 8];
        let mut count = 0;
        for part in path.split('.') {
            *parts.get_mut(count)? = part;
            count += 1;
        }
        let path = &parts[..count];
        let own = self.pick(world, path);
        let own = own.or_else(|| (count > 1).then(|| self.pick(world, &placed(path)))?);
        number(&own?)
    }

    pub fn set(&self, world: &mut World, path: &[&str], mut new: Value) -> Option<Result<()>> {
        let path = placed(path);
        for (place, name) in path.iter().enumerate().skip(1).rev() {
            let mut whole = self.pick(world, &path[..place])?;
            match (&mut whole, name.parse::<usize>()) {
                (Value::Array(list), Ok(index)) if index < list.len() => list[index] = new,
                (Value::Object(fields), _) => {
                    fields.insert((*name).to_owned(), new);
                }
                _ => return None,
            }
            new = whole;
        }
        let change = Value::Object([((*path.first()?).to_owned(), new)].into_iter().collect());
        Some(self.patch(world, &change))
    }
}

pub fn number(value: &Value) -> Option<f32> {
    match value {
        Value::Bool(flag) => Some(f32::from(u8::from(*flag))),
        Value::Number(number) => number.as_f64().map(|number| number as f32),
        Value::String(text) => Some(f32::from(u8::from(!text.is_empty()))),
        Value::Array(list) => Some(list.len() as f32),
        _ => None,
    }
}

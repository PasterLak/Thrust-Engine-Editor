use crate::blocks::{Me, forget_names};
use crate::lua::slots::part_name;
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_reflect::{ComponentType, Registry, ResourceType, Value};

pub enum Goal<'r> {
    Part(&'r ComponentType, Entity),
    World(&'r ResourceType),
}

pub struct Road {
    parts: Vec<String>,
    own: Vec<usize>,
    other: Vec<usize>,
    world: Option<usize>,
}

impl Road {
    pub fn new(registry: &Registry, path: &str) -> Self {
        let parts: Vec<_> = path.split('.').map(|part| part.trim().to_owned()).collect();
        let kinds = |name: Option<&String>| -> Vec<usize> {
            let all = registry.components().iter().enumerate();
            all.filter(|(_, kind)| name.is_some_and(|name| part_name(kind) == name))
                .map(|(place, _)| place)
                .collect()
        };
        let mut worlds = registry.resources().iter();
        Self {
            own: kinds(parts.first()),
            other: kinds(parts.get(1)),
            world: worlds.position(|kind| kind.name == parts[0]),
            parts,
        }
    }

    pub fn goal<'r>(&self, registry: &'r Registry, me: &Me) -> Option<(Goal<'r>, &[String])> {
        let part = |entity: Entity, kinds: &[usize]| {
            let mut kinds = kinds.iter().filter_map(|place| registry.components().get(*place));
            kinds.find(|kind| (kind.has)(me.world, entity))
        };
        let (first, rest) = self.parts.split_first().filter(|(_, rest)| !rest.is_empty())?;
        if let Some(kind) = part(me.own, &self.own) {
            return Some((Goal::Part(kind, me.own), rest));
        }
        if rest.len() > 1
            && let Some(entity) = me.find(first)
        {
            return Some((Goal::Part(part(entity, &self.other)?, entity), &rest[1..]));
        }
        Some((Goal::World(registry.resources().get(self.world?)?), rest))
    }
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

impl Goal<'_> {
    pub fn pick(&self, world: &World, path: &[&str]) -> Option<Value> {
        match self {
            Self::Part(kind, entity) => (kind.pick)(world, *entity, path),
            Self::World(kind) => (kind.pick)(world, path),
        }
    }

    pub fn patch(&self, world: &mut World, change: &Value) -> Result<()> {
        match self {
            Self::Part(kind, entity) => {
                if kind.name == "Name" {
                    forget_names(world);
                }
                (kind.patch)(world, *entity, change)
            }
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

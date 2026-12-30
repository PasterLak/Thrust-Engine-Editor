use super::{is_entity, references};
use serde_json::{Value, json};
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_play::lua::slots::find_part;
use thrust_play::{Name, is_meant, split_reference};
use thrust_reflect::{ComponentType, Reflect, Registry};

pub type Want<'r> = (Entity, &'r ComponentType, String, String);

pub fn wants<'r>(registry: &'r Registry, entity: Entity, thing: &Value) -> Vec<Want<'r>> {
    let mut found = Vec::new();
    let parts = thing.get("parts").and_then(Value::as_object);
    for (part, value) in parts.into_iter().flatten() {
        if let Ok(kind) = find_part(registry, part) {
            let own = references(value, kind.kind).into_iter();
            found.extend(own.map(|(field, wanted)| (entity, kind, field, wanted)));
        }
    }
    found
}

pub fn settle(world: &mut World, waiting: Vec<Want>, problems: &mut Vec<String>) -> Result<()> {
    for (entity, kind, field, wanted) in waiting {
        let (name, id) = split_reference(&wanted);
        let mut others = world.entities().filter(|other| is_meant(world, *other, &wanted));
        let other = others.next();
        let several = id == Some(0) && others.next().is_some();
        drop(others);
        match other.filter(|_| !several) {
            Some(other) => (kind.patch)(world, entity, &json!({ field: other.show() }))?,
            None => problems.push(format!("{}.{field}: `{name}` is not in the scene", kind.name)),
        }
    }
    Ok(())
}

pub fn pointing_at<'r>(
    world: &World,
    registry: &'r Registry,
    targets: &[Entity],
) -> Vec<(Entity, &'r ComponentType, String, Entity)> {
    let mut found = Vec::new();
    let kinds: Vec<_> = registry
        .components()
        .iter()
        .map(|kind| (kind, (kind.kind)()))
        .collect();
    let kinds = kinds.iter().filter(|(_, text)| text.contains(": entity"));
    for (kind, text) in kinds {
        for entity in world.entities() {
            let value = (kind.pick)(world, entity, &[]);
            for (field, value) in value.as_ref().and_then(Value::as_object).into_iter().flatten() {
                let target = value.as_str().and_then(|text| text.parse::<Entity>().ok());
                let target = target.filter(|target| targets.contains(target) && is_entity(field, text));
                found.extend(target.map(|target| (entity, *kind, field.clone(), target)));
            }
        }
    }
    found
}

pub fn drop_strangers(world: &World, registry: &Registry, thing: &mut Value, guests: u32) {
    let parts = thing.get_mut("parts").and_then(Value::as_object_mut);
    for (part, value) in parts.into_iter().flatten() {
        let Ok(kind) = find_part(registry, part) else {
            continue;
        };
        for (field, wanted) in references(value, kind.kind) {
            let (name, id) = split_reference(&wanted);
            let known = |entity: Entity| {
                let own = world.get::<Name>(entity).is_some_and(|own| own.text == name);
                own && is_meant(world, entity, &wanted)
            };
            if id.is_none_or(|id| id < guests)
                && !world.entities().any(known)
                && let Some(fields) = value.as_object_mut()
            {
                fields.remove(&field);
            }
        }
    }
}

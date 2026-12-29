use serde_json::{Map, Value, json};
#[cfg(feature = "live")]
use std::cell::RefCell;
#[cfg(feature = "live")]
use std::collections::HashSet;
#[cfg(feature = "live")]
use thrust_core::Error;
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_play::lua::slots::{find_part, is_loose, part_name};
#[cfg(feature = "live")]
use thrust_play::{Body, Motion};
use thrust_play::{Name, Thing, is_meant, reference, renew, split_reference};
use thrust_reflect::{Reflect, Registry};

fn id_of(value: &Value) -> u32 {
    value.get("id").and_then(Value::as_u64).unwrap_or(0) as u32
}

#[cfg(feature = "live")]
thread_local! {
    static FOUND: RefCell<crate::eye::Known> = RefCell::new(crate::eye::Known::default());
}

#[cfg(feature = "live")]
pub fn find(world: &World, id: u32) -> Option<Entity> {
    let same = |entity: &Entity| world.get::<Thing>(*entity).is_some_and(|thing| thing.id == id);
    FOUND.with_borrow_mut(|found| {
        if let Some(entity) = found.get(&id).filter(|entity| same(entity)) {
            return Some(*entity);
        }
        found.clear();
        let known = world.entities();
        found.extend(known.filter_map(|entity| Some((world.get::<Thing>(entity)?.id, entity))));
        found.get(&id).copied()
    })
}

fn without_old_fields(adapt: fn(&Value) -> Result<Value>, value: &Value) -> Result<Value> {
    let known = adapt(&json!({}))?;
    let mut value = value.clone();
    if let (Value::Object(fields), Value::Object(known)) = (&mut value, known) {
        fields.retain(|name, _| known.contains_key(name));
    }
    Ok(value)
}

fn is_entity(field: &str, kind: &str) -> bool {
    [format!("{{{field}: entity"), format!(", {field}: entity")]
        .iter()
        .any(|start| kind.contains(start.as_str()))
}

fn references(value: &Value, kind: fn() -> String) -> Vec<(String, String)> {
    let fields = value.as_object().into_iter().flatten();
    let given = fields.filter_map(|(field, value)| Some((field, value.as_str()?)));
    let given: Vec<_> = given
        .filter(|(_, text)| split_reference(text).1.is_some())
        .collect();
    if given.is_empty() {
        return Vec::new();
    }
    let kind = kind();
    given
        .into_iter()
        .filter(|(field, _)| is_entity(field, &kind))
        .map(|(field, text)| (field.clone(), text.to_owned()))
        .collect()
}

fn with_references(world: &World, kind: fn() -> String, mut value: Value) -> Value {
    let fields = value.as_object_mut().into_iter().flatten();
    let mut known = None;
    for (field, value) in fields {
        let Some(entity) = value.as_str().and_then(|text| text.parse::<Entity>().ok()) else {
            continue;
        };
        if !is_entity(field, known.get_or_insert_with(kind)) {
            continue;
        }
        if let (Some(thing), Some(name)) = (world.get::<Thing>(entity), world.get::<Name>(entity)) {
            *value = reference(&name.text, thing.id).into();
        }
    }
    value
}

fn put_parts(
    world: &mut World,
    registry: &Registry,
    entity: Entity,
    parts: Option<&Value>,
    problems: &mut Vec<String>,
) {
    let Some(Value::Object(parts)) = parts else {
        return;
    };
    for (name, value) in parts {
        let outcome = find_part(registry, name).and_then(|kind| {
            let mut value = without_old_fields(kind.adapt, value)?;
            for (field, wanted) in references(&value, kind.kind) {
                let meant = world.entities().find(|entity| is_meant(world, *entity, &wanted));
                match (meant, value.as_object_mut()) {
                    (Some(meant), _) => value[field.as_str()] = meant.show(),
                    (None, Some(fields)) => drop(fields.remove(&field)),
                    _ => {}
                }
            }
            (kind.patch)(world, entity, &value)
        });
        if let Err(error) = outcome {
            problems.push(format!("{name}: {}", error.message));
        }
    }
}

fn spawn(
    world: &mut World,
    registry: &Registry,
    value: &Value,
    problems: &mut Vec<String>,
) -> Result<Entity> {
    let parent = value.get("parent").and_then(Value::as_u64).unwrap_or(0) as u32;
    let entity = world.spawn((Thing {
        id: id_of(value),
        parent,
    },))?;
    let mut parts = value.get("parts").cloned();
    parts.iter_mut().for_each(renew);
    put_parts(world, registry, entity, parts.as_ref(), problems);
    Ok(entity)
}

pub fn load(world: &mut World, registry: &Registry, scene: &Value) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    let old: Vec<_> = world.entities().collect();
    for entity in old {
        if world.contains(entity) {
            world.despawn(entity);
        }
    }
    let given = scene.get("world");
    for kind in registry.resources() {
        (kind.patch)(world, &(kind.adapt)(&json!({}))?)?;
        if let Some(value) = given.and_then(|given| given.get(kind.name))
            && let Err(error) =
                without_old_fields(kind.adapt, value).and_then(|value| (kind.patch)(world, &value))
        {
            problems.push(format!("{}: {}", kind.name, error.message));
        }
    }
    let things = scene.get("things").and_then(Value::as_array);
    let mut waiting = Vec::new();
    for thing in things.into_iter().flatten() {
        let entity = spawn(world, registry, thing, &mut problems)?;
        for (part, value) in thing
            .get("parts")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if let Ok(kind) = find_part(registry, part) {
                let found = references(value, kind.kind).into_iter();
                waiting.extend(found.map(|(field, wanted)| (entity, kind, field, wanted)));
            }
        }
    }
    for (entity, kind, field, wanted) in waiting {
        let (name, id) = split_reference(&wanted);
        let same = |other: &Entity| {
            world
                .get::<Thing>(*other)
                .is_some_and(|thing| Some(thing.id) == id)
        };
        let other = world.entities().find(same).map(|other| other.show());
        match other {
            Some(other) => (kind.patch)(world, entity, &json!({ field: other }))?,
            None => problems.push(format!("{}.{field}: `{name}` is not in the scene", kind.name)),
        }
    }
    Ok(problems)
}

pub fn add(world: &mut World, registry: &Registry, things: &[Value]) -> Result<()> {
    let mut problems = Vec::new();
    for thing in things {
        spawn(world, registry, thing, &mut problems)?;
    }
    Ok(())
}

pub fn shared(world: &World, registry: &Registry, next: &Value) -> Vec<(&'static str, Value)> {
    let given = next.get("world");
    let own = registry.resources().iter().filter(|kind| {
        (is_loose(kind.path)
            || kind.name == "Rulebook"
            || kind.name == "Values"
            || kind.name == "Graphs"
            || !kind.path.starts_with("thrust_play::"))
            && given.is_none_or(|given| given.get(kind.name).is_none())
    });
    own.filter_map(|kind| Some((kind.name, (kind.pick)(world, &[])?)))
        .collect()
}

pub fn share(world: &mut World, registry: &Registry, kept: &[(&'static str, Value)]) -> Result<()> {
    for (name, value) in kept {
        (registry.find_resource(name)?.patch)(world, value)?;
    }
    Ok(())
}

#[cfg(feature = "live")]
pub fn set(world: &mut World, registry: &Registry, change: &Value) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    let Some(entity) = find(world, id_of(change)) else {
        spawn(world, registry, change, &mut problems)?;
        return Ok(problems);
    };
    if let Some(parent) = change.get("parent").and_then(Value::as_u64)
        && let Some(mut thing) = world.get_mut::<Thing>(entity)
    {
        thing.parent = parent as u32;
    }
    for name in change.get("gone").and_then(Value::as_array).into_iter().flatten() {
        let kind = find_part(registry, name.as_str().unwrap_or_default())?;
        if (kind.has)(world, entity) {
            (kind.remove)(world, entity)?;
        }
    }
    put_parts(world, registry, entity, change.get("parts"), &mut problems);
    Ok(problems)
}

#[cfg(feature = "live")]
pub fn set_world(world: &mut World, registry: &Registry, change: &Value) -> Result<()> {
    let name = change.get("name").and_then(Value::as_str).unwrap_or_default();
    let value = change
        .get("value")
        .ok_or_else(|| Error::new("stage.message", "the value is missing"))?;
    let kind = registry.find_resource(name)?;
    if value.is_null() {
        return (kind.patch)(world, &(kind.adapt)(&json!({}))?);
    }
    (kind.patch)(world, value)
}

pub fn parts_of(world: &World, registry: &Registry, entity: Entity) -> Value {
    let kinds = registry.components().iter().filter(|kind| kind.name != "Thing");
    let parts: Map<_, _> = kinds
        .filter_map(|kind| {
            let value = (kind.pick)(world, entity, &[])?;
            Some((
                part_name(kind).to_owned(),
                with_references(world, kind.kind, value),
            ))
        })
        .collect();
    Value::Object(parts)
}

pub fn resources(world: &World, registry: &Registry) -> Value {
    let kinds = registry.resources().iter();
    let all: Map<_, _> = kinds
        .filter_map(|kind| Some((kind.name.to_owned(), (kind.pick)(world, &[])?)))
        .collect();
    Value::Object(all)
}

#[cfg(feature = "live")]
pub fn still(world: &World, registry: &Registry, places: &crate::eye::Known) -> HashSet<Entity> {
    const QUIET: [&str; 9] = [
        "Thing", "Name", "Place", "Look", "Lamp", "Land", "Sound", "Baked", "Collider",
    ];
    let parts = registry.components();
    let loud: Vec<_> = parts.iter().filter(|kind| !QUIET.contains(&kind.name)).collect();
    let alone = |entity: Entity| {
        let mut own = loud
            .iter()
            .filter(|kind| (kind.pick)(world, entity, &[]).is_some());
        own.all(|kind| {
            let body = world.get::<Body>(entity).filter(|_| kind.name == "Body");
            body.is_some_and(|body| body.motion == Motion::Fixed)
        })
    };
    let quiet: HashSet<_> = places.values().copied().filter(|entity| alone(*entity)).collect();
    let held = |entity: &Entity| {
        let mut above = world.get::<Thing>(*entity).map_or(0, |thing| thing.parent);
        for _ in 0..64 {
            let Some(parent) = places.get(&above).filter(|_| above != 0) else {
                return true;
            };
            if !quiet.contains(parent) {
                return false;
            }
            above = world.get::<Thing>(*parent).map_or(0, |thing| thing.parent);
        }
        false
    };
    quiet.iter().copied().filter(held).collect()
}

#[cfg(feature = "live")]
pub fn catalogue(registry: &Registry) -> Value {
    let blank = json!({});
    let entry = |name: &str, kind: String, value: Result<Value>| json!({ "name": name, "kind": kind, "value": value.unwrap_or(Value::Null) });
    let parts = registry.components().iter();
    let parts: Vec<_> = parts
        .filter(|kind| !thrust_play::INNER.contains(&kind.name))
        .map(|kind| entry(part_name(kind), (kind.kind)(), (kind.adapt)(&blank)))
        .collect();
    let world = registry.resources().iter();
    let world: Vec<_> = world
        .filter(|kind| !thrust_play::INNER.contains(&kind.name))
        .map(|kind| entry(kind.name, (kind.kind)(), (kind.adapt)(&blank)))
        .collect();
    json!({ "say": "catalogue", "parts": parts, "world": world })
}

#[cfg(feature = "live")]
pub fn spawned(world: &World, limit: usize) -> Value {
    let mut rows = Vec::new();
    let mut count = 0;
    for entity in world.entities() {
        if world.get::<Thing>(entity).is_some_and(|thing| thing.id != 0) {
            continue;
        }
        count += 1;
        if rows.len() < limit {
            let name = world.get::<Name>(entity).map_or("", |name| name.text.as_str());
            rows.push(json!({ "entity": entity.to_bits(), "name": name }));
        }
    }
    json!({ "count": count, "rows": rows })
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_play::Lamp;

    struct Score {
        points: f32,
    }
    thrust_play::resource!(Score { points: 0.0 });

    #[test]
    fn values_of_scripts_go_along_to_the_next_scene() {
        let mut registry = Registry::default();
        thrust_play::engine_types(&mut registry);
        registry.resource::<Score>();
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        thrust_play::begin(&mut world).unwrap();
        world.insert_resource(Score { points: 4.0 });
        let next = json!({ "world": { "Weather": { "hour": 3.0 } } });
        let kept = shared(&world, &registry, &next);
        let names: Vec<_> = kept.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["Values", "Rulebook", "Graphs", "Score"]);
        load(&mut world, &registry, &next).unwrap();
        assert_eq!(world.resource::<Score>().unwrap().points, 0.0);
        share(&mut world, &registry, &kept).unwrap();
        assert_eq!(world.resource::<Score>().unwrap().points, 4.0);
        let given = json!({ "world": { "Score": {}, "Rulebook": {}, "Values": {}, "Graphs": {} } });
        assert!(shared(&world, &registry, &given).is_empty());
    }

    struct Guard {
        door: Option<Entity>,
        speed: f32,
    }
    thrust_play::part!(Guard {
        door: None,
        speed: 1.0
    });

    #[test]
    fn a_part_can_point_at_a_thing_that_comes_later() {
        let mut registry = Registry::default();
        thrust_play::engine_types(&mut registry);
        registry.component::<Guard>();
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        thrust_play::begin(&mut world).unwrap();
        let door = |id: u32| json!({ "id": id, "parts": { "Name": { "text": "Door" } } });
        let guard = |wanted: &str| json!({ "id": 1, "parts": { "Guard": { "door": wanted } } });
        let scene = json!({ "things": [guard("Door#3"), door(2), door(3)] });
        assert!(load(&mut world, &registry, &scene).unwrap().is_empty());
        let find = |world: &World, id: u32| {
            let same = |entity: &Entity| world.get::<Thing>(*entity).is_some_and(|thing| thing.id == id);
            world.entities().find(same).unwrap()
        };
        let own = find(&world, 1);
        assert_eq!(world.get::<Guard>(own).unwrap().door, Some(find(&world, 3)));
        assert_eq!(parts_of(&world, &registry, own)["Guard"]["door"], "Door#3");
        let lost = json!({ "things": [guard("Door#9")] });
        assert_eq!(load(&mut world, &registry, &lost).unwrap().len(), 1);
    }

    #[test]
    fn fields_a_part_no_longer_has_are_left_out() {
        let mut registry = Registry::default();
        thrust_play::engine_types(&mut registry);
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        thrust_play::begin(&mut world).unwrap();
        let lamp = json!({ "power": 3.0, "radius": 0.1 });
        let scene = json!({ "things": [{ "id": 1, "parts": { "Lamp": lamp } }] });
        assert_eq!(load(&mut world, &registry, &scene).unwrap(), Vec::<String>::new());
        let lamp = world
            .entities()
            .find_map(|entity| world.get::<Lamp>(entity))
            .unwrap();
        assert_eq!((lamp.power, lamp.reach), (3.0, 10.0));
        let wrong = json!({ "things": [{ "id": 1, "parts": { "Lamp": { "power": "much" } } }] });
        assert_eq!(load(&mut world, &registry, &wrong).unwrap().len(), 1);
    }

    #[cfg(feature = "live")]
    #[test]
    fn a_value_taken_back_is_the_usual_one_again() {
        let mut registry = Registry::default();
        thrust_play::engine_types(&mut registry);
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        thrust_play::begin(&mut world).unwrap();
        let power = |world: &World| {
            let entity = find(world, 1).unwrap();
            world.get::<Lamp>(entity).unwrap().power
        };
        let scene = json!({ "things": [{ "id": 1, "parts": { "Lamp": {} } }] });
        load(&mut world, &registry, &scene).unwrap();
        let usual = power(&world);
        let change = json!({ "id": 1, "parts": { "Lamp": { "power": usual + 5.0 } } });
        set(&mut world, &registry, &change).unwrap();
        assert_eq!(power(&world), usual + 5.0);
        let back = json!({ "id": 1, "parts": { "Lamp": {} }, "gone": ["Lamp"] });
        assert!(set(&mut world, &registry, &back).unwrap().is_empty());
        assert_eq!(power(&world), usual);
    }
}

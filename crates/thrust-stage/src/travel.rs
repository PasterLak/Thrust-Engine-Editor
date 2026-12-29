use crate::scene;
use serde_json::{Value, json};
use std::collections::HashMap;
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_play::{Lasting, Name, Thing};
use thrust_reflect::Registry;

const FIRST: u32 = 1 << 30;

fn children(world: &World) -> HashMap<u32, Vec<Entity>> {
    let mut all: HashMap<u32, Vec<Entity>> = HashMap::new();
    for entity in world.entities() {
        if let Some(thing) = world.get::<Thing>(entity).filter(|thing| thing.parent != 0) {
            all.entry(thing.parent).or_default().push(entity);
        }
    }
    all
}

fn lasting(world: &World) -> Vec<Entity> {
    let all = world.entities();
    all.filter(|entity| world.get::<Lasting>(*entity).is_some_and(|own| own.on))
        .collect()
}

pub fn pack(world: &World, registry: &Registry) -> Vec<Value> {
    let mut packed: Vec<Value> = Vec::new();
    let first = lasting(world);
    if first.is_empty() {
        return packed;
    }
    let below = children(world);
    let mut open: Vec<_> = first.into_iter().map(|entity| (entity, 0)).collect();
    let mut seen = Vec::new();
    while let Some((entity, parent)) = open.pop() {
        if seen.contains(&entity) {
            continue;
        }
        seen.push(entity);
        let id = FIRST + packed.len() as u32;
        let old = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
        let parts = scene::parts_of(world, registry, entity);
        packed.push(json!({ "id": id, "parent": parent, "parts": parts }));
        if old != 0 {
            let own = below.get(&old).into_iter().flatten();
            open.extend(own.map(|child| (*child, id)));
        }
    }
    packed
}

pub fn unpack(world: &mut World, registry: &Registry, packed: &[Value]) -> Result<()> {
    if packed.is_empty() {
        return Ok(());
    }
    let name = |own: &Value| own["parts"]["Name"]["text"].as_str().map(str::to_owned);
    let top = packed.iter().filter(|own| own["parent"] == 0);
    let names: Vec<_> = top.filter_map(name).collect();
    for entity in lasting(world) {
        let own = world.get::<Name>(entity).map(|name| name.text.clone());
        if own.is_some_and(|own| names.contains(&own)) {
            remove(world, entity);
        }
    }
    scene::add(world, registry, packed)
}

fn remove(world: &mut World, entity: Entity) {
    let below = children(world);
    let mut open = vec![entity];
    while let Some(entity) = open.pop() {
        let id = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
        if !world.despawn(entity) || id == 0 {
            continue;
        }
        open.extend(below.get(&id).into_iter().flatten().copied());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_play::{Lamp, Place};

    #[test]
    fn a_lasting_thing_goes_along_with_its_children_and_takes_the_place_of_its_twin() {
        let mut registry = Registry::default();
        thrust_play::engine_types(&mut registry);
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        thrust_play::begin(&mut world).unwrap();
        let thing = |id: u32, parent: u32, name: &str, more: Value| {
            let mut parts = json!({ "Name": { "text": name }, "Place": {} });
            let own = parts.as_object_mut().unwrap();
            own.extend(more.as_object().unwrap().clone());
            json!({ "id": id, "parent": parent, "parts": parts })
        };
        let hero = |power: f32| thing(1, 0, "Hero", json!({ "Lasting": {}, "Lamp": { "power": power } }));
        let one =
            json!({ "things": [hero(7.0), thing(2, 1, "Hat", json!({})), thing(3, 0, "Tree", json!({}))] });
        let two =
            json!({ "things": [thing(2, 0, "House", json!({})), hero(1.0), thing(5, 1, "Hat", json!({}))] });
        scene::load(&mut world, &registry, &one).unwrap();
        for _ in 0..3 {
            let packed = pack(&world, &registry);
            assert_eq!(packed.len(), 2);
            scene::load(&mut world, &registry, &two).unwrap();
            unpack(&mut world, &registry, &packed).unwrap();
            let named = |name: &str| {
                let own = |entity: &Entity| world.get::<Name>(*entity).is_some_and(|own| own.text == name);
                world.entities().filter(own).collect::<Vec<_>>()
            };
            let (heroes, hats) = (named("Hero"), named("Hat"));
            assert_eq!(
                (
                    heroes.len(),
                    hats.len(),
                    named("House").len(),
                    named("Tree").len()
                ),
                (1, 1, 1, 0)
            );
            assert_eq!(world.get::<Lamp>(heroes[0]).unwrap().power, 7.0);
            let (hero, hat) = (
                world.get::<Thing>(heroes[0]).unwrap(),
                world.get::<Thing>(hats[0]).unwrap(),
            );
            assert!(hat.parent == hero.id && world.get::<Place>(hats[0]).is_some());
        }
    }
}

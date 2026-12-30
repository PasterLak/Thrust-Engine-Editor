use crate::scene;
use serde_json::{Value, json};
use std::collections::HashMap;
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_play::blocks::{FIRST_GUEST, give_numbers};
use thrust_play::copies::repoint;
use thrust_play::{Lasting, Name, Thing};
use thrust_reflect::{Reflect, Registry};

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

pub fn pack(world: &mut World, registry: &Registry) -> Vec<Value> {
    let first = lasting(world);
    if first.is_empty() {
        return Vec::new();
    }
    give_numbers(world, &first);
    let below = children(world);
    let mut open: Vec<_> = first.into_iter().map(|entity| (entity, 0)).collect();
    let (mut seen, mut going, mut ids) = (Vec::new(), Vec::new(), HashMap::new());
    while let Some((entity, parent)) = open.pop() {
        if seen.contains(&entity) {
            continue;
        }
        seen.push(entity);
        let id = FIRST_GUEST + going.len() as u32;
        let old = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
        going.push((entity, id, parent));
        if old != 0 {
            ids.insert(old, id);
            let own = below.get(&old).into_iter().flatten();
            open.extend(own.map(|child| (*child, id)));
        }
    }
    let lost: Vec<_> = going.iter().map(|(entity, ..)| *entity).collect();
    give_numbers(world, &lost);
    for (entity, id, _) in &going {
        ids.insert(world.get::<Thing>(*entity).map_or(0, |thing| thing.id), *id);
    }
    let packed = going.into_iter().map(|(entity, id, parent)| {
        let mut parts = scene::parts_of(world, registry, entity);
        if let Some(parts) = parts.as_object_mut() {
            let gone = |old| (old >= FIRST_GUEST).then_some(0);
            repoint(parts, &|old| ids.get(&old).copied().or_else(|| gone(old)));
        }
        json!({ "id": id, "parent": parent, "parts": parts })
    });
    packed.collect()
}

pub fn unpack(world: &mut World, registry: &Registry, mut packed: Vec<Value>) -> Result<()> {
    if packed.is_empty() {
        return Ok(());
    }
    let name = |own: &Value| own["parts"]["Name"]["text"].as_str().map(str::to_owned);
    let top = packed.iter().filter(|own| own["parent"] == 0);
    let names: Vec<_> = top.filter_map(name).collect();
    let mut twins = lasting(world);
    twins.retain(|twin| {
        world
            .get::<Name>(*twin)
            .is_some_and(|own| names.contains(&own.text))
    });
    for thing in &mut packed {
        scene::drop_strangers(world, registry, thing, FIRST_GUEST);
    }
    let named = |world: &World, entity: Entity| world.get::<Name>(entity).map(|own| own.text.clone());
    let pointing: Vec<_> = scene::pointing_at(world, registry, &twins)
        .into_iter()
        .map(|(entity, kind, field, twin)| (entity, kind, field, named(world, twin)))
        .collect();
    for entity in twins {
        remove(world, entity);
    }
    scene::add(world, registry, &packed)?;
    for (entity, kind, field, name) in pointing {
        let own = lasting(world).into_iter().find(|own| named(world, *own) == name);
        if let Some(own) = own.filter(|_| world.contains(entity)) {
            (kind.patch)(world, entity, &json!({ field: own.show() }))?;
        }
    }
    Ok(())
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

    struct Guard {
        door: Option<Entity>,
        next: Option<Entity>,
    }
    thrust_play::part!(Guard {
        door: None,
        next: None
    });

    #[test]
    fn things_that_travel_keep_pointing_at_each_other() {
        let mut registry = Registry::default();
        thrust_play::engine_types(&mut registry);
        registry.component::<Guard>();
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        thrust_play::begin(&mut world).unwrap();
        let thing = |id: u32, parent: u32, name: &str, more: Value| {
            let mut parts = json!({ "Name": { "text": name }, "Place": {} });
            let own = parts.as_object_mut().unwrap();
            own.extend(more.as_object().unwrap().clone());
            json!({ "id": id, "parent": parent, "parts": parts })
        };
        let lasts =
            |door: &str, next: &str| json!({ "Lasting": {}, "Guard": { "door": door, "next": next } });
        let one = json!({ "things": [
            thing(1, 0, "Hero", lasts("Hat#2", "Dog#4")),
            thing(2, 1, "Hat", json!({ "Guard": { "door": "Hero#1" } })),
            thing(3, 0, "Door", json!({})),
            thing(4, 0, "Dog", lasts("Hero#1", "Door#3")),
        ] });
        let two = json!({ "things": [
            thing(2, 0, "Eye", json!({ "Guard": { "door": "Hero#5" } })),
            thing(3, 0, "House", json!({})),
            thing(4, 0, "Wall", json!({})),
            thing(5, 0, "Hero", lasts("House#3", "Wall#4")),
        ] });
        assert_eq!(
            scene::load(&mut world, &registry, &one).unwrap(),
            Vec::<String>::new()
        );
        for _ in 0..3 {
            let packed = pack(&mut world, &registry);
            scene::load(&mut world, &registry, &two).unwrap();
            unpack(&mut world, &registry, packed).unwrap();
            let points = |name: &str| {
                let own = |entity: &Entity| world.get::<Name>(*entity).is_some_and(|own| own.text == name);
                let all: Vec<_> = world.entities().filter(own).collect();
                assert_eq!(all.len(), 1, "{name}");
                let guard = world.get::<Guard>(all[0]).unwrap();
                [guard.door, guard.next].map(|other| {
                    other.map_or("", |other| {
                        world.get::<Name>(other).map_or("gone", |own| &own.text)
                    })
                })
            };
            assert_eq!(points("Hero"), ["Hat", "Dog"]);
            assert_eq!(points("Hat"), ["Hero", ""]);
            assert_eq!(points("Dog"), ["Hero", ""]);
            assert_eq!(points("Eye"), ["Hero", ""]);
        }
    }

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
            let packed = pack(&mut world, &registry);
            assert_eq!(packed.len(), 2);
            scene::load(&mut world, &registry, &two).unwrap();
            unpack(&mut world, &registry, packed).unwrap();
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

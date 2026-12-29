use crate::gadgets::{COPIES, family, is_copy, pattern_of};
use crate::session::Session;
use crate::widgets::all;
use std::collections::HashMap;
use thrust_core::Result;
use thrust_ecs::Entity;
use thrust_play::blocks::Me;
use thrust_play::seek::{look_up, plain};
use thrust_play::{Each, Name, Place, Signals, Thing};
use thrust_reflect::Value;

const LONGEST: usize = 200;

fn written(value: &mut Value, item: &str, number: &str) {
    match value {
        Value::String(text) if text.contains('{') => {
            *text = text.replace("{item}", item).replace("{number}", number);
        }
        Value::Array(list) => list.iter_mut().for_each(|value| written(value, item, number)),
        Value::Object(fields) => fields.values_mut().for_each(|value| written(value, item, number)),
        _ => {}
    }
}

impl Session {
    fn items_of(&mut self, list: Entity) -> Option<Vec<String>> {
        let (of, most) = {
            let each = self.world.get::<Each>(list)?;
            (each.of.trim().to_owned(), (each.limit as usize).min(LONGEST))
        };
        let mut items = if of.contains('(') {
            Me::outside(&mut self.world, list).find_facts(&of)
        } else {
            let (world, registry) = self.parts();
            let value = match look_up(world, registry, &of) {
                Some(value) => value,
                None => thrust_play::seek::value_of(&of),
            };
            match value {
                Value::Array(list) => list.iter().map(plain).collect(),
                Value::Number(number) => {
                    let count = number.as_f64().unwrap_or(0.0).max(0.0) as usize;
                    (1..=count.min(most)).map(|place| place.to_string()).collect()
                }
                other => {
                    let words = plain(&other);
                    let words = words.split([';', ',']).map(|word| word.trim().to_owned());
                    words.filter(|word| !word.is_empty()).collect()
                }
            }
        };
        items.truncate(most);
        Some(items)
    }

    pub(crate) fn copy_each(&mut self) -> Result<()> {
        for list in all::<Each>(&mut self.world)? {
            let Some(items) = self.items_of(list) else {
                continue;
            };
            let id = self.world.get::<Thing>(list).map_or(0, |thing| thing.id);
            let same = self
                .world
                .get::<Each>(list)
                .is_some_and(|each| each.known == items);
            if same || id == 0 {
                continue;
            }
            let Some(pattern) = pattern_of(&self.world, list) else {
                continue;
            };
            let world = &self.world;
            let old = world.entities().filter(|own| {
                world
                    .get::<Thing>(*own)
                    .is_some_and(|thing| thing.parent == id && is_copy(thing.id))
            });
            let old: Vec<_> = old.collect();
            for entity in old {
                for own in family(&self.world, entity) {
                    self.world.despawn(own);
                }
            }
            for (index, item) in items.iter().enumerate() {
                self.copy_pattern(pattern, (id, index), item)?;
            }
            if let Some(mut each) = self.world.get_mut::<Each>(list) {
                each.known = items;
            }
        }
        Ok(())
    }

    fn copy_pattern(&mut self, pattern: Entity, (list, index): (u32, usize), item: &str) -> Result<()> {
        let family = family(&self.world, pattern);
        let world = &self.world;
        let ids = world
            .entities()
            .filter_map(|own| Some(world.get::<Thing>(own)?.id));
        let first = ids.filter(|id| is_copy(*id)).max().map_or(COPIES, |id| id + 1);
        let mut known = HashMap::new();
        for (place, own) in family.iter().enumerate() {
            let old = world.get::<Thing>(*own).map_or(0, |thing| thing.id);
            known.insert(old, first + place as u32);
        }
        let number = (index + 1).to_string();
        let (world, registry) = self.parts();
        for own in family {
            let Some(old) = world.get::<Thing>(own).map(|thing| (thing.id, thing.parent)) else {
                continue;
            };
            let parent = if own == pattern {
                list
            } else {
                known.get(&old.1).copied().unwrap_or(list)
            };
            let twin = world.spawn((Thing {
                id: known[&old.0],
                parent,
            },))?;
            for kind in registry.components().iter().filter(|kind| kind.name != "Thing") {
                if let Some(mut value) = (kind.pick)(world, own, &[]) {
                    written(&mut value, item, &number);
                    (kind.patch)(world, twin, &value)?;
                }
            }
            if let Some(mut signals) = world.get_mut::<Signals>(twin) {
                signals.due.clear();
                signals.begun = false;
            }
            if own == pattern {
                if let Some(mut place) = world.get_mut::<Place>(twin) {
                    place.position.x = index as f32;
                }
                if let Some(mut name) = world.get_mut::<Name>(twin) {
                    name.text = format!("{} {number}", name.text);
                }
            }
        }
        Ok(())
    }
}

use crate::scene;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use thrust_core::math::Vec3;
use thrust_core::{EventLog, Result};
use thrust_ecs::World;
use thrust_play::Thing;
use thrust_play::blocks::is_numbered_copy;
use thrust_play::copies::{Prefabs, id_of, repoint};
use thrust_reflect::Registry;

pub struct Maker {
    prefabs: Prefabs,
}

impl Maker {
    pub fn new(root: &Path) -> Self {
        Self {
            prefabs: Prefabs::new(root),
        }
    }

    pub fn forget(&mut self) {
        self.prefabs.forget();
    }

    pub fn make(&mut self, world: &mut World, registry: &Registry, due: &[(String, Vec3)]) -> Result<()> {
        let all = world.entities();
        let ids = all.filter_map(|entity| world.get::<Thing>(entity).map(|thing| thing.id));
        let mut last = ids.filter(|id| !is_numbered_copy(*id)).max().unwrap_or(0);
        for (name, place) in due {
            let Some(things) = self.prefabs.get(name) else {
                if let Some(mut log) = world.resource_mut::<EventLog>() {
                    log.push("make.missing", format!("there is no prefab `{name}`"));
                }
                continue;
            };
            let things = fresh(&things, &mut last, *place);
            scene::add(world, registry, &things)?;
        }
        Ok(())
    }
}

fn fresh(things: &[Value], last: &mut u32, place: Vec3) -> Vec<Value> {
    let mut ids = HashMap::new();
    for thing in things {
        *last += 1;
        ids.insert(id_of(thing), *last);
    }
    let renamed = things.iter().map(|thing| {
        let mut parts = thing["parts"].as_object().cloned().unwrap_or_default();
        repoint(&mut parts, &|id| ids.get(&id).copied());
        let parent = thing["parent"].as_u64().unwrap_or(0) as u32;
        if parent == 0 {
            let own = parts.entry("Place").or_insert_with(|| json!({}));
            own["position"] = json!(place.to_array());
        }
        let parent = ids.get(&parent).copied().unwrap_or(0);
        json!({ "id": ids.get(&id_of(thing)), "parent": parent, "parts": parts })
    });
    renamed.collect()
}

use crate::scene;
use crate::screen::Screen;
use serde_json::{Value, json};
use thrust_core::math::Vec3;
use thrust_ecs::World;
use thrust_play::lua::slots::find_part;
use thrust_reflect::Registry;
use thrust_wire::{number, text};

const MOST: usize = 600;

struct Probe {
    id: u32,
    part: String,
    field: String,
}

#[derive(Default)]
pub struct Probes {
    list: Vec<Probe>,
    rows: Vec<Value>,
}

impl Probes {
    pub fn learn(&mut self, message: &Value) {
        let list = message.get("list").and_then(Value::as_array);
        let list = list.into_iter().flatten().map(|probe| Probe {
            id: number(probe, "id") as u32,
            part: text(probe, "part").to_owned(),
            field: text(probe, "field").to_owned(),
        });
        self.list = list.collect();
        self.rows.clear();
    }

    pub fn sample(&mut self, world: &World, registry: &Registry, step: u32) {
        if self.list.is_empty() || self.rows.len() >= MOST {
            return;
        }
        let read = |probe: &Probe| {
            let path = [probe.field.as_str()];
            if probe.id == 0 {
                return (registry.find_resource(&probe.part).ok()?.pick)(world, &path);
            }
            let entity = scene::find(world, probe.id)?;
            (find_part(registry, &probe.part).ok()?.pick)(world, entity, &path)
        };
        let values: Vec<_> = self.list.iter().map(read).collect();
        self.rows.push(json!([step, values]));
    }

    pub fn take(&mut self) -> Option<Value> {
        let rows = std::mem::take(&mut self.rows);
        (!rows.is_empty()).then(|| json!({ "say": "samples", "rows": rows }))
    }
}

pub fn drops(show: &Screen, world: &World, message: &Value) -> Value {
    let groups = message.get("groups").and_then(Value::as_array);
    let list = groups.into_iter().flatten().filter_map(|group| {
        let family = group.get("family").and_then(Value::as_array)?;
        let own: Vec<_> = family
            .iter()
            .filter_map(|id| scene::find(world, id.as_u64()? as u32))
            .collect();
        let mut span = [Vec3::INFINITY, Vec3::NEG_INFINITY];
        for outline in own.iter().filter_map(|entity| show.outline(*entity)) {
            for corner in 0..8 {
                let side = Vec3::from_array([1, 2, 4].map(|bit| f32::from(u8::from(corner & bit != 0))));
                let point = outline.low + (outline.high - outline.low) * side;
                let point = outline.matrix.transform_point3(point);
                span = [span[0].min(point), span[1].max(point)];
            }
        }
        if !span[0].is_finite() {
            let at = Vec3::from(thrust_wire::numbers::<3>(group.get("at"))?);
            span = [at; 2];
        }
        let [low, high] = span;
        let middle = (low + high) * 0.5;
        let from = Vec3::new(middle.x, high.y, middle.z);
        let below = |entity| !own.contains(&entity);
        let point = if crate::screen::is_flat(world) {
            let steps = (0..800).map(|step| Vec3::new(middle.x, low.y - step as f32 * 0.05, 1.0));
            let mut steps = steps.map(|from| show.pick(from, Vec3::NEG_Z, below));
            steps.find_map(|found| found)?.1
        } else {
            show.pick(from, Vec3::NEG_Y, below)?.1
        };
        Some(json!({ "id": group.get("id"), "by": point.y - low.y }))
    });
    json!({ "say": "dropped", "list": list.collect::<Vec<_>>() })
}

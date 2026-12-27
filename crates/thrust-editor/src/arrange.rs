use crate::document::Thing;
use crate::edits::place_in;
use crate::menu::{Item, Menu, item};
use crate::work::{Act, Work, triple};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Arc;
use thrust_core::math::{Affine3A, Quat, Vec3};

const LARGEST: f32 = 0.15;
const PLAIN: [&str; 2] = ["Name", "Place"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    Group,
    Ungroup,
    Line(usize),
    Even(usize),
    Alike,
    Children,
    Mixed,
}

pub const ORDERS: [(Order, &str); 11] = [
    (Order::Group, "arrange.group"),
    (Order::Ungroup, "arrange.ungroup"),
    (Order::Line(0), "arrange.line.x"),
    (Order::Line(1), "arrange.line.y"),
    (Order::Line(2), "arrange.line.z"),
    (Order::Even(0), "arrange.even.x"),
    (Order::Even(1), "arrange.even.y"),
    (Order::Even(2), "arrange.even.z"),
    (Order::Mixed, "arrange.mixed"),
    (Order::Alike, "arrange.alike"),
    (Order::Children, "arrange.children"),
];

pub fn menu(work: &Work, at: [f32; 2]) -> Menu {
    let count = work.chosen().len();
    let allowed = |order: Order| match order {
        Order::Line(axis) => count > 1 && !(work.flat && axis == 2),
        Order::Even(axis) => count > 2 && !(work.flat && axis == 2),
        _ => true,
    };
    let keys = |order: Order| match order {
        Order::Group if work.prefs.blender => "M",
        Order::Alike if work.prefs.blender => "Shift+G",
        _ => "",
    };
    let group = |range: std::ops::Range<usize>| -> Vec<Item> {
        let own = ORDERS[range].iter().filter(|(order, _)| allowed(*order));
        own.map(|(order, key)| item(work.t(key), keys(*order), Act::Arrange(*order)))
            .collect()
    };
    Menu::new(
        at,
        270.0,
        vec![group(0..2), group(2..5), group(5..9), group(9..11)],
    )
}

fn even(values: &[f32]) -> Vec<f32> {
    let mut order: Vec<_> = (0..values.len()).collect();
    order.sort_by(|a, b| values[*a].total_cmp(&values[*b]));
    let (Some(first), Some(last)) = (order.first(), order.last()) else {
        return Vec::new();
    };
    let (low, high) = (values[*first], values[*last]);
    let step = (high - low) / (values.len().max(2) - 1) as f32;
    let mut result = values.to_vec();
    for (index, place) in order.into_iter().enumerate() {
        result[place] = low + step * index as f32;
    }
    result
}

fn chance(seed: u64) -> f32 {
    let mut value = seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 29;
    (value % 10_000) as f32 / 10_000.0
}

fn kind(thing: &Thing) -> Option<Value> {
    let parts: Vec<_> = thing
        .parts
        .keys()
        .filter(|name| !PLAIN.contains(&name.as_str()))
        .collect();
    let field = |part: &str, name: &str| thing.parts.get(part)?.get(name).cloned();
    let look = (field("Look", "shape"), field("Sprite", "figure"));
    (!parts.is_empty()).then(|| json!([parts, look.0, look.1]))
}

impl Work {
    pub fn arrange(&mut self, order: Order) {
        match order {
            Order::Group => self.group(),
            Order::Ungroup => self.ungroup(),
            Order::Alike => {
                let find = |id: u32| self.document.state.find(id).and_then(|thing| kind(thing));
                let wanted = find(self.selection);
                let things = self.document.state.things.iter();
                let same = things.filter(|thing| wanted.is_some() && kind(thing) == wanted);
                let others = same.map(|thing| thing.id).filter(|id| *id != self.selection);
                let all = std::iter::once(self.selection).chain(others).collect();
                self.choose(all);
            }
            Order::Children => {
                let chosen = self.chosen();
                let things = self.document.state.things.iter();
                let inside = things.filter(|thing| chosen.contains(&thing.parent));
                let inside: Vec<_> = inside.map(|thing| thing.id).collect();
                if !inside.is_empty() {
                    self.choose(inside);
                }
            }
            Order::Line(_) | Order::Even(_) | Order::Mixed => self.settle_places(order),
        }
    }

    fn settle_places(&mut self, order: Order) {
        let (ids, seed) = (self.placed_tops(), self.document.changes);
        let globals: Vec<_> = ids.iter().map(|id| self.still(*id)).collect();
        let centers: Vec<_> = globals
            .iter()
            .map(|global| Vec3::from(global.translation))
            .collect();
        let anchor = Vec3::from(self.still(self.selection).translation);
        let steps = match order {
            Order::Even(axis) => even(&centers.iter().map(|center| center[axis]).collect::<Vec<_>>()),
            _ => Vec::new(),
        };
        let up = if self.flat { Vec3::Z } else { Vec3::Y };
        let places = ids.iter().enumerate().map(|(index, id)| {
            let (mut center, mut turned) = (centers[index], globals[index]);
            turned.translation = Vec3::ZERO.into();
            match order {
                Order::Line(axis) => center[axis] = anchor[axis],
                Order::Even(axis) => center[axis] = steps[index],
                _ => {
                    let seed = seed.wrapping_mul(977).wrapping_add(u64::from(*id) * 2);
                    let angle = chance(seed) * std::f32::consts::TAU;
                    let size = 1.0 + (chance(seed + 1) * 2.0 - 1.0) * LARGEST;
                    turned = Affine3A::from_scale_rotation_translation(
                        Vec3::splat(size),
                        Quat::from_axis_angle(up, angle),
                        Vec3::ZERO,
                    ) * turned;
                }
            }
            let parent = self.document.state.find(*id).map_or(0, |thing| thing.parent);
            let global = Affine3A::from_translation(center) * turned;
            (*id, place_in(&self.still(parent), &global))
        });
        let places: Vec<_> = places.collect();
        if !places.is_empty() {
            self.set_places(places, "");
        }
    }

    fn placed_tops(&self) -> Vec<u32> {
        let tops = self.tops().into_iter();
        tops.filter(|id| self.has_part(*id, "Place")).collect()
    }

    fn group(&mut self) {
        let ids = self.placed_tops();
        if ids.is_empty() {
            return;
        }
        let globals: Vec<_> = ids.iter().map(|id| self.still(*id)).collect();
        let sum: Vec3 = globals.iter().map(|global| Vec3::from(global.translation)).sum();
        let middle = Affine3A::from_translation(sum / ids.len() as f32);
        let parents: HashSet<_> = ids
            .iter()
            .map(|id| self.document.state.find(*id).map_or(0, |thing| thing.parent))
            .collect();
        let parent = match parents.len() {
            1 => parents.into_iter().next().unwrap_or(0),
            _ => 0,
        };
        let place = place_in(&self.still(parent), &middle);
        let place = crate::edits::merged(self.blank("Place"), &place);
        let id = self.document.fresh_id();
        let name = self.free_name(self.t("arrange.name"), &mut crate::edits::Names::default());
        let own: Vec<_> = globals.iter().map(|global| place_in(&middle, global)).collect();
        self.edit("", |state| {
            let parts = json!({ "Name": { "text": name }, "Place": place });
            let parts = parts.as_object().cloned().unwrap_or_default();
            state.things.push(Arc::new(Thing {
                id,
                parent,
                parts,
                link: None,
                order: Vec::new(),
            }));
            for (child, place) in ids.into_iter().zip(own) {
                state.change(child, |thing| {
                    thing.parent = id;
                    thing.parts.insert("Place".into(), place);
                });
            }
        });
        self.select(id);
    }

    fn ungroup(&mut self) {
        let chosen = self.tops();
        let above = |id: u32| self.document.state.find(id).map_or(0, |thing| thing.parent);
        let things = self.document.state.things.iter();
        let inside = things.filter(|thing| chosen.contains(&thing.parent));
        let moved: Vec<_> = inside
            .map(|thing| {
                let parent = above(thing.parent);
                let placed = thing.parts.contains_key("Place");
                let place = placed.then(|| place_in(&self.still(parent), &self.still(thing.id)));
                (thing.id, thing.parent, parent, place)
            })
            .collect();
        if moved.is_empty() {
            return;
        }
        let mut emptied: HashSet<_> = moved.iter().map(|(_, group, ..)| *group).collect();
        emptied.retain(|id| {
            let thing = self.document.state.find(*id);
            thing.is_some_and(|thing| thing.parts.keys().all(|name| PLAIN.contains(&name.as_str())))
        });
        let free: Vec<_> = moved.iter().map(|(id, ..)| *id).collect();
        self.edit("", |state| {
            for (id, _, parent, place) in moved {
                state.change(id, |thing| {
                    thing.parent = parent;
                    if let Some(place) = place {
                        thing.parts.insert("Place".into(), place);
                    }
                });
            }
            state.things.retain(|thing| !emptied.contains(&thing.id));
        });
        self.choose(free);
    }

    pub fn clear_place(&mut self, field: &str, value: f32) {
        let mut ids = self.chosen();
        ids.retain(|id| self.has_part(*id, "Place"));
        self.set_fields(&ids, "Place", field, &triple(Vec3::splat(value)), "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_steps_keep_the_ends_and_the_order() {
        assert_eq!(even(&[4.0, 0.0, 1.0]), [4.0, 0.0, 2.0]);
        assert!(even(&[]).is_empty());
    }

    #[test]
    fn chance_stays_in_range_and_differs() {
        let values: Vec<_> = (0..50).map(chance).collect();
        assert!(values.iter().all(|value| (0.0..1.0).contains(value)));
        assert!(values.windows(2).all(|pair| pair[0] != pair[1]));
    }
}

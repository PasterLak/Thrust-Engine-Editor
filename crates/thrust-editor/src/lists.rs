use crate::document::Thing;
use crate::work::Work;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use thrust_core::math::{Affine3A, Vec2};
use thrust_play::{Dock, Flow, Laid, Rows, Side, Slot, lay, size_of_words};

pub const KINDS: [&str; 3] = ["list", "grid", "corner"];
const SIDES: [(&str, Side); 9] = [
    ("TopLeft", Side::TopLeft),
    ("Top", Side::Top),
    ("TopRight", Side::TopRight),
    ("Left", Side::Left),
    ("Center", Side::Center),
    ("Right", Side::Right),
    ("BottomLeft", Side::BottomLeft),
    ("Bottom", Side::Bottom),
    ("BottomRight", Side::BottomRight),
];

fn number(part: &Value, name: &str) -> f32 {
    part.get(name).and_then(Value::as_f64).unwrap_or(0.0) as f32
}

fn flag(part: &Value, name: &str) -> bool {
    part.get(name).and_then(Value::as_bool).unwrap_or(false)
}

fn count(part: &Value, name: &str) -> u32 {
    let found = part.get(name).and_then(Value::as_u64).unwrap_or(0);
    u32::try_from(found).unwrap_or(u32::MAX)
}

fn dock(part: &Value) -> Dock {
    let side = thrust_wire::text(part, "side");
    let found = SIDES.iter().find(|(name, _)| *name == side);
    Dock {
        side: found.map_or(Side::TopLeft, |(_, side)| *side),
        aside: number(part, "aside"),
        rise: number(part, "rise"),
        wide: flag(part, "wide"),
        tall: flag(part, "tall"),
    }
}

fn rows(part: &Value) -> Rows {
    Rows {
        flow: match thrust_wire::text(part, "flow") {
            "Row" => Flow::Row,
            "Grid" => Flow::Grid,
            _ => Flow::Column,
        },
        cells: count(part, "cells"),
        space: number(part, "space"),
        pad: number(part, "pad"),
        fits: flag(part, "fits"),
        stretch: flag(part, "stretch"),
        shown: count(part, "shown"),
        first: count(part, "first"),
        pulls: false,
    }
}

pub fn align(text: &Value) -> f32 {
    match thrust_wire::text(text, "align") {
        "Left" => -1.0,
        "Right" => 1.0,
        _ => 0.0,
    }
}

fn tidy(value: f32) -> f64 {
    (f64::from(value) * 1000.0).round() / 1000.0
}

impl Work {
    pub fn plan(&mut self, half: Vec2) -> HashMap<u32, Laid> {
        let still = !self.running && self.reel.posed.is_empty() && !self.reel.going;
        let key = (self.document.edition, (half.x * 100.0) as u32);
        if let Some((known, laid)) = &self.planned
            && still
            && *known == key
        {
            return laid.clone();
        }
        let laid = self.arranged(half);
        self.planned = still.then(|| (key, laid.clone()));
        laid
    }

    fn arranged(&self, half: Vec2) -> HashMap<u32, Laid> {
        let things = &self.document.state.things;
        let is_laid = |thing: &Arc<Thing>| {
            ["Dock", "Rows"]
                .iter()
                .any(|name| thing.parts.contains_key(*name))
        };
        if !things.iter().any(is_laid) {
            return HashMap::new();
        }
        let index: HashMap<_, _> = things
            .iter()
            .enumerate()
            .map(|(index, thing)| (thing.id, index))
            .collect();
        let slots = things.iter().map(|thing| {
            let part = |name| self.part(thing.id, name);
            let (sprite, text) = (part("Sprite"), part("Text"));
            let place = part("Place").map_or(Affine3A::IDENTITY, |place| {
                let [at, turn, scale] = ["position", "rotation", "scale"].map(|name| {
                    let usual = if name == "scale" { [1.0; 3] } else { [0.0; 3] };
                    thrust_wire::numbers::<3>(place.get(name)).unwrap_or(usual).into()
                });
                crate::view::matrix(at, turn, scale)
            });
            let words = text.as_ref().map_or(Vec2::ZERO, |text| {
                size_of_words(thrust_wire::text(text, "words"), number(text, "size"))
            });
            let look = sprite.as_ref().or(text.as_ref());
            Slot {
                id: thing.id,
                parent: index.get(&thing.parent).copied(),
                place,
                drawn: sprite.is_some(),
                words,
                align: text.as_ref().map_or(0.0, align),
                fixed: look.map(|look| flag(look, "on_screen")),
                hidden: look.is_some_and(|look| flag(look, "hidden")),
                dock: part("Dock").as_ref().map(dock),
                rows: part("Rows").as_ref().map(rows),
            }
        });
        let laid = lay(&slots.collect::<Vec<_>>(), half);
        things.iter().map(|thing| thing.id).zip(laid).collect()
    }

    pub fn list_around(&self, id: u32) -> Option<u32> {
        let parent = self.document.state.find(id)?.parent;
        self.has_part(parent, "Rows").then_some(parent)
    }

    pub fn order_list(&mut self, list: u32, ids: &[u32], merge: &'static str) {
        let ids = ids.to_vec();
        self.edit(merge, |state| {
            let place = |id: &u32| state.things.iter().position(|thing| thing.id == *id);
            let mut places: Vec<_> = ids.iter().filter_map(place).collect();
            let sorted: Vec<_> = places.iter().map(|place| state.things[*place].clone()).collect();
            places.sort_unstable();
            for (place, thing) in places.into_iter().zip(sorted) {
                state.things[place] = thing;
            }
            for (index, id) in ids.iter().enumerate() {
                state.change(*id, |thing| {
                    if thing.parent == list
                        && let Some(place) = thing.parts.get_mut("Place")
                    {
                        let depth = place["position"][2].as_f64().unwrap_or(0.0);
                        place["position"] = json!([index, 0.0, depth]);
                    }
                });
            }
        });
    }

    pub fn slip(&mut self, id: u32, list: u32, to: Vec2) {
        let key = |id: u32| match self.laid.get(&id) {
            Some(Laid::At(own, shrink)) => {
                let text = self.part(id, "Text").filter(|_| !self.has_part(id, "Sprite"));
                let away = text.map_or(0.0, |text| {
                    let words = thrust_wire::text(&text, "words");
                    align(&text) * size_of_words(words, number(&text, "size")).x * 0.5
                });
                Some(own.translation.truncate() - Vec2::X * away * *shrink)
            }
            _ => None,
        };
        let things = &self.document.state.things;
        let inside = things.iter().filter(|thing| thing.parent == list);
        let mut spots: Vec<_> = inside
            .filter_map(|thing| Some((thing.id, key(thing.id)?)))
            .collect();
        spots.sort_by(|(_, one), (_, two)| (one.x - one.y * 1000.0).total_cmp(&(two.x - two.y * 1000.0)));
        let own = spots.iter().position(|(spot, _)| *spot == id);
        let near = spots.iter().enumerate();
        let near = near.min_by(|(_, (_, one)), (_, (_, two))| one.distance(to).total_cmp(&two.distance(to)));
        let (Some(own), Some((near, _))) = (own, near) else {
            return;
        };
        if own != near {
            let mut ids: Vec<_> = spots.into_iter().map(|(id, _)| id).collect();
            let moved = ids.remove(own);
            ids.insert(near, moved);
            self.order_list(list, &ids, "haul");
        }
    }

    pub fn dock_at(&mut self, id: u32, to: Vec2, size: Vec2, half: Vec2, step: f32) {
        let third = |at: f32, half: f32| {
            if at < -half / 3.0 {
                0
            } else if at > half / 3.0 {
                2
            } else {
                1
            }
        };
        let (column, line) = (third(to.x, half.x), 2 - third(to.y, half.y));
        let side = SIDES[line * 3 + column].0;
        let gap =
            |at: f32, half: f32, size: f32| (((half - size * 0.5 - at.abs()) * step).round() / step).max(0.0);
        let Some(mut part) = self.part(id, "Dock") else {
            return;
        };
        part["side"] = side.into();
        if column != 1 {
            part["aside"] = tidy(gap(to.x, half.x, size.x)).into();
        }
        if line != 1 {
            part["rise"] = tidy(gap(to.y, half.y, size.y)).into();
        }
        if self.part(id, "Dock").as_ref() != Some(&part) {
            self.edit("haul", |state| {
                state.change(id, |thing| {
                    thing.parts.insert("Dock".into(), part);
                });
            });
        }
    }

    pub fn list_pieces(&mut self, kind: &str, id: u32, name: &str) -> Vec<Thing> {
        let mut parts = Map::new();
        let mut dock = self.blank("Dock");
        if kind == "corner" {
            dock["side"] = "TopRight".into();
            parts.insert("Dock".into(), dock);
            parts.insert("Text".into(), self.label("100", 0.7, crate::gui::LAYER));
            return vec![self.piece(id, 0, name, [0.0, 0.0], [1.0, 1.0], parts)];
        }
        let grid = kind == "grid";
        let mut rows = self.blank("Rows");
        rows["flow"] = if grid { "Grid" } else { "Column" }.into();
        rows["shown"] = if grid { 3 } else { 0 }.into();
        dock["side"] = if grid { "Right" } else { "Center" }.into();
        parts.insert("Sprite".into(), self.sheet(crate::gui::DARK, crate::gui::LAYER));
        parts.insert("Rows".into(), rows);
        parts.insert("Dock".into(), dock);
        let mut things = vec![self.piece(id, 0, name, [0.0, 0.0], [4.0, 4.0], parts)];
        let word = self.word("add", if grid { "cell" } else { "button" });
        let mut names = crate::edits::Names::default();
        for index in 0..if grid { 12 } else { 3 } {
            let own = self.document.fresh_id();
            let title = self.free_name(&word, &mut names);
            let (size, words) = if grid {
                ([1.1, 1.1], (index + 1).to_string())
            } else {
                ([4.0, 1.0], format!("{word} {}", index + 1))
            };
            let parts = self.button(&words, crate::gui::LAYER + 1);
            things.push(self.piece(own, id, &title, [f64::from(index), 0.0], size, parts));
        }
        things
    }
}

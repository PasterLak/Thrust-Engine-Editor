use super::spot;
use crate::gui::KINDS;
use crate::menu::{Item, Menu, item};
use crate::work::{Act, Work};
use serde_json::{Value, json};
use thrust_core::math::Vec2;
use thrust_play::SCREEN;
use thrust_ui::Rect;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Craft {
    Toggle,
    Screen(usize),
    Line(Edge),
    Front,
    Back,
    Words,
    Stick,
    Free,
}

pub const EDGES: [(Edge, &str); 6] = [
    (Edge::Left, "board.left"),
    (Edge::Center, "board.center"),
    (Edge::Right, "board.right"),
    (Edge::Top, "board.top"),
    (Edge::Middle, "board.middle"),
    (Edge::Bottom, "board.bottom"),
];

fn lined(place: Rect, area: Rect, edge: Edge) -> [f32; 2] {
    let [x, y] = place.center();
    let [across, down] = area.center();
    match edge {
        Edge::Left => [area.x + place.w * 0.5, y],
        Edge::Center => [across, y],
        Edge::Right => [area.right() - place.w * 0.5, y],
        Edge::Top => [x, area.y + place.h * 0.5],
        Edge::Middle => [x, down],
        Edge::Bottom => [x, area.bottom() - place.h * 0.5],
    }
}

fn layer(part: &Value) -> i64 {
    part.get("layer").and_then(Value::as_i64).unwrap_or(0)
}

impl Work {
    pub fn craft(&mut self, craft: Craft) {
        if craft == Craft::Toggle {
            if self.board.take().is_some() {
                self.through_game = self.running;
            } else {
                self.stop();
                self.open_board();
            }
            return;
        }
        if let (Craft::Screen(screen), Some(board)) = (craft, &mut self.board) {
            board.screen = screen;
            return;
        }
        let Some(rect) = self.board.as_ref().map(|board| board.rect) else {
            return;
        };
        match craft {
            Craft::Line(edge) => self.line_up(edge, rect),
            Craft::Front => self.shift_layers(true),
            Craft::Back => self.shift_layers(false),
            Craft::Words => {
                let own = self.selection;
                if let Some(board) = self.board.as_mut() {
                    board.begin = Some(own);
                }
            }
            Craft::Stick => self.stick(rect),
            Craft::Free => self.unstick(rect),
            Craft::Toggle | Craft::Screen(_) => {}
        }
    }

    fn held_pieces(&self, rect: Rect) -> Vec<(u32, Rect)> {
        let tops = self.tops().into_iter();
        tops.filter(|id| self.is_piece(*id))
            .filter_map(|id| Some((id, self.piece_box(id, rect)?)))
            .collect()
    }

    fn line_up(&mut self, edge: Edge, rect: Rect) {
        let held = self.held_pieces(rect);
        let area = if held.len() > 1 {
            super::around(held.iter().map(|(_, place)| *place)).unwrap_or(rect)
        } else {
            rect
        };
        for (id, place) in held {
            let to = spot(rect, lined(place, area, edge));
            self.haul(id, to, rect, 100.0, "line");
        }
    }

    fn shift_layers(&mut self, front: bool) {
        let family = self.document.state.families(&self.chosen());
        let layers = |inside: bool| {
            let things = self.document.state.things.iter();
            let things = things.filter(|thing| family.contains(&thing.id) == inside);
            let parts = things.flat_map(|thing| ["Sprite", "Text"].map(|name| thing.parts.get(name)));
            parts.flatten().map(layer).collect::<Vec<_>>()
        };
        let (own, others) = (layers(true), layers(false));
        let by = if front {
            others
                .iter()
                .max()
                .zip(own.iter().min())
                .map(|(most, own)| most + 1 - own)
        } else {
            others
                .iter()
                .min()
                .zip(own.iter().max())
                .map(|(least, own)| least - 1 - own)
        };
        let Some(by) = by.filter(|by| (*by > 0) == front) else {
            return;
        };
        let family = self.document.state.families(&self.chosen());
        self.edit("", |state| {
            for id in family {
                state.change(id, |thing| {
                    for name in ["Sprite", "Text"] {
                        if let Some(part) = thing.parts.get_mut(name) {
                            part["layer"] = (layer(part) + by).into();
                        }
                    }
                });
            }
        });
    }

    fn stick(&mut self, rect: Rect) {
        let unit = rect.w.min(rect.h).max(1.0) / SCREEN;
        let half = Vec2::new(rect.w, rect.h) * 0.5 / unit;
        for (id, place) in self.held_pieces(rect) {
            if self.has_part(id, "Dock") || self.list_around(id).is_some() {
                continue;
            }
            let blank = self.blank("Dock");
            self.edit("stick", |state| {
                state.change(id, |thing| {
                    thing.parts.insert("Dock".into(), blank);
                });
            });
            let size = Vec2::new(place.w, place.h) / unit;
            self.dock_at(id, spot(rect, place.center()), size, half, 10.0);
        }
    }

    fn unstick(&mut self, rect: Rect) {
        for (id, place) in self.held_pieces(rect) {
            if !self.has_part(id, "Dock") {
                continue;
            }
            self.edit("stick", |state| {
                state.change(id, |thing| {
                    thing.parts.remove("Dock");
                    if let Some(place) = thing.parts.get_mut("Place") {
                        let depth = place["position"][2].clone();
                        place["position"] = json!([0.0, 0.0, depth]);
                    }
                });
            });
            self.haul(id, spot(rect, place.center()), rect, 100.0, "stick");
        }
    }
}

pub fn menu(work: &Work, at: [f32; 2]) -> Menu {
    let own = |key: &'static str, keys: &'static str, act: Act| item(work.t(key), keys, act);
    let craft = |key: &'static str, craft: Craft| own(key, "", Act::Board(craft));
    let id = work.selection;
    let mut groups: Vec<Vec<Item>> = Vec::new();
    if work.selected().is_none() {
        let add = |kind: &'static str| item(work.word("add", kind), "", Act::Add(kind));
        groups.push(KINDS.map(add).into());
        groups.push(crate::lists::KINDS.map(add).into());
        if work.has_copies() {
            groups.push(vec![own("act.paste", "Ctrl+V", Act::Paste)]);
        }
        groups.push(vec![craft("board.close", Craft::Toggle)]);
        return Menu::new(at, 230.0, groups);
    }
    let mut first = Vec::new();
    if work.has_part(id, "Text") {
        first.push(craft("board.words", Craft::Words));
    }
    first.push(own("act.wire", "", Act::Wire));
    first.push(own("act.rename", "F2", Act::Rename));
    groups.push(first);
    let mut place: Vec<_> = EDGES
        .iter()
        .filter(|(edge, _)| matches!(edge, Edge::Center | Edge::Middle))
        .map(|(edge, key)| craft(key, Craft::Line(*edge)))
        .collect();
    place.push(craft("board.front", Craft::Front));
    place.push(craft("board.back", Craft::Back));
    if work.has_part(id, "Dock") {
        place.push(craft("board.free", Craft::Free));
    } else if work.list_around(id).is_none() {
        place.push(craft("board.stick", Craft::Stick));
    }
    groups.push(place);
    let mut last = vec![
        own("act.duplicate", "Ctrl+D", Act::Duplicate),
        own("act.copy", "Ctrl+C", Act::Copy),
    ];
    if work.has_copies() {
        last.push(own("act.paste", "Ctrl+V", Act::Paste));
    }
    last.push(own("act.prefab", "", Act::SavePrefab));
    groups.push(last);
    groups.push(vec![own("act.delete", "Delete", Act::Delete)]);
    Menu::new(at, 290.0, groups)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_line_up_with_the_sides_of_the_area() {
        let (place, area) = (
            Rect::new(30.0, 40.0, 20.0, 10.0),
            Rect::new(0.0, 0.0, 200.0, 100.0),
        );
        let at = |edge| lined(place, area, edge);
        assert_eq!(at(Edge::Left), [10.0, 45.0]);
        assert_eq!(at(Edge::Right), [190.0, 45.0]);
        assert_eq!(at(Edge::Center), [100.0, 45.0]);
        assert_eq!(at(Edge::Bottom), [40.0, 95.0]);
    }
}

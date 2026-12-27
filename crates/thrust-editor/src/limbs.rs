use crate::document::Thing;
use crate::library::Cargo;
use crate::work::Work;
use serde_json::Value;
use thrust_ui::{Icon, Rect, Theme, Ui, id, with_alpha};

pub const FOLDED: f32 = 34.0;

#[derive(Clone, PartialEq, Debug)]
pub enum Limb {
    Fold(String),
    FoldAll(bool),
    Copy(String),
    Paste,
    Shift(String, bool),
}

pub fn sort<T>(items: &mut [T], order: &[String], name: impl Fn(&T) -> &str) {
    items.sort_by_key(|item| {
        let own = name(item);
        order.iter().position(|known| known == own).unwrap_or(usize::MAX)
    });
}

pub fn arrow(ui: &mut Ui, work: &Work, head: &mut Rect, part: &str) -> bool {
    let place = head.take_left(16.0);
    let held = ui.touch(id(("part-fold", part)), place);
    let icon = if work.is_folded(part) {
        Icon::Right
    } else {
        Icon::Down
    };
    let ink = if held.over { Theme::text() } else { Theme::faint() };
    ui.icon(icon, [place.x + 6.0, place.center()[1]], 9.0, ink);
    ui.tooltip(held, place, work.t("limb.fold"));
    held.clicked
}

pub fn landing(ui: &mut Ui, work: &mut Work, rest: Rect, tops: &[(String, f32)], end: f32) {
    let Some((Cargo::Limb(from, part), _)) = &work.cargo else {
        return;
    };
    if *from != work.selection || !ui.over(rest) {
        return;
    }
    let part = part.clone();
    let y = ui.pointer.at[1];
    let mut lines: Vec<f32> = tops.iter().map(|(_, top)| *top).collect();
    lines.push(end);
    let near = |line: &f32| (line - y).abs();
    let Some((index, line)) = lines
        .iter()
        .enumerate()
        .min_by(|a, b| near(a.1).total_cmp(&near(b.1)))
    else {
        return;
    };
    let bar = Rect::new(rest.x, line - 2.0, rest.w - 6.0, 3.0);
    ui.draw.fill(bar, 1.5, Theme::accent());
    work.aimed = true;
    if ui.pointer.down {
        return;
    }
    work.cargo = None;
    let before = tops.get(index).map(|(name, _)| name.clone());
    if before.as_ref() != Some(&part) {
        let names = tops.iter().map(|(name, _)| name.clone()).collect();
        work.put_part(&part, before.as_deref(), names);
    }
}

pub fn shade(ui: &mut Ui, work: &Work, part: &str, head: Rect) {
    let own = matches!(&work.cargo, Some((Cargo::Limb(_, own), _)) if own == part);
    if own {
        ui.draw.fill(head, Theme::RADIUS, with_alpha(Theme::accent(), 40));
    }
}

impl Work {
    pub fn is_folded(&self, part: &str) -> bool {
        self.prefs.folded.iter().any(|known| known == part)
    }

    pub fn part_order(&self) -> &[String] {
        self.selected().map_or(&[], |thing| &thing.order)
    }

    fn part_names(&self) -> Vec<String> {
        let Some(thing) = self.selected() else {
            return Vec::new();
        };
        let kinds = self.catalogue.get("parts").and_then(Value::as_array);
        let kinds = kinds
            .into_iter()
            .flatten()
            .filter_map(|kind| kind.get("name")?.as_str());
        let mut names: Vec<_> = kinds
            .filter(|name| *name != "Name" && thing.parts.contains_key(*name))
            .map(str::to_owned)
            .collect();
        sort(&mut names, &thing.order, |name| name);
        names
    }

    fn put_part(&mut self, part: &str, before: Option<&str>, mut names: Vec<String>) {
        names.retain(|name| name != part);
        let place = before.and_then(|before| names.iter().position(|name| name == before));
        names.insert(place.unwrap_or(names.len()), part.to_owned());
        let ids = self.chosen();
        self.edit("", |state| {
            for id in ids {
                state.change(id, |thing| thing.order.clone_from(&names));
            }
        });
    }

    pub fn move_limb(&mut self, from: u32, part: &str, to: u32, copy: bool) {
        let Some(value) = self
            .document
            .state
            .find(from)
            .and_then(|thing| thing.parts.get(part))
        else {
            return;
        };
        if from == to {
            return;
        }
        let value = value.clone();
        let copy = copy || part == "Place";
        self.edit("", |state| {
            state.change(to, |thing| give(thing, part, value));
            if !copy {
                state.change(from, |thing| {
                    thing.parts.remove(part);
                });
            }
        });
        self.select(to);
        self.added = Some(part.to_owned());
    }

    pub fn limb(&mut self, limb: Limb) {
        match limb {
            Limb::Fold(part) => {
                if self.is_folded(&part) {
                    self.prefs.folded.retain(|known| *known != part);
                } else {
                    self.prefs.folded.push(part);
                }
            }
            Limb::FoldAll(false) => self.prefs.folded.clear(),
            Limb::FoldAll(true) => {
                for part in self.part_names() {
                    if !self.is_folded(&part) {
                        self.prefs.folded.push(part);
                    }
                }
            }
            Limb::Copy(part) => {
                let value = self.selected().and_then(|thing| thing.parts.get(&part)).cloned();
                self.limb = value.map(|value| (part, value));
            }
            Limb::Paste => {
                if let Some((part, value)) = self.limb.clone() {
                    let ids = self.chosen();
                    self.edit("", |state| {
                        for id in ids {
                            state.change(id, |thing| give(thing, &part, value.clone()));
                        }
                    });
                    self.added = Some(part);
                }
            }
            Limb::Shift(part, up) => {
                let names = self.part_names();
                let Some(at) = names.iter().position(|name| *name == part) else {
                    return;
                };
                let before = if up {
                    names.get(at.saturating_sub(1)).cloned()
                } else {
                    names.get(at + 2).cloned()
                };
                self.put_part(&part, before.as_deref(), names);
            }
        }
    }
}

fn give(thing: &mut Thing, part: &str, value: Value) {
    thing.parts.insert(part.to_owned(), value);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_parts_come_first_and_new_ones_keep_their_order() {
        let mut names = ["Place", "Look", "Body", "Spin"];
        sort(&mut names, &["Body".into(), "Place".into()], |name| name);
        assert_eq!(names, ["Body", "Place", "Look", "Spin"]);
    }
}

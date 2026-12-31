use crate::work::Work;
use serde_json::{Value, json};
use thrust_core::math::Vec2;
use thrust_play::{Laid, SCREEN, anchored};
use thrust_ui::{Rect, Theme, Ui};

const USUAL: f32 = SCREEN * 8.0 / 9.0;

fn number(value: &Value, name: &str) -> f32 {
    value.get(name).and_then(Value::as_f64).unwrap_or(0.0) as f32
}

fn is_fixed(part: Option<&Value>) -> bool {
    let flag = |name| part.and_then(|part| part.get(name)?.as_bool()).unwrap_or(false);
    flag("on_screen") && !flag("hidden")
}

fn released(x: f32, half: f32) -> f32 {
    let own = x - (half - USUAL) * x.signum();
    if own * x > 0.0 && own.abs() >= USUAL / 3.0 {
        own
    } else {
        x
    }
}

impl Work {
    pub fn is_piece(&self, id: u32) -> bool {
        let fixed = |part: &&str| is_fixed(self.part(id, part).as_ref());
        ["Sprite", "Text"].iter().any(fixed) && self.around(id, "WorldPanel").is_none()
    }

    pub fn menu_of(&self, id: u32) -> Option<u32> {
        self.around(id, "Menu")
    }

    pub fn around(&self, id: u32, part: &str) -> Option<u32> {
        let mut own = id;
        for _ in 0..64 {
            if self.part(own, part).is_some() {
                return Some(own);
            }
            own = self.document.state.find(own)?.parent;
        }
        None
    }

    fn lean(&self, id: u32) -> f32 {
        self.part(id, "Text").as_ref().map_or(0.0, crate::lists::align) * 0.5
    }

    pub fn piece_box(&self, id: u32, rect: Rect) -> Option<Rect> {
        let laid = self.laid.get(&id);
        let (place, shrink, free) = match laid {
            Some(Laid::Out) => return None,
            Some(Laid::At(own, shrink)) => (*own, *shrink, false),
            _ => (self.global(id), 1.0, true),
        };
        let (scale, _, at) = place.to_scale_rotation_translation();
        let mut size = Vec2::ZERO;
        let is_drawn = is_fixed(self.part(id, "Sprite").as_ref());
        if is_drawn {
            size = scale.truncate().abs();
        }
        if let Some(text) = self.part(id, "Text").filter(|text| is_fixed(Some(text))) {
            let words = text.get("words").and_then(Value::as_str).unwrap_or_default();
            let own = number(&text, "size");
            let longest = words.lines().map(|line| line.chars().count()).max().unwrap_or(0);
            let lines = words.lines().count().max(1);
            let letters = Vec2::new(longest as f32 * 0.52, lines as f32 * 1.2) * own * shrink;
            size = size.max(letters);
        }
        if size == Vec2::ZERO {
            return None;
        }
        let unit = rect.w.min(rect.h).max(1.0) / SCREEN;
        let away = if is_drawn { 0.0 } else { size.x * self.lean(id) };
        let size = (size * unit).max(Vec2::splat(12.0));
        let middle = Vec2::from(rect.center());
        let x = if free {
            anchored(at.x, rect.w * 0.5 / unit)
        } else {
            at.x
        };
        let center = middle + Vec2::new(x - away, -at.y) * unit;
        Some(Rect::new(
            center.x - size.x * 0.5,
            center.y - size.y * 0.5,
            size.x,
            size.y,
        ))
    }

    pub fn seen_pieces(&self, rect: Rect) -> Vec<(u32, Rect)> {
        let open = self.menu_of(self.selection);
        let things = self.document.state.things.iter();
        things
            .filter(|thing| self.is_piece(thing.id))
            .filter(|thing| {
                let menu = self.menu_of(thing.id);
                menu.is_none() || menu == open
            })
            .filter_map(|thing| Some((thing.id, self.piece_box(thing.id, rect)?)))
            .collect()
    }

    pub fn piece_at(&self, at: [f32; 2], rect: Rect) -> Option<(u32, Rect)> {
        let layer = |id| {
            let of = |part| {
                self.part(id, part)
                    .map_or(f32::MIN, |part| number(&part, "layer"))
            };
            of("Sprite").max(of("Text"))
        };
        self.seen_pieces(rect)
            .into_iter()
            .filter(|(_, place)| place.contains(at) && place.w < rect.w * 0.98)
            .max_by(|one, other| layer(one.0).total_cmp(&layer(other.0)))
    }

    pub fn haul(&mut self, id: u32, to: Vec2, rect: Rect, step: f32, merge: &str) {
        let half = thrust_play::half_screen(rect.w, rect.h);
        if let Some(list) = self.list_around(id) {
            self.slip(id, list, to);
            return;
        }
        if self.has_part(id, "Dock") {
            let size = self.piece_box(id, rect).map_or(Vec2::ZERO, |place| {
                Vec2::new(place.w, place.h) * SCREEN / rect.w.min(rect.h).max(1.0)
            });
            self.dock_at(id, to, size, half, step);
            return;
        }
        let is_drawn = is_fixed(self.part(id, "Sprite").as_ref());
        let away = self
            .piece_box(id, rect)
            .filter(|_| !is_drawn)
            .map_or(0.0, |place| {
                place.w * self.lean(id) * SCREEN / rect.w.min(rect.h).max(1.0)
            });
        let to = Vec2::new(to.x + away, to.y);
        let wanted = (Vec2::new(released(to.x, half.x), to.y) * step).round() / step;
        let own = self.global(id).translation;
        let away = wanted - Vec2::new(own.x, own.y);
        let Some(place) = self.part(id, "Place") else {
            return;
        };
        let old = place.get("position").and_then(Value::as_array).cloned();
        let old: Vec<f64> = old
            .into_iter()
            .flatten()
            .filter_map(|value| value.as_f64())
            .collect();
        if away.length() > 1e-4 && old.len() == 3 {
            let tidy = |value: f64| (value * 1000.0).round() / 1000.0;
            let new = json!([
                tidy(old[0] + f64::from(away.x)),
                tidy(old[1] + f64::from(away.y)),
                old[2]
            ]);
            self.set_field(id, "Place", "position", new, merge);
        }
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect, usable: bool) -> bool {
    if !work.through_game || work.running {
        work.hauled = None;
        return false;
    }
    work.laid = work.plan(thrust_play::half_screen(rect.w, rect.h));
    let at = ui.pointer.at;
    let found = if usable { work.piece_at(at, rect) } else { None };
    if ui.pressed()
        && let Some((id, place)) = found
    {
        let middle = place.center();
        work.select(id);
        work.hauled = Some((id, [middle[0] - at[0], middle[1] - at[1]], at));
    }
    if !ui.pointer.down {
        work.hauled = None;
    }
    if let Some((id, offset, from)) = work.hauled
        && Vec2::from(from).distance(Vec2::from(at)) > 3.0
    {
        let middle = rect.center();
        let unit = rect.w.min(rect.h).max(1.0) / SCREEN;
        let to = Vec2::new(at[0] + offset[0] - middle[0], middle[1] - at[1] - offset[1]);
        work.hauled = Some((id, offset, [f32::MIN; 2]));
        let step = if ui.pointer.modifiers.control { 100.0 } else { 10.0 };
        work.haul(id, to / unit, rect, step, "haul");
    }
    if let Some((_, place)) = found.filter(|(id, _)| *id != work.selection) {
        ui.draw.frame(place.inset(-3.0, -3.0), 3.0, 1.0, Theme::hover());
    }
    if work.is_piece(work.selection)
        && let Some(place) = work.piece_box(work.selection, rect)
    {
        ui.draw.frame(place.inset(-3.0, -3.0), 3.0, 1.5, Theme::accent());
    }
    found.is_some() || work.hauled.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_piece_lands_under_the_pointer() {
        for half in [6.0, 8.888_889, 12.0] {
            for x in [-8.0, -2.0, 0.0, 1.0, 5.0, 7.5] {
                let seen = anchored(x, half);
                assert!(
                    (anchored(released(seen, half), half) - seen).abs() < 1e-4,
                    "{x} {half}"
                );
            }
        }
    }
}

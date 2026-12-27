use super::Easel;
use super::finder::Finder;
use super::graph::Node;
use super::hands::Hold;
use super::kinds::{OWN, VALUES, Wants};
use super::view::Card;
use crate::work::Work;
use thrust_ui::{Rect, Ui, id};

impl Easel {
    pub(super) fn values(&mut self, ui: &mut Ui, work: &mut Work, pen_at: ([f32; 2], f32), cards: &[Card]) {
        let (origin, zoom) = pen_at;
        if zoom < 0.36 || !matches!(self.hold, Hold::None) {
            return;
        }
        let on_screen = |rect: Rect| {
            let [x, y] = [origin[0] + rect.x * zoom, origin[1] + rect.y * zoom];
            Rect::new(x, y, rect.w * zoom, rect.h * zoom)
        };
        let top = cards
            .iter()
            .rev()
            .find(|card| on_screen(card.rect).contains(ui.pointer.at))
            .map(|card| card.id);
        let mut asked = None;
        for card in cards {
            let busy = self.typing.is_some_and(|(id, ..)| id == card.id) || self.naming == Some(card.id);
            if top != Some(card.id) && !busy && !ui.is_dragging() {
                continue;
            }
            let Some(node) = self.graph.node(card.id).cloned() else {
                continue;
            };
            if let Some(pick) = card.pick {
                let place = on_screen(pick);
                let held = ui.touch(id(("shade-pick", node.id)), place);
                if held.clicked {
                    let below = [place.x, place.bottom() + 2.0];
                    asked = Some(Finder::picks(below, node.id, node.kind, work.language));
                }
            }
            if let Some(word) = card.word {
                self.word(ui, work, &node, on_screen(word));
            }
            if node.shut {
                continue;
            }
            for input in 0..node.kind.ins.len() {
                if self.graph.source(node.id, input).is_some() {
                    continue;
                }
                for (side, place) in card.boxes(&node, input).into_iter().enumerate() {
                    self.number(ui, work, (&node, input, side), on_screen(place));
                }
            }
        }
        if asked.is_some() {
            self.finder = asked;
        }
    }

    fn word(&mut self, ui: &mut Ui, work: &Work, node: &Node, place: Rect) {
        let name = ("shade-word", node.id);
        let own = node.kind.id == OWN;
        let text = if own { &node.code } else { &node.name };
        if self.naming != Some(node.id) {
            let held = ui.touch(id(name), place);
            ui.tooltip(
                held,
                place,
                work.t(if own {
                    "shades.tip.formula"
                } else {
                    "shades.tip.setting"
                }),
            );
            if held.clicked {
                self.naming = Some(node.id);
                ui.focus(name, text);
            }
            return;
        }
        let wide = place.w.max(if own { 420.0 } else { 190.0 });
        let field = Rect::new(place.x, place.center()[1] - 14.0, wide, 28.0);
        let was = ui.draw.lift(true);
        let done = ui.text_field(name, field, text, "");
        ui.draw.lift(was);
        if let Some(done) = done {
            self.name(node.id, &done);
        }
        if ui.typed_in(name).is_none() {
            self.naming = None;
        }
    }

    pub(super) fn name(&mut self, id: u32, text: &str) {
        let Some(node) = self.graph.node(id) else { return };
        if VALUES.contains(&node.kind.id) {
            let name = super::graph::setting_name(text, node.kind.ins[0].wants);
            let name = self.graph.free_name(&name, id);
            if let Some(node) = self.graph.node_mut(id) {
                node.name = name;
            }
        } else if let Some(node) = self.graph.node_mut(id) {
            text.trim().clone_into(&mut node.code);
        }
        self.dirty = true;
    }

    fn number(
        &mut self,
        ui: &mut Ui,
        work: &mut Work,
        (node, input, side): (&Node, usize, usize),
        place: Rect,
    ) {
        let wants = node.kind.ins[input].wants;
        let name = ("shade-number", node.id, input, side);
        let value = node.values[input];
        if wants == Wants::Color {
            if ui.touch(id(name), place).clicked {
                super::pick_color(work, (node.id, input), place, value);
            }
            return;
        }
        let own = f64::from(value[side]);
        let mut next = None;
        if self.typing == Some((node.id, input, side)) {
            let field = Rect::new(place.x, place.center()[1] - 13.0, place.w.max(84.0), 26.0);
            let was = ui.draw.lift(true);
            let done = ui.text_field(name, field, &thrust_ui::tidy(own), "");
            ui.draw.lift(was);
            next = done.and_then(|done| thrust_ui::calculate(&done));
            if ui.typed_in(name).is_none() {
                self.typing = None;
            }
        } else {
            let held = ui.touch(id(name), place);
            ui.tooltip(held, place, work.t("shades.tip.number"));
            if held.clicked && !ui.travelled() {
                self.typing = Some((node.id, input, side));
                ui.focus(name, &thrust_ui::tidy(own));
            } else if held.down && ui.travelled() && held.moved[0] != 0.0 {
                let modifiers = ui.pointer.modifiers;
                let speed = match (modifiers.shift, modifiers.alt) {
                    (true, _) => 10.0,
                    (_, true) => 0.1,
                    _ => 1.0,
                };
                let step = if wants == Wants::Share {
                    1.0 / f64::from(place.w.max(1.0))
                } else {
                    0.01 * own.abs().clamp(1.0, 1000.0)
                };
                let moved = own + f64::from(held.moved[0]) * speed * step;
                next = Some(if wants == Wants::Share {
                    moved.clamp(0.0, 1.0)
                } else {
                    moved
                });
            }
        }
        if let Some(next) = next
            && let Some(node) = self.graph.node_mut(node.id)
        {
            node.values[input][side] = ((next * 10_000.0).round() / 10_000.0) as f32;
            self.dirty = true;
        }
    }
}

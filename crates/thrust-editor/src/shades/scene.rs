use super::graph::Wire;
use super::hands::{Hold, Spot, area, meets, paint_of};
use super::view::{Card, End, HEAD, Mood, Pen, ink_of_end, wire_points};
use super::{Easel, view};
use crate::blocks::View;
use crate::blocks::nodes::{cuts, strand};
use crate::work::Work;
use thrust_ui::{Rect, Theme, Ui, with_alpha};

const BORDER: f32 = 24.0;

impl Easel {
    pub(super) fn paint(
        &mut self,
        ui: &mut Ui,
        work: &Work,
        view: &View,
        cards: &[Card],
        (own, near, through): ([f32; 2], Option<End>, Option<Wire>),
    ) {
        let mut pen = Pen {
            origin: view.origin(),
            zoom: view.zoom,
            language: work.language,
            ui,
        };
        for frame in &self.graph.frames {
            let [x, y, w, h] = frame.rect;
            let ink = paint_of(frame.paint);
            let place = pen.rect(Rect::new(x, y, w, h));
            pen.ui.draw.fill(place, 8.0 * view.zoom, with_alpha(ink, 38));
            pen.ui
                .draw
                .frame(place, 8.0 * view.zoom, 1.0, with_alpha(ink, 150));
            let text = if frame.text.is_empty() {
                work.t("nodes.note")
            } else {
                &frame.text
            };
            pen.words(
                Rect::new(x + 10.0, y, w - 20.0, HEAD),
                text,
                with_alpha(Theme::text(), 210),
                0.0,
            );
        }
        let loose = match self.hold {
            Hold::Wire(_, loose) => loose,
            _ => None,
        };
        for wire in self.graph.wires.iter().filter(|wire| Some(**wire) != loose) {
            let ends = (End::Out(wire.from.0, wire.from.1), End::In(wire.to.0, wire.to.1));
            let Some(points) = wire_points(cards, ends.0, ends.1) else {
                continue;
            };
            let lit = through == Some(*wire);
            let picked = [wire.from.0, wire.to.0].iter().any(|id| self.picked.contains(id));
            let ink = if lit {
                Theme::live()
            } else {
                ink_of_end(&self.graph, ends.0)
            };
            let ink = if picked || lit { ink } else { with_alpha(ink, 170) };
            pen.wire(&points, if lit { 4.5 } else { 2.6 }, ink);
        }
        let mood = Mood {
            picked: &self.picked,
            held: match self.hold {
                Hold::Wire(end, _) => Some(end),
                _ => None,
            },
            near,
            watched: self.watched,
            broken: &self.flaws,
        };
        let clip = pen.ui.draw.clip();
        for (node, card) in self.graph.nodes.iter().zip(cards) {
            if meets(pen.rect(card.rect), clip) {
                pen.card(
                    &self.graph,
                    node,
                    card,
                    self.cells.get(&node.id).copied().filter(|_| self.ready),
                    &mood,
                );
            }
        }
        match &self.hold {
            Hold::Wire(end, _) => {
                if let Some(start) = cards.iter().find(|card| card.id == end.node()) {
                    let start = start.point(*end);
                    let target = near.and_then(|near| {
                        let card = cards.iter().find(|card| card.id == near.node())?;
                        Some(card.point(near))
                    });
                    let stop = target.unwrap_or(own);
                    let stops = match end {
                        End::Out(..) => [start, stop],
                        End::In(..) => [stop, start],
                    };
                    pen.wire(&strand(&stops), 3.2, ink_of_end(&self.graph, *end));
                }
            }
            Hold::Box(from, _) if pen.ui.travelled() => {
                let place = pen.rect(area(*from, own));
                pen.ui.draw.fill(place, 2.0, with_alpha(Theme::accent(), 30));
                pen.ui.draw.frame(place, 2.0, 1.0, Theme::accent());
            }
            Hold::Knife(points) => pen.wire(points, 2.0, Theme::bad()),
            Hold::New(kind) => {
                let place = pen.rect(Rect::new(
                    own[0] - view::WIDE * 0.5,
                    own[1] - HEAD * 0.5,
                    view::WIDE,
                    HEAD,
                ));
                pen.ui.draw.fill(place, 7.0 * view.zoom, view::ink_of(kind.group));
                let line = Rect::new(
                    own[0] - view::WIDE * 0.5 + 9.0,
                    own[1] - HEAD * 0.5,
                    view::WIDE,
                    HEAD,
                );
                pen.words(line, view::title(work.language, kind), [255; 4], 0.0);
            }
            _ => {}
        }
    }

    pub(super) fn explain(&self, ui: &mut Ui, work: &Work, view: &View, cards: &[Card], spot: Option<Spot>) {
        let origin = view.origin();
        let small = |at: [f32; 2]| {
            let [x, y] = [0, 1].map(|axis| origin[axis] + at[axis] * view.zoom);
            Rect::new(x - 8.0, y - 8.0, 16.0, 16.0)
        };
        let held = thrust_ui::Held {
            over: true,
            ..thrust_ui::Held::default()
        };
        match spot {
            Some(Spot::Node(id)) => {
                let Some(node) = self.graph.node(id) else { return };
                let Some(card) = cards.iter().find(|card| card.id == id) else {
                    return;
                };
                let own = view.inside(ui.pointer.at);
                if own[1] > card.rect.y + HEAD {
                    return;
                }
                let flaw = self.flaws.iter().find(|(own, _)| *own == id);
                let key = format!("shade.{}.tip", node.kind.id);
                let tip = crate::words::find(work.language, &key).unwrap_or_default();
                let text = flaw.map_or(tip, |(_, flaw)| flaw.as_str());
                ui.tooltip(held, small([card.rect.x + 20.0, card.rect.y + HEAD * 0.5]), text);
            }
            Some(Spot::End(end)) => {
                let Some(card) = cards.iter().find(|card| card.id == end.node()) else {
                    return;
                };
                let key = match end {
                    End::Out(..) => "nodes.tip.out",
                    End::In(..) => "nodes.tip.in",
                };
                ui.tooltip(held, small(card.point(end)), work.t(key));
            }
            _ => {}
        }
    }

    pub(super) fn look_around(&mut self, ui: &mut Ui, view: &mut View, own: [f32; 2], cards: &[Card]) {
        if ui.right_pressed() && ui.over(view.rest) && ui.pointer.modifiers.control {
            self.hold = Hold::Knife(vec![own]);
        }
        if let Hold::Knife(points) = &mut self.hold {
            let far = |last: &[f32; 2]| (last[0] - own[0]).hypot(last[1] - own[1]) > 4.0;
            if points.last().is_none_or(far) {
                points.push(own);
            }
            if !ui.pointer.right {
                let points = std::mem::take(points);
                self.hold = Hold::None;
                let before = self.graph.wires.len();
                self.graph.wires.retain(|wire| {
                    let ends = (End::Out(wire.from.0, wire.from.1), End::In(wire.to.0, wire.to.1));
                    !wire_points(cards, ends.0, ends.1).is_some_and(|wire| cuts(&wire, &points))
                });
                self.dirty |= before != self.graph.wires.len();
            }
        } else if ui.over(view.rest) && (ui.pointer.right || ui.pointer.middle) {
            let [x, y] = ui.movement();
            view.pan = [view.pan[0] + x, view.pan[1] + y];
        } else if !matches!(self.hold, Hold::None) {
            view.follow(ui.pointer.at, BORDER);
        }
    }
}

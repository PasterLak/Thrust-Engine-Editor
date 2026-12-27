use super::finder::{Finder, Want, fitting_in, fitting_out};
use super::graph::Wire;
use super::kinds::{Kind, OUTPUT, Type};
use super::view::{Card, End, HEAD, wire_points};
use super::{Easel, view};
use crate::blocks::View;
use crate::blocks::chip;
use crate::blocks::nodes::far_from;
use crate::work::Work;
use thrust_ui::{Rect, Theme, Ui, id};

const NEAR: f32 = 22.0;
const PAINTS: usize = 6;

#[derive(Clone, PartialEq, Debug, Default)]
pub enum Hold {
    #[default]
    None,
    Move([f32; 2], Vec<(u32, [f32; 2])>),
    Wire(End, Option<Wire>),
    Box([f32; 2], Vec<u32>),
    Knife(Vec<[f32; 2]>),
    Frame(usize, [f32; 2], [f32; 4], Vec<(u32, [f32; 2])>),
    Corner(usize),
    New(&'static Kind),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    End(End),
    Node(u32),
    Wire(Wire),
    Frame(usize),
    Corner(usize),
}

pub fn paint_of(paint: u8) -> [u8; 4] {
    const ALL: [[u8; 4]; PAINTS] = [
        [96, 120, 160, 255],
        [70, 150, 100, 255],
        [180, 120, 50, 255],
        [170, 70, 80, 255],
        [130, 90, 190, 255],
        [60, 150, 160, 255],
    ];
    ALL[usize::from(paint) % PAINTS]
}

pub(super) fn area(one: [f32; 2], two: [f32; 2]) -> Rect {
    let [x, y] = [one[0].min(two[0]), one[1].min(two[1])];
    Rect::new(x, y, (one[0] - two[0]).abs(), (one[1] - two[1]).abs())
}

pub(super) fn meets(one: Rect, two: Rect) -> bool {
    one.x < two.right() && two.x < one.right() && one.y < two.bottom() && two.y < one.bottom()
}

impl Easel {
    pub(super) fn cards(&self) -> Vec<Card> {
        self.graph.nodes.iter().map(view::card).collect()
    }

    pub(super) fn spot(&self, cards: &[Card], own: [f32; 2], zoom: f32) -> Option<Spot> {
        let reach = 11.0 / zoom.max(0.5);
        for card in cards.iter().rev() {
            let near = |at: &[f32; 2]| (at[0] - own[0]).hypot(at[1] - own[1]) < reach;
            if let Some(index) = card.outs.iter().position(near) {
                return Some(Spot::End(End::Out(card.id, index)));
            }
            if let Some(index) = card.ins.iter().position(near) {
                return Some(Spot::End(End::In(card.id, index)));
            }
            if card.rect.contains(own) {
                return Some(Spot::Node(card.id));
            }
        }
        for wire in &self.graph.wires {
            let points = wire_points(
                cards,
                End::Out(wire.from.0, wire.from.1),
                End::In(wire.to.0, wire.to.1),
            );
            if points.is_some_and(|points| far_from(&points, own) < 7.0 / zoom) {
                return Some(Spot::Wire(*wire));
            }
        }
        for (index, frame) in self.graph.frames.iter().enumerate().rev() {
            let [x, y, w, h] = frame.rect;
            if Rect::new(x + w - 16.0, y + h - 16.0, 18.0, 18.0).contains(own) {
                return Some(Spot::Corner(index));
            }
            if Rect::new(x, y, w, HEAD).contains(own) {
                return Some(Spot::Frame(index));
            }
        }
        None
    }

    fn goal(&self, cards: &[Card], held: End, own: [f32; 2], zoom: f32) -> (Option<End>, bool) {
        let mut best: Option<(f32, End)> = None;
        let mut looped = false;
        for card in cards.iter().filter(|card| card.id != held.node()) {
            let (ends, inputs) = match held {
                End::Out(..) => (&card.ins, true),
                End::In(..) => (&card.outs, false),
            };
            for (index, at) in ends.iter().enumerate() {
                let far = (at[0] - own[0]).hypot(at[1] - own[1]);
                if far > NEAR / zoom || best.is_some_and(|(known, _)| known <= far) {
                    continue;
                }
                let end = if inputs {
                    End::In(card.id, index)
                } else {
                    End::Out(card.id, index)
                };
                if self.loops(held, card.id) {
                    looped = true;
                } else {
                    best = Some((far, end));
                }
            }
        }
        let best = best.map(|(_, end)| end).or_else(|| {
            let card = cards.iter().rev().find(|card| card.rect.contains(own))?;
            if card.id == held.node() || self.loops(held, card.id) {
                looped |= card.id != held.node();
                return None;
            }
            let node = self.graph.node(card.id)?;
            match held {
                End::Out(id, out) => {
                    let given = self.graph.node(id).map_or(Type::One, |node| node.gives(out));
                    let free = |index: &usize| self.graph.source(card.id, *index).is_none();
                    let same = |index: &usize| node.kind.ins[*index].wants.kind() == given;
                    let count = node.kind.ins.len();
                    let found = (0..count).find(|index| free(index) && same(index));
                    found
                        .or((0..count).find(free))
                        .map(|index| End::In(card.id, index))
                }
                End::In(id, input) => {
                    let wanted = self.graph.node(id)?.kind.ins[input].wants.kind();
                    fitting_out(node.kind, wanted).map(|index| End::Out(card.id, index))
                }
            }
        });
        (best, best.is_none() && looped)
    }

    fn loops(&self, held: End, other: u32) -> bool {
        match held {
            End::Out(id, _) => self.graph.depends(id, other),
            End::In(id, _) => self.graph.depends(other, id),
        }
    }

    pub(super) fn join(&mut self, one: End, two: End) -> bool {
        let (from, to) = match (one, two) {
            (End::Out(id, out), End::In(other, input)) | (End::In(other, input), End::Out(id, out)) => {
                ((id, out), (other, input))
            }
            _ => return false,
        };
        let done = self.graph.connect(from, to);
        self.dirty |= done;
        done
    }

    fn slip_in(&mut self, node: u32, wire: Wire) {
        let given = self
            .graph
            .node(wire.from.0)
            .map_or(Type::One, |from| from.gives(wire.from.1));
        let wanted = self
            .graph
            .node(wire.to.0)
            .map_or(Type::One, |to| to.kind.ins[wire.to.1].wants.kind());
        let Some(kind) = self.graph.node(node).map(|node| node.kind) else {
            return;
        };
        if let (Some(input), Some(out)) = (fitting_in(kind, given), fitting_out(kind, wanted)) {
            self.graph.connect(wire.from, (node, input));
            self.graph.connect((node, out), wire.to);
            self.dirty = true;
        }
    }

    pub(super) fn plant(&mut self, kind: &'static Kind, pick: usize, want: Want, at: [f32; 2]) {
        let id = self.graph.add(kind, at.map(f32::round));
        if let Some(node) = self.graph.node_mut(id) {
            node.pick = pick;
        }
        match want {
            Want::Wired(_, End::Out(from, out)) => {
                let given = self.graph.node(from).map_or(Type::One, |node| node.gives(out));
                if let Some(input) = fitting_in(kind, given) {
                    self.graph.connect((from, out), (id, input));
                }
            }
            Want::Wired(_, End::In(to, input)) => {
                let wanted = self
                    .graph
                    .node(to)
                    .map_or(Type::One, |node| node.kind.ins[input].wants.kind());
                if let Some(out) = fitting_out(kind, wanted) {
                    self.graph.connect((id, out), (to, input));
                }
            }
            Want::Between(_, wire) => self.slip_in(id, wire),
            _ => {}
        }
        self.picked = vec![id];
        self.dirty = true;
    }

    fn drag_on(&mut self, own: [f32; 2], cards: &[Card], travelled: bool, free: bool) {
        match &self.hold {
            Hold::Move(from, starts) if travelled => {
                let mut by = [own[0] - from[0], own[1] - from[1]];
                if let (false, Some((id, start))) = (free, starts.first()) {
                    for (axis, by) in by.iter_mut().enumerate() {
                        let near = cards
                            .iter()
                            .filter(|card| !starts.iter().any(|(own, _)| *own == card.id) && card.id != *id)
                            .map(|card| [card.rect.x, card.rect.y][axis] - start[axis] - *by)
                            .min_by(|one, two| one.abs().total_cmp(&two.abs()));
                        *by += near.filter(|near| near.abs() < 6.0).unwrap_or(0.0);
                    }
                }
                for (id, start) in starts.clone() {
                    if let Some(node) = self.graph.node_mut(id) {
                        node.at = [(start[0] + by[0]).round(), (start[1] + by[1]).round()];
                    }
                }
                self.dirty = true;
            }
            Hold::Frame(index, from, start, inside) if travelled => {
                let by = [own[0] - from[0], own[1] - from[1]];
                let (index, start, inside) = (*index, *start, inside.clone());
                if let Some(frame) = self.graph.frames.get_mut(index) {
                    frame.rect = [start[0] + by[0], start[1] + by[1], start[2], start[3]];
                }
                for (id, start) in inside {
                    if let Some(node) = self.graph.node_mut(id) {
                        node.at = [(start[0] + by[0]).round(), (start[1] + by[1]).round()];
                    }
                }
                self.dirty = true;
            }
            Hold::Corner(index) if travelled => {
                if let Some(frame) = self.graph.frames.get_mut(*index) {
                    let [x, y, ..] = frame.rect;
                    frame.rect = [x, y, (own[0] - x).max(90.0), (own[1] - y).max(60.0)];
                }
                self.dirty = true;
            }
            Hold::Box(from, kept) if travelled => {
                let area = area(*from, own);
                let mut picked = kept.clone();
                let inside = cards.iter().filter(|card| meets(card.rect, area));
                picked.extend(inside.map(|card| card.id).filter(|id| !kept.contains(id)));
                self.picked = picked;
            }
            _ => {}
        }
    }

    fn begin(&mut self, ui: &Ui, spot: Option<Spot>, own: [f32; 2], cards: &[Card]) {
        let modifiers = ui.pointer.modifiers;
        let more = modifiers.shift || modifiers.control;
        let starts = |ids: &[u32], easel: &Self| -> Vec<(u32, [f32; 2])> {
            let nodes = easel.graph.nodes.iter().filter(|node| ids.contains(&node.id));
            nodes.map(|node| (node.id, node.at)).collect()
        };
        self.hold = match spot {
            Some(Spot::End(End::In(id, input))) => match self.graph.source(id, input) {
                Some(from) => {
                    let wire = Wire {
                        from,
                        to: (id, input),
                    };
                    Hold::Wire(End::Out(from.0, from.1), Some(wire))
                }
                None => Hold::Wire(End::In(id, input), None),
            },
            Some(Spot::End(end)) => Hold::Wire(end, None),
            Some(Spot::Node(id)) => {
                if modifiers.control && modifiers.shift {
                    self.watched = if self.watched == Some(id) { None } else { Some(id) };
                    Hold::None
                } else {
                    if more && self.picked.contains(&id) {
                        self.picked.retain(|known| *known != id);
                    } else if more {
                        self.picked.push(id);
                    } else if !self.picked.contains(&id) {
                        self.picked = vec![id];
                    }
                    if let Some(place) = self.graph.nodes.iter().position(|node| node.id == id) {
                        let node = self.graph.nodes.remove(place);
                        self.graph.nodes.push(node);
                    }
                    let mut moved = starts(&self.picked, self);
                    moved.sort_by_key(|(known, _)| *known != id);
                    Hold::Move(own, moved)
                }
            }
            Some(Spot::Frame(index)) => {
                let rect = self.graph.frames[index].rect;
                let [x, y, w, h] = rect;
                let whole = Rect::new(x, y, w, h);
                let inside: Vec<u32> = cards
                    .iter()
                    .filter(|card| whole.contains(card.rect.center()))
                    .map(|card| card.id)
                    .collect();
                Hold::Frame(index, own, rect, starts(&inside, self))
            }
            Some(Spot::Corner(index)) => Hold::Corner(index),
            Some(Spot::Wire(_)) | None => {
                if !more {
                    self.picked.clear();
                }
                Hold::Box(own, self.picked.clone())
            }
        };
    }

    fn land(&mut self, work: &Work, at: [f32; 2], own: [f32; 2], near: Option<End>, wire: Option<Wire>) {
        match std::mem::take(&mut self.hold) {
            Hold::Wire(end, loose) => match (near, loose) {
                (Some(near), Some(old)) => {
                    if near != End::In(old.to.0, old.to.1) {
                        self.graph.wires.retain(|wire| *wire != old);
                        self.join(end, near);
                        self.dirty = true;
                    }
                }
                (Some(near), None) => {
                    self.join(end, near);
                }
                (None, Some(old)) => {
                    self.graph.wires.retain(|wire| *wire != old);
                    self.dirty = true;
                }
                (None, None) if self.rest.contains(at) => {
                    let want = Want::Wired(own, end);
                    self.finder = Some(Finder::add(at, want, &self.graph, work.language));
                }
                _ => {}
            },
            Hold::Move(_, moved) => {
                if let (Some(wire), [(id, _)]) = (wire, &moved[..]) {
                    self.slip_in(*id, wire);
                }
            }
            _ => {}
        }
    }

    pub(super) fn work_on(&mut self, ui: &mut Ui, work: &mut Work, view: &mut View) {
        let at = ui.pointer.at;
        let own = view.inside(at);
        let travelled = ui.travelled();
        let cards = self.cards();
        self.drag_on(own, &cards, travelled, ui.pointer.modifiers.control);
        let cards = self.cards();
        let spot = self.spot(&cards, own, view.zoom).filter(|_| ui.over(view.rest));
        let (mut near, mut looped) = (None, false);
        if let Hold::Wire(end, _) = self.hold {
            (near, looped) = self.goal(&cards, end, own, view.zoom);
        }
        let through = self.under(&cards, own, view.zoom, travelled);
        self.paint(ui, work, view, &cards, (own, near, through));
        self.values(ui, work, (view.origin(), view.zoom), &cards);
        let key = match (&self.hold, near) {
            (Hold::Wire(..), Some(_)) => "nodes.join",
            (Hold::Wire(..), _) if looped => "nodes.loop",
            (Hold::Wire(_, Some(_)), _) => "nodes.loose",
            (Hold::Wire(..), _) => "nodes.search",
            (Hold::Knife(_), _) => "nodes.knife",
            (Hold::Move(..) | Hold::New(_), _) if through.is_some() => "nodes.insert",
            _ => "",
        };
        if !key.is_empty() {
            let ink = match key {
                "nodes.join" | "nodes.insert" => Theme::live(),
                "nodes.loop" => Theme::bad(),
                _ => Theme::edge(),
            };
            chip(ui, view.rest, work.t(key), ink);
        }
        if let Hold::New(kind) = self.hold {
            if !ui.pointer.down {
                self.hold = Hold::None;
                if view.rest.contains(at) {
                    let place = [own[0] - view::WIDE * 0.5, own[1] - HEAD * 0.5];
                    let want = through.map_or(Want::Add(place), |wire| Want::Between(place, wire));
                    self.plant(kind, 0, want, place);
                    work.desk.focused = true;
                }
            }
            return;
        }
        let held = ui.touch(id("shades"), view.rest);
        if travelled {
            self.last = Some(Spot::Node(0));
        }
        if held.started {
            ui.stop_typing();
            work.desk.focused = true;
            self.begin(ui, spot, own, &cards);
        }
        if held.clicked && !travelled {
            let doubled = held.doubled && self.last == spot;
            self.click(ui, work, spot, (at, own), doubled);
            self.last = spot;
        }
        if held.over && matches!(self.hold, Hold::None) {
            self.explain(ui, work, view, &cards, spot);
        }
        self.look_around(ui, view, own, &cards);
        if !ui.pointer.down && !matches!(self.hold, Hold::None | Hold::Knife(_)) {
            if travelled {
                self.land(work, at, own, near, through);
            } else {
                self.hold = Hold::None;
            }
        }
        if ui.over(view.rest) && ui.right_clicked() {
            self.menu(work, spot, at, own);
        }
    }

    fn click(
        &mut self,
        ui: &mut Ui,
        work: &mut Work,
        spot: Option<Spot>,
        (at, own): ([f32; 2], [f32; 2]),
        doubled: bool,
    ) {
        match spot {
            Some(Spot::Node(id)) => {
                let more = ui.pointer.modifiers.shift || ui.pointer.modifiers.control;
                if !more {
                    self.picked = vec![id];
                }
                if doubled && let Some(node) = self.graph.node_mut(id) {
                    node.shut = !node.shut;
                    self.dirty = true;
                }
            }
            Some(Spot::Frame(index)) if doubled => {
                let text = self.graph.frames[index].text.clone();
                self.finder = Some(Finder::words(at, Want::Rename(index), &text));
            }
            None if doubled => {
                self.finder = Some(Finder::add(at, Want::Add(own), &self.graph, work.language));
            }
            _ => {}
        }
    }

    fn under(&self, cards: &[Card], own: [f32; 2], zoom: f32, travelled: bool) -> Option<Wire> {
        let node = match &self.hold {
            Hold::Move(_, moved) if travelled && moved.len() == 1 => {
                let node = self.graph.node(moved[0].0)?;
                let joined = |wire: &Wire| wire.from.0 == node.id || wire.to.0 == node.id;
                if node.kind.id == OUTPUT || self.graph.wires.iter().any(joined) {
                    return None;
                }
                node.kind
            }
            Hold::New(kind) => kind,
            _ => return None,
        };
        if node.ins.is_empty() {
            return None;
        }
        self.graph.wires.iter().copied().find(|wire| {
            let ends = (End::Out(wire.from.0, wire.from.1), End::In(wire.to.0, wire.to.1));
            wire_points(cards, ends.0, ends.1).is_some_and(|points| far_from(&points, own) < 18.0 / zoom)
        })
    }
}

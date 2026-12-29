use super::super::ask::Ask;
use super::super::canvas::{Canvas, plain};
use super::super::tree::{self, is_event, is_value};
use super::super::{Bench, Known, View, aim, running, tips};
use super::links::{self, Pin, Refusal, Seated};
use super::place::make_room;
use super::{Card, Graph, HEAD, Hit, Mood, cuts, far_from, map, strand};
use crate::words::blocks as speech;
use crate::work::Work;
use std::path::Path;
use thrust_play_build::blocks::{Block, Form, Program, Stack};
use thrust_ui::{Rect, Theme, Ui, id, with_alpha};

const NEAR: f32 = 30.0;
const GRID: f32 = 8.0;
const STRAIGHT: f32 = 7.0;
const BORDER: f32 = 26.0;

#[derive(Clone, Default, PartialEq, Debug)]
pub enum Hold {
    #[default]
    None,
    Move(Seated, [f32; 2]),
    Box([f32; 2], Vec<Seated>),
    Wire(Pin, Option<Pin>),
    Strand(Pin, [f32; 2]),
    Bend(Seated, usize),
    Knife(Vec<[f32; 2]>),
    Note(usize, [f32; 2], Vec<Seated>),
    Corner(usize, [f32; 2]),
}

#[derive(Default)]
pub struct Net {
    pub picked: Vec<Seated>,
    pub hold: Hold,
    pub copied: Vec<Stack>,
    pub room: bool,
    pub arranging: bool,
    last: Option<Option<Hit>>,
}

fn gap([x, y]: [f32; 2], [a, b]: [f32; 2]) -> f32 {
    (x - a).hypot(y - b)
}

fn best_pin(program: &Program, card: &Card, held: Pin) -> Option<Pin> {
    let kind = links::get(program, held.seat()).map(tree::value_kind);
    let fits = |pin: &Pin| links::judge(program, held, *pin).is_ok();
    let pins: Vec<_> = card.pins().into_iter().filter(fits).collect();
    let likes = |pin: &&Pin| match **pin {
        Pin::Slot(_, slot) => {
            Some(card.block.slot(slot).wants()) == kind.flatten() && plain(&card.block.slots[slot]).is_some()
        }
        _ => true,
    };
    pins.iter().find(likes).or(pins.first()).copied()
}

fn goal(
    program: &Program,
    graph: &Graph,
    held: Pin,
    at: [f32; 2],
    room: f32,
) -> (Option<Pin>, Option<Refusal>) {
    let pins = graph.cards.iter().flat_map(|card| {
        let pins = card.pins().into_iter();
        pins.map(|pin| (gap(card.point(pin), at), pin))
    });
    let mut pins: Vec<_> = pins.filter(|(far, _)| *far < room).collect();
    pins.sort_by(|one, two| one.0.total_cmp(&two.0));
    let mut refusal = None;
    for (_, pin) in pins.into_iter().filter(|(_, pin)| *pin != held) {
        match links::judge(program, held, pin) {
            Ok(_) => return (Some(pin), None),
            Err(why) => refusal = refusal.or(Some(why)),
        }
    }
    let over = graph.cards.iter().rev().find(|card| card.rect().contains(at));
    let over = over.filter(|card| card.at != held.seat());
    (over.and_then(|card| best_pin(program, card, held)), refusal)
}

pub fn under(graph: &Graph, block: &Block, own: Seated, middle: [f32; 2], room: f32) -> Option<Pin> {
    if is_value(block) || is_event(block) || block.is.form == Form::End {
        return None;
    }
    let wires = graph
        .wires
        .iter()
        .filter(|wire| wire.from.is_flow() && wire.from.seat() != own && wire.to.seat() != own);
    let far = wires.map(|wire| (far_from(&wire.points, middle), wire.to));
    let near = far.min_by(|one, two| one.0.total_cmp(&two.0))?;
    (near.0 < room).then_some(near.1)
}

fn lone(program: &Program, picked: &[Seated]) -> Option<Seated> {
    let [at] = picked else { return None };
    let own = links::find(program, *at)?;
    let alone = own.steps.is_empty() && program.stacks[own.stack].blocks.len() == 1;
    alone.then_some(*at)
}

fn snapped(graph: &Graph, picked: &[Seated], grabbed: Seated, by: [f32; 2]) -> [f32; 2] {
    let goal = [0, 1].map(|axis| ((grabbed[axis] + by[axis]) / GRID).round() * GRID - grabbed[axis]);
    let across = graph.wires.iter().filter_map(|wire| {
        let ends = [wire.from, wire.to].map(|pin| picked.contains(&pin.seat()));
        let [from, to] = [graph.point(wire.from)?, graph.point(wire.to)?];
        match ends {
            [true, false] => Some(to[1] - from[1]),
            [false, true] => Some(from[1] - to[1]),
            _ => None,
        }
    });
    let near = across.filter(|need| (need - by[1]).abs() < STRAIGHT);
    let near = near.min_by(|one, two| (one - by[1]).abs().total_cmp(&(two - by[1]).abs()));
    [goal[0], near.unwrap_or(goal[1])]
}

fn at_hit(hits: &[(Rect, Hit)], graph: &Graph, view: &View, at: [f32; 2]) -> Option<(Rect, Hit)> {
    let over = |notes: bool| {
        let own = hits
            .iter()
            .rev()
            .filter(move |(_, hit)| matches!(hit, Hit::Note(_) | Hit::Corner(_)) == notes);
        own.filter(|(place, _)| place.contains(at)).copied()
    };
    let pins = over(false).filter(|(_, hit)| matches!(hit, Hit::Pin(_)));
    let near = |(place, _): &(Rect, Hit)| gap(place.center(), at);
    if let Some(pin) = pins.min_by(|one, two| near(one).total_cmp(&near(two))) {
        return Some(pin);
    }
    let bend = over(false).find(|(_, hit)| matches!(hit, Hit::Bend(..)));
    if let Some(found) = over(false).next() {
        return Some(found).or(bend);
    }
    let own = view.inside(at);
    let wires = graph
        .wires
        .iter()
        .map(|wire| (far_from(&wire.points, own), wire.to));
    let wire = wires.min_by(|one, two| one.0.total_cmp(&two.0));
    if let Some((_, to)) = wire.filter(|(far, _)| *far * view.zoom < 7.0) {
        let place = Rect::new(at[0] - 4.0, at[1] - 4.0, 8.0, 8.0);
        return Some((place, Hit::Wire(to)));
    }
    over(true).next()
}

fn tip(ui: &mut Ui, work: &Work, program: &Program, (place, hit): (Rect, Hit)) {
    let words = match hit {
        Hit::Node(at) => {
            let Some(block) = links::get(program, at) else {
                return;
            };
            let form = work.t(tips::of_form(block.is.form));
            format!(
                "{}\n{form}\n{}",
                speech::title(work.language, block.is),
                work.t("nodes.tip.node")
            )
        }
        Hit::Slot(at, slot) => {
            let Some(block) = links::get(program, at) else {
                return;
            };
            work.t(tips::of_slot(block.slot(slot))).to_owned()
        }
        Hit::Pin(pin) if pin.gives() => work.t("nodes.tip.out").to_owned(),
        Hit::Pin(_) => work.t("nodes.tip.in").to_owned(),
        Hit::Fold(_) => work.t("nodes.fold").to_owned(),
        Hit::Wire(_) => work.t("nodes.tip.wire").to_owned(),
        Hit::Bend(..) => work.t("nodes.tip.bend").to_owned(),
        Hit::Note(_) => work.t("nodes.tip.note").to_owned(),
        Hit::Corner(_) => return,
    };
    ui.tip = Some((place, words));
}

impl Bench {
    pub fn describe(&self, program: &Program, path: &Path) -> serde_json::Value {
        let sight = self.sights.get(&(path.to_owned(), true)).copied();
        let (pan, zoom) = sight.unwrap_or(([0.0; 2], 1.0));
        let view = View {
            rest: self.rest,
            pan,
            zoom,
        };
        let origin = view.origin();
        let mut nodes = Vec::new();
        links::each(program, |_, block| {
            let Some(at) = block.seat.at else { return };
            let from = links::source(program, Pin::Into(at)).and_then(|pin| links::get(program, pin.seat()));
            let place = [0, 1].map(|axis| origin[axis] + at[axis] * zoom);
            nodes.push(serde_json::json!({
                "is": block.is.id, "after": from.map(|block| block.is.id), "folded": block.seat.folded,
                "bends": block.seat.bends.len(), "picked": self.net.picked.contains(&at),
                "at": place,
            }));
        });
        serde_json::json!({ "nodes": nodes, "frames": program.notes.len(), "zoom": zoom })
    }

    fn begin(
        &mut self,
        program: &mut Program,
        graph_inside: &[Seated],
        hit: Option<Hit>,
        own: [f32; 2],
        ui: &Ui,
    ) -> bool {
        let keys = ui.pointer.modifiers;
        self.net.hold = Hold::None;
        match hit {
            Some(Hit::Pin(pin) | Hit::Wire(pin)) if keys.alt => return links::unlink(program, pin),
            Some(Hit::Pin(pin)) => {
                self.net.hold = match links::source(program, pin) {
                    Some(from) => Hold::Wire(from, Some(pin)),
                    None => Hold::Wire(pin, None),
                };
            }
            Some(Hit::Node(at) | Hit::Slot(at, _) | Hit::Fold(at)) => {
                let known = self.net.picked.contains(&at);
                if keys.shift && known {
                    self.net.picked.retain(|own| *own != at);
                    return false;
                }
                if !known {
                    if !keys.shift {
                        self.net.picked.clear();
                    }
                    self.net.picked.push(at);
                }
                self.net.hold = Hold::Move(at, own);
            }
            Some(Hit::Bend(at, index)) => self.net.hold = Hold::Bend(at, index),
            Some(Hit::Wire(pin)) => self.net.hold = Hold::Strand(pin, own),
            Some(Hit::Note(index)) => self.net.hold = Hold::Note(index, own, graph_inside.to_vec()),
            Some(Hit::Corner(index)) => self.net.hold = Hold::Corner(index, own),
            None => {
                let kept = if keys.shift {
                    self.net.picked.clone()
                } else {
                    Vec::new()
                };
                self.net.picked.clone_from(&kept);
                self.net.hold = Hold::Box(own, kept);
            }
        }
        false
    }

    fn preview(&self, program: &Program, by: [f32; 2], own: [f32; 2]) -> (Program, Vec<Seated>) {
        let mut seen = program.clone();
        let mut picked = self.net.picked.clone();
        match &self.net.hold {
            Hold::Move(..) if by != [0.0; 2] => picked = links::shift(&mut seen, &picked, by),
            Hold::Wire(_, Some(old)) => {
                links::unlink(&mut seen, *old);
            }
            Hold::Bend(at, index) => {
                let bends = links::get_mut(&mut seen, *at).map(|block| &mut block.seat.bends);
                if let Some(bend) = bends.and_then(|bends| bends.get_mut(*index)) {
                    *bend = own.map(f32::round);
                }
            }
            Hold::Note(index, from, inside) if *index < seen.notes.len() => {
                let by = [own[0] - from[0], own[1] - from[1]];
                let place = &mut seen.notes[*index].place;
                (place[0], place[1]) = ((place[0] + by[0]).round(), (place[1] + by[1]).round());
                links::shift(&mut seen, inside, by);
            }
            Hold::Corner(index, from) if *index < seen.notes.len() => {
                let place = &mut seen.notes[*index].place;
                place[2] = (place[2] + own[0] - from[0]).max(80.0).round();
                place[3] = (place[3] + own[1] - from[1]).max(60.0).round();
            }
            _ => {}
        }
        (seen, picked)
    }

    pub fn work_on_nodes(
        &mut self,
        ui: &mut Ui,
        work: &mut Work,
        program: &mut Program,
        (known, path): (&Known, &Path),
        view: &mut View,
    ) -> bool {
        let mut changed = false;
        if self.net.arranging || self.net.room {
            let mut canvas = Canvas::new(ui, view.origin(), view.zoom, work.language).knowing(program);
            if std::mem::take(&mut self.net.arranging) {
                super::place::arrange(&mut canvas, program, &self.net.picked);
                (changed, self.homing) = (true, true);
                self.net.picked.clear();
            }
            if std::mem::take(&mut self.net.room)
                && let [at] = self.net.picked[..]
            {
                changed |= make_room(&mut canvas, program, at);
            }
        }
        let at = ui.pointer.at;
        let own = view.inside(at);
        let travelled = ui.travelled();
        let free = ui.pointer.modifiers.control;
        let mut by = [0.0; 2];
        if let Hold::Move(grabbed, from) = self.net.hold
            && travelled
        {
            by = [own[0] - from[0], own[1] - from[1]];
            if !free {
                let mut canvas = Canvas::new(ui, view.origin(), view.zoom, work.language).knowing(program);
                by = snapped(&Graph::of(&mut canvas, program), &self.net.picked, grabbed, by);
            }
        }
        let (mut seen, mut picked) = if matches!(self.net.hold, Hold::None) {
            (program.clone(), self.net.picked.clone())
        } else {
            self.preview(program, by, own)
        };
        let lit = running(work, path, &seen);
        let mut canvas = Canvas::new(ui, view.origin(), view.zoom, work.language).knowing(&seen);
        canvas.running = lit;
        let mut hits = map::notes(&mut canvas, &seen, work.t("nodes.note"));
        let graph = Graph::of(&mut canvas, &seen);
        if let Hold::Box(from, kept) = &self.net.hold {
            let [low, high] = [f32::min, f32::max]
                .map(|side: fn(f32, f32) -> f32| [side(from[0], own[0]), side(from[1], own[1])]);
            let area = Rect::new(low[0], low[1], high[0] - low[0], high[1] - low[1]);
            let touched = graph.cards.iter().filter(|card| {
                let rect = card.rect();
                travelled
                    && rect.x < area.right()
                    && area.x < rect.right()
                    && rect.y < area.bottom()
                    && area.y < rect.bottom()
            });
            picked.clone_from(kept);
            picked.extend(touched.map(|card| card.at).filter(|at| !kept.contains(at)));
            self.net.picked.clone_from(&picked);
            let place = canvas.rect(area.x, area.y, area.w, area.h);
            canvas.ui.draw.fill(place, 2.0, with_alpha(Theme::accent(), 30));
            canvas.ui.draw.frame(place, 2.0, 1.0, Theme::accent());
        }
        let mut mood = Mood {
            picked: &picked,
            held: None,
            near: None,
            lit: None,
        };
        let mut refusal = None;
        if let Hold::Wire(pin, _) = self.net.hold {
            mood.held = Some(pin);
            (mood.near, refusal) = goal(&seen, &graph, pin, own, NEAR / view.zoom);
        }
        let landing = match (&self.net.hold, &self.drag) {
            (Hold::Move(..), _) if travelled => lone(&seen, &picked).and_then(|at| {
                let card = graph.card(at)?;
                let middle = [at[0] + card.size[0] * 0.5, at[1] + HEAD * 0.5];
                under(&graph, card.block, at, middle, 18.0 / view.zoom)
            }),
            (_, Some(drag)) => drag
                .blocks
                .first()
                .and_then(|block| under(&graph, block, [f32::MAX; 2], own, 24.0 / view.zoom)),
            _ => None,
        };
        mood.lit = landing;
        if let Hold::Knife(points) = &self.net.hold {
            canvas.strand(points, 2.0, Theme::bad());
        }
        hits.extend(canvas.graph(&graph, &mood));
        if let Hold::Wire(pin, _) = self.net.hold
            && let Some(start) = graph.point(pin)
        {
            let end = mood.near.and_then(|near| graph.point(near)).unwrap_or(own);
            let stops = if pin.gives() { [start, end] } else { [end, start] };
            let ink = graph.ink(&canvas, pin);
            canvas.strand(&strand(&stops), 3.2, ink);
        }
        let jump = map::map(&mut canvas, &seen, &graph, &picked);
        let hit = at_hit(&hits, &graph, view, at).filter(|_| canvas.ui.over(view.rest));
        let inside = match hit {
            Some((_, Hit::Note(index))) => map::inside(&seen, &graph, index),
            _ => Vec::new(),
        };
        let severed: Vec<Pin> = match &self.net.hold {
            Hold::Knife(points) if !canvas.ui.pointer.right => {
                let cut = graph.wires.iter().filter(|wire| cuts(&wire.points, points));
                cut.map(|wire| wire.to).collect()
            }
            _ => Vec::new(),
        };
        self.slots.clear();
        let mut under = None;
        for (place, hit) in &hits {
            if let Hit::Slot(at, slot) = hit
                && place.contains(ui.pointer.at)
            {
                under = Some((*place, *at, *slot));
            }
            if let Hit::Slot(at, slot) = hit
                && graph
                    .card(*at)
                    .is_some_and(|card| card.block.slot(*slot).takes_blocks())
            {
                self.slots.push((*place, Pin::Slot(*at, *slot)));
            }
        }
        drop(graph);
        if let Some((place, node, slot)) = under
            && let Some(at) = links::find(program, node)
        {
            changed |= super::super::pane::give(ui, work, program, place, (&at, slot));
        }
        let key = match (&self.net.hold, mood.near, refusal, landing) {
            (Hold::Wire(..), Some(_), ..) => "nodes.join",
            (Hold::Wire(..), _, Some(Refusal::Loop), _) => "nodes.loop",
            (Hold::Wire(..), _, Some(_), _) => "nodes.unlike",
            (Hold::Wire(_, Some(_)), ..) => "nodes.loose",
            (Hold::Wire(..), ..) => "nodes.search",
            (Hold::Knife(_), ..) => "nodes.knife",
            (_, _, _, Some(_)) => "nodes.insert",
            _ => "",
        };
        let near = mood.near;
        if !key.is_empty() {
            let ink = match key {
                "nodes.join" | "nodes.insert" => Theme::live(),
                "nodes.loop" | "nodes.unlike" => Theme::bad(),
                _ => Theme::edge(),
            };
            aim::chip(ui, view.rest, work.t(key), ink);
        }
        if let Some(jump) = jump {
            let middle = [view.rest.w * 0.5, view.rest.h * 0.5];
            view.pan = [0, 1].map(|axis| middle[axis] - jump[axis] * view.zoom);
        }
        let quiet = matches!(self.net.hold, Hold::None) && self.drag.is_none() && !ui.pointer.down;
        if let Some(found) = hit.filter(|_| quiet) {
            tip(ui, work, program, found);
        }
        let hit = hit.map(|(_, hit)| hit);
        if program.stacks.is_empty() && self.drag.is_none() {
            let words = work.t("nodes.empty");
            ui.draw.label(view.rest, words, Theme::SIZE, Theme::faint(), 0.5);
        }
        let held = ui.touch(id("bench"), view.rest);
        if travelled {
            self.net.last = None;
        }
        if held.started {
            self.flyout = false;
            ui.stop_typing();
            work.desk.focused = true;
            changed |= self.begin(program, &inside, hit, own, ui);
        }
        if let Hold::Strand(pin, from) = self.net.hold
            && travelled
            && let Some(block) = links::get_mut(program, pin_child(&seen, pin))
        {
            let bends = &mut block.seat.bends;
            let index = bends.iter().take_while(|bend| bend[0] < from[0]).count();
            bends.insert(index, from.map(f32::round));
            self.net.hold = Hold::Bend(pin_child(&seen, pin), index);
        }
        if held.clicked && !travelled {
            let doubled = held.doubled && self.net.last == Some(hit);
            self.net.last = Some(hit);
            changed |= self.click_node(ui, program, known, (hit, doubled), own);
        }
        if ui.right_pressed() && ui.over(view.rest) && free {
            self.net.hold = Hold::Knife(vec![own]);
        }
        if let Hold::Knife(points) = &mut self.net.hold {
            if points.last().is_none_or(|last| gap(*last, own) > 4.0) {
                points.push(own);
            }
            if !ui.pointer.right {
                self.net.hold = Hold::None;
                for pin in severed {
                    changed |= links::unlink(program, pin);
                }
            }
        } else if ui.over(view.rest) && (ui.pointer.right || ui.pointer.middle) {
            let [x, y] = ui.movement();
            view.pan = [view.pan[0] + x, view.pan[1] + y];
        } else if !matches!(self.net.hold, Hold::None) {
            view.follow(at, BORDER);
        }
        if !ui.pointer.down && !matches!(self.net.hold, Hold::None | Hold::Knife(_)) {
            let hold = std::mem::take(&mut self.net.hold);
            match hold {
                Hold::Wire(pin, loose) if travelled => {
                    if let Some(near) = near {
                        if loose != Some(near) {
                            if let Some(old) = loose {
                                links::unlink(program, old);
                            }
                            changed |= links::link(program, pin, near).unwrap_or(false) || loose.is_some();
                        }
                    } else if let Some(old) = loose {
                        changed |= refusal.is_none() && links::unlink(program, old);
                    } else if hit.is_none_or(|hit| matches!(hit, Hit::Note(_))) && view.rest.contains(at) {
                        self.ask = Some(Ask::wired(at, (pin, own), program, work.language));
                    }
                }
                Hold::Move(..) if travelled && by != [0.0; 2] => {
                    std::mem::swap(program, &mut seen);
                    self.net.picked = picked;
                    if let (Some(into), [own]) = (landing, &self.net.picked[..]) {
                        self.net.room = links::insert(program, into.seat(), *own);
                    }
                    changed = true;
                }
                Hold::Bend(..) | Hold::Note(..) | Hold::Corner(..) if travelled => {
                    std::mem::swap(program, &mut seen);
                    changed = true;
                }
                _ => {}
            }
        }
        if ui.over(view.rest) && ui.right_clicked() {
            self.net_menu(program, hit, (at, own), |key| work.t(key));
        }
        if let Some(into) = landing.filter(|_| self.drag.is_some()) {
            self.landing = Some(into.seat());
        }
        self.chosen = match self.net.picked[..] {
            [at] => links::find(program, at),
            _ => None,
        };
        changed
    }
}

pub fn pin_child(program: &Program, into: Pin) -> Seated {
    match into {
        Pin::Slot(..) => links::source(program, into).map_or(into.seat(), Pin::seat),
        _ => into.seat(),
    }
}

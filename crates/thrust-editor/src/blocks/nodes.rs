pub mod acts;
pub mod links;
pub mod map;
pub mod menu;
pub mod net;
pub mod place;

use super::canvas::{Canvas, ink_of_block, ink_of_type, kind_among};
use super::shapes::Shape;
use super::tree::{is_event, is_value};
use crate::words::{Language, blocks as speech};
use links::{Pin, Seated};
use std::collections::HashMap;
use thrust_play_build::blocks::{Block, Fill, Form, Program};
use thrust_ui::{Color, Icon, Rect, Theme, mix, with_alpha};

pub const HEAD: f32 = 26.0;
pub const LINE: f32 = 27.0;
pub const APART: f32 = 46.0;
pub const UNDER: f32 = 22.0;
const REACH: f32 = 13.0;
const STEPS: usize = 24;
const LIT: Color = [255, 226, 90, 255];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Pin(Pin),
    Slot(Seated, usize),
    Fold(Seated),
    Node(Seated),
    Bend(Seated, usize),
    Wire(Pin),
    Note(usize),
    Corner(usize),
}

pub struct Card<'a> {
    pub block: &'a Block,
    pub at: Seated,
    pub size: [f32; 2],
}

pub struct Wire<'a> {
    pub from: Pin,
    pub to: Pin,
    pub ink: Color,
    pub child: &'a Block,
    pub points: Vec<[f32; 2]>,
}

#[derive(Default)]
pub struct Graph<'a> {
    pub cards: Vec<Card<'a>>,
    pub wires: Vec<Wire<'a>>,
    index: HashMap<[u32; 2], usize>,
}

pub struct Mood<'a> {
    pub picked: &'a [Seated],
    pub held: Option<Pin>,
    pub near: Option<Pin>,
    pub lit: Option<Pin>,
}

fn title(language: Language, block: &Block) -> String {
    if block.is.words.split('%').all(|piece| piece.trim().is_empty()) {
        speech::name(language, "value").to_owned()
    } else {
        speech::title(language, block.is)
    }
}

fn label(language: Language, block: &Block, slot: usize) -> &str {
    let words = speech::piece(language, block, slot);
    if words.is_empty() {
        speech::name(language, "value")
    } else {
        words
    }
}

fn arm_name(language: Language, block: &Block, arm: usize) -> &'static str {
    let name = match (block.is.form, arm) {
        (Form::Wrap(names), arm) if arm > 0 => names[arm],
        _ => "do",
    };
    speech::name(language, name)
}

fn row(line: usize) -> f32 {
    HEAD + LINE * (line as f32 + 0.5) + 2.0
}

pub fn far_from(points: &[[f32; 2]], [x, y]: [f32; 2]) -> f32 {
    let pairs = points.windows(2);
    let all = pairs.map(|pair| {
        let [a, b] = [pair[0], pair[1]];
        let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
        let long = (dx * dx + dy * dy).max(1e-6);
        let part = (((x - a[0]) * dx + (y - a[1]) * dy) / long).clamp(0.0, 1.0);
        (a[0] + dx * part - x).hypot(a[1] + dy * part - y)
    });
    all.fold(f32::MAX, f32::min)
}

fn cross(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

pub fn cuts(one: &[[f32; 2]], two: &[[f32; 2]]) -> bool {
    one.windows(2).any(|a| {
        two.windows(2).any(|b| {
            let first = cross(a[0], a[1], b[0]) * cross(a[0], a[1], b[1]);
            let second = cross(b[0], b[1], a[0]) * cross(b[0], b[1], a[1]);
            first < 0.0 && second <= 0.0
        })
    })
}

pub fn strand(stops: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut points = Vec::with_capacity(stops.len() * STEPS);
    for pair in stops.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let bend = ((b[0] - a[0]).abs() * 0.5).clamp(18.0, 120.0);
        let bend = bend.min((b[0] - a[0]).hypot(b[1] - a[1]) * 0.6);
        points.extend((0..=STEPS).map(|step| {
            let part = step as f32 / STEPS as f32;
            let rest = 1.0 - part;
            let [first, second] = [3.0 * rest * rest * part, 3.0 * rest * part * part];
            let [start, end] = [rest * rest * rest, part * part * part];
            [
                a[0] * start + (a[0] + bend) * first + (b[0] - bend) * second + b[0] * end,
                a[1] * (start + first) + b[1] * (second + end),
            ]
        }));
    }
    points
}

impl Card<'_> {
    pub fn rect(&self) -> Rect {
        Rect::new(self.at[0], self.at[1], self.size[0], self.size[1])
    }

    pub fn pins(&self) -> Vec<Pin> {
        let (at, block) = (self.at, self.block);
        let mut pins = Vec::new();
        if is_value(block) {
            pins.push(Pin::Value(at));
        } else {
            if !is_event(block) {
                pins.push(Pin::Into(at));
            }
            if block.is.form != Form::End {
                pins.push(Pin::Next(at));
            }
        }
        let slots = block.kinds().enumerate();
        let open = slots.filter(|(_, slot)| slot.takes_blocks());
        pins.extend(open.map(|(index, _)| Pin::Slot(at, index)));
        pins.extend((0..block.arms.len()).map(|arm| Pin::Arm(at, arm)));
        pins
    }

    pub fn point(&self, pin: Pin) -> [f32; 2] {
        let [x, y] = self.at;
        let high = |line: usize| {
            if self.block.seat.folded {
                HEAD * 0.5
            } else {
                row(line)
            }
        };
        match pin {
            Pin::Into(_) => [x, y + HEAD * 0.5],
            Pin::Next(_) | Pin::Value(_) => [x + self.size[0], y + HEAD * 0.5],
            Pin::Slot(_, slot) => [x, y + high(slot)],
            Pin::Arm(_, arm) => [x + self.size[0], y + high(self.block.slots.len() + arm)],
        }
    }
}

impl<'a> Graph<'a> {
    pub fn of(canvas: &mut Canvas, program: &'a Program) -> Self {
        let mut graph = Self::default();
        links::each(program, |_, block| {
            let Some(at) = block.seat.at else { return };
            graph.index.insert(at.map(f32::to_bits), graph.cards.len());
            graph.cards.push(Card {
                block,
                at,
                size: canvas.own_size(block),
            });
        });
        for stack in &program.stacks {
            graph.chain(canvas, &stack.blocks, None);
        }
        graph
    }

    pub fn card(&self, at: Seated) -> Option<&Card<'a>> {
        self.cards.get(*self.index.get(&at.map(f32::to_bits))?)
    }

    pub fn point(&self, pin: Pin) -> Option<[f32; 2]> {
        Some(self.card(pin.seat())?.point(pin))
    }

    pub fn ink(&self, canvas: &Canvas, pin: Pin) -> Color {
        let Some(card) = self.card(pin.seat()) else {
            return Theme::text();
        };
        match pin {
            Pin::Slot(_, slot) => ink_of_type(card.block.slot(slot).wants()),
            Pin::Value(_) => ink_of_type(kind_among(card.block, &canvas.kinds)),
            _ => Theme::text(),
        }
    }

    fn wire(&mut self, canvas: &Canvas, from: Pin, to: Pin, child: &'a Block) {
        let (Some(start), Some(end)) = (self.point(from), self.point(to)) else {
            return;
        };
        let mut stops = vec![start];
        stops.extend(&child.seat.bends);
        stops.push(end);
        let ink = self.ink(canvas, from);
        self.wires.push(Wire {
            from,
            to,
            ink,
            child,
            points: strand(&stops),
        });
    }

    fn chain(&mut self, canvas: &Canvas, blocks: &'a [Block], from: Option<Pin>) {
        let mut from = from;
        for block in blocks {
            let Some(at) = block.seat.at else { continue };
            if let Some(from) = from {
                self.wire(canvas, from, Pin::Into(at), block);
            }
            self.values(canvas, block, at);
            for (arm, inner) in block.arms.iter().enumerate() {
                self.chain(canvas, inner, Some(Pin::Arm(at, arm)));
            }
            from = Some(Pin::Next(at));
        }
    }

    fn values(&mut self, canvas: &Canvas, block: &'a Block, at: Seated) {
        for (index, fill) in block.slots.iter().enumerate() {
            if let Fill::Block(inner) = fill
                && let Some(own) = inner.seat.at
            {
                self.wire(canvas, Pin::Value(own), Pin::Slot(at, index), inner);
                self.values(canvas, inner, own);
            }
        }
    }

    pub fn is_joined(&self, pin: Pin) -> bool {
        self.wires.iter().any(|wire| wire.from == pin || wire.to == pin)
    }

    pub fn bounds(&self) -> Option<Rect> {
        let mut cards = self.cards.iter().map(Card::rect);
        let first = cards.next()?;
        let whole = cards.fold(
            [first.x, first.y, first.right(), first.bottom()],
            |[a, b, c, d], own| {
                [
                    a.min(own.x),
                    b.min(own.y),
                    c.max(own.right()),
                    d.max(own.bottom()),
                ]
            },
        );
        Some(Rect::new(
            whole[0],
            whole[1],
            whole[2] - whole[0],
            whole[3] - whole[1],
        ))
    }
}

pub fn tall(block: &Block) -> f32 {
    let lines = block.slots.len() + block.arms.len();
    let tail = if lines > 0 { 6.0 } else { 0.0 };
    HEAD + lines as f32 * LINE + tail
}

impl Canvas<'_> {
    pub fn own_size(&mut self, block: &Block) -> [f32; 2] {
        let mut wide = self.width(&title(self.language, block)) + 58.0;
        if block.seat.folded {
            return [wide.max(112.0), HEAD];
        }
        for (index, (slot, fill)) in block.kinds().zip(&block.slots).enumerate() {
            let value = match fill {
                Fill::Plain(text) => self.literal_width(slot, text),
                Fill::Block(_) => 20.0,
            };
            wide = wide.max(self.width(label(self.language, block, index)) + value + 44.0);
        }
        [wide.max(112.0), tall(block)]
    }

    pub fn strand(&mut self, points: &[[f32; 2]], wide: f32, ink: Color) {
        let points: Vec<_> = points.iter().map(|at| self.point(*at)).collect();
        self.ui.draw.path(&points, wide * self.zoom.max(0.6), ink);
    }

    fn pin(&mut self, graph: &Graph, pin: Pin, at: [f32; 2], mood: &Mood) {
        let size = self.zoom;
        let [x, y] = self.point(at);
        let fits = mood.held.is_none_or(|held| {
            held == pin
                || (held.gives() != pin.gives()
                    && held.is_flow() == pin.is_flow()
                    && held.seat() != pin.seat())
        });
        let ink = graph.ink(self, pin);
        let ink = if fits {
            ink
        } else {
            mix(ink, Theme::raised(), 0.75)
        };
        let near = mood.near == Some(pin);
        if near || (mood.held.is_some() && fits) {
            let wide = if near { 11.0 } else { 8.0 };
            self.ui
                .draw
                .dot([x, y], wide * size, with_alpha(ink, if near { 130 } else { 60 }));
        }
        let joined = graph.is_joined(pin);
        if pin.is_flow() {
            let arrow = |side: f32| {
                [
                    [x - side * 0.7, y - side],
                    [x + side, y],
                    [x - side * 0.7, y + side],
                ]
            };
            self.ui.draw.triangle(arrow(7.0 * size), Theme::ground());
            self.ui.draw.triangle(arrow(5.4 * size), ink);
            if !joined {
                self.ui.draw.triangle(arrow(2.8 * size), Theme::ground());
            }
        } else {
            self.ui.draw.dot([x, y], 5.8 * size, Theme::ground());
            self.ui.draw.dot([x, y], 4.4 * size, ink);
            if !joined {
                self.ui.draw.dot([x, y], 2.3 * size, Theme::ground());
            }
        }
    }

    pub fn card(&mut self, graph: &Graph, card: &Card, mood: &Mood, hits: &mut Vec<(Rect, Hit)>) {
        let (block, at) = (card.block, card.at);
        let [x, y] = at;
        let [wide, high] = card.size;
        let rect = self.rect(x, y, wide, high);
        if !self.seen(rect.inset(-14.0, -14.0)) {
            return;
        }
        let round = 7.0 * self.zoom;
        let ink = self.tint(ink_of_block(block.is));
        let picked = mood.picked.contains(&at);
        self.ui.draw.shadow(rect, round, 9.0 * self.zoom);
        self.ui.draw.fill(rect, round, Theme::raised());
        self.ui.draw.fill(self.rect(x, y, wide, HEAD), round, ink);
        if !block.seat.folded && high > HEAD {
            let low = self.rect(x, y + HEAD - 8.0, wide, 8.0);
            self.ui.draw.fill(low, 0.0, ink);
        }
        self.glow(rect, Shape::Soft, block);
        let edge = if picked {
            Theme::accent()
        } else {
            with_alpha(ink, 170)
        };
        let thick = if picked { 2.5 } else { 1.0 };
        self.ui.draw.frame(rect, round, thick, edge);
        self.words(&title(self.language, block), x + 15.0, y + HEAD * 0.5, [255; 4]);
        hits.push((rect, Hit::Node(at)));
        if !block.slots.is_empty() || !block.arms.is_empty() {
            let sign = if block.seat.folded {
                Icon::Right
            } else {
                Icon::Down
            };
            let place = self.rect(x + wide - 33.0, y + 4.0, 18.0, 18.0);
            let ink = if self.ui.over(place) { 255 } else { 150 };
            self.ui
                .icon(sign, place.center(), 9.0 * self.zoom, [255, 255, 255, ink]);
            hits.push((place, Hit::Fold(at)));
        }
        if !block.seat.folded {
            for (index, fill) in block.slots.iter().enumerate() {
                let middle = y + row(index);
                let name = label(self.language, block, index);
                self.words(name, x + 14.0, middle, Theme::soft());
                if let Fill::Plain(text) = fill {
                    let after = x + 14.0 + self.width(name) + 8.0;
                    let place = self.literal(block.slot(index), text, after, middle, block.is.group);
                    hits.push((place, Hit::Slot(at, index)));
                }
            }
            for arm in 0..block.arms.len() {
                let name = arm_name(self.language, block, arm);
                let left = x + wide - 14.0 - self.width(name);
                self.words(name, left, y + row(block.slots.len() + arm), Theme::text());
            }
        }
        for pin in card.pins() {
            let hidden = block.seat.folded && matches!(pin, Pin::Slot(..) | Pin::Arm(..));
            let place = card.point(pin);
            if !hidden || graph.is_joined(pin) {
                self.pin(graph, pin, place, mood);
            }
            if !hidden {
                let [x, y] = place;
                let side = REACH * 2.0;
                hits.push((self.rect(x - REACH, y - REACH, side, side), Hit::Pin(pin)));
            }
        }
    }

    pub fn graph(&mut self, graph: &Graph, mood: &Mood) -> Vec<(Rect, Hit)> {
        let mut hits = Vec::new();
        for wire in &graph.wires {
            let live = self.running.iter().any(|own| std::ptr::eq(*own, wire.child));
            let lit = mood.lit == Some(wire.to);
            let thick = if wire.from.is_flow() { 2.6 } else { 2.0 };
            self.strand(&wire.points, thick + 2.5, with_alpha(Theme::ground(), 200));
            let ink = match (lit, live) {
                (true, _) => Theme::accent(),
                (_, true) => LIT,
                _ => wire.ink,
            };
            self.strand(&wire.points, if lit { 5.0 } else { thick }, ink);
            for (index, bend) in wire.child.seat.bends.iter().enumerate() {
                let own = wire.child.seat.at.unwrap_or_default();
                let place = self.rect(bend[0] - 8.0, bend[1] - 8.0, 16.0, 16.0);
                let over = self.ui.over(place);
                let size = if over { 7.0 } else { 5.0 };
                self.ui.draw.dot(place.center(), size * self.zoom, ink);
                hits.push((place, Hit::Bend(own, index)));
            }
        }
        let (top, rest): (Vec<_>, Vec<_>) = graph
            .cards
            .iter()
            .partition(|card| mood.picked.contains(&card.at));
        for card in rest.into_iter().chain(top) {
            self.card(graph, card, mood, &mut hits);
        }
        hits
    }

    pub fn loose(&mut self, block: &Block) -> [f32; 2] {
        let mut block = block.clone();
        block.walk_mut(&mut |block| block.seat = thrust_play_build::blocks::Seat::default());
        block.seat.at = Some([0.0; 2]);
        let size = self.own_size(&block);
        let card = Card {
            block: &block,
            at: [0.0; 2],
            size,
        };
        let mood = Mood {
            picked: &[],
            held: None,
            near: None,
            lit: None,
        };
        self.card(&Graph::default(), &card, &mood, &mut Vec::new());
        size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wire_is_hit_and_cut_where_it_runs() {
        let points = strand(&[[0.0, 0.0], [100.0, 0.0], [200.0, 80.0]]);
        assert!(far_from(&points, [50.0, 3.0]) < 3.1);
        assert!(far_from(&points, [100.0, 60.0]) > 20.0);
        assert!(cuts(&points, &[[50.0, -10.0], [50.0, 10.0]]));
        assert!(!cuts(&points, &[[50.0, 5.0], [50.0, 30.0]]));
    }
}

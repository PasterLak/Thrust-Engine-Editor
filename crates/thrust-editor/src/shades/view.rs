use super::graph::{Graph, Node};
use super::kinds::{Group, KINDS, Kind, OUTPUT, OWN, Type, VALUES, WHOLE, Wants};
use crate::blocks::nodes::strand;
use crate::words::{Language, find};
use thrust_ui::{Color, Icon, Rect, Theme, Ui, mix, with_alpha};

pub const WIDE: f32 = 172.0;
pub const HEAD: f32 = 25.0;
pub const ROW: f32 = 22.0;
pub const PICTURE: f32 = 106.0;
const EDGE: f32 = 8.0;
const LETTER: f32 = 12.0;
const LEAST: f32 = 0.36;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    Out(u32, usize),
    In(u32, usize),
}

impl End {
    pub fn node(self) -> u32 {
        match self {
            Self::Out(id, _) | Self::In(id, _) => id,
        }
    }
}

pub struct Card {
    pub id: u32,
    pub rect: Rect,
    pub ins: Vec<[f32; 2]>,
    pub outs: Vec<[f32; 2]>,
    pub picture: Option<Rect>,
    pub pick: Option<Rect>,
    pub word: Option<Rect>,
}

pub struct Pen<'a> {
    pub ui: &'a mut Ui,
    pub origin: [f32; 2],
    pub zoom: f32,
    pub language: Language,
}

pub fn ink_of(group: Group) -> Color {
    match group {
        Group::Input => [224, 82, 96, 255],
        Group::Value => [120, 134, 156, 255],
        Group::Pattern => [214, 128, 52, 255],
        Group::Math => [64, 142, 218, 255],
        Group::Vector => [124, 104, 226, 255],
        Group::Color => [196, 170, 58, 255],
        Group::Surface => [68, 170, 104, 255],
    }
}

pub fn ink_of_type(kind: Type, color: bool) -> Color {
    match kind {
        Type::One => [172, 180, 192, 255],
        Type::Two => [92, 204, 196, 255],
        Type::Three if color => [232, 202, 72, 255],
        Type::Three => [140, 122, 240, 255],
    }
}

pub fn ink_of_end(graph: &Graph, end: End) -> Color {
    let Some(node) = graph.node(end.node()) else {
        return Theme::soft();
    };
    match end {
        End::Out(_, out) => {
            let out = &node.kind.outs[out];
            ink_of_type(out.gives, matches!(out.name, "color" | "glow"))
        }
        End::In(_, input) => {
            let wants = node.kind.ins[input].wants;
            ink_of_type(wants.kind(), wants == Wants::Color)
        }
    }
}

pub fn title(language: Language, kind: &Kind) -> &'static str {
    let key = format!("shade.{}", kind.id);
    find(language, &key).unwrap_or(kind.id)
}

pub fn socket(language: Language, name: &'static str) -> &'static str {
    find(language, &format!("sock.{name}")).unwrap_or(name)
}

pub fn choice(language: Language, name: &'static str) -> &'static str {
    find(language, &format!("pick.{name}")).unwrap_or(name)
}

pub fn shown() -> impl Iterator<Item = &'static Kind> {
    KINDS.iter().filter(|kind| ![OUTPUT, WHOLE].contains(&kind.id))
}

pub fn card(node: &Node) -> Card {
    let [x, y] = node.at;
    let count = [node.kind.ins.len(), node.kind.outs.len()];
    if node.shut {
        let spread = |count: usize, index: usize| {
            y + HEAD * 0.5 + (index as f32 - (count as f32 - 1.0) * 0.5) * (HEAD * 0.7 / count.max(1) as f32)
        };
        return Card {
            id: node.id,
            rect: Rect::new(x, y, WIDE, HEAD),
            ins: (0..count[0]).map(|index| [x, spread(count[0], index)]).collect(),
            outs: (0..count[1])
                .map(|index| [x + WIDE, spread(count[1], index)])
                .collect(),
            picture: None,
            pick: None,
            word: None,
        };
    }
    let mut at = y + HEAD + 5.0;
    let mut row = |high: f32| {
        at += high;
        at - high
    };
    let outs = (0..count[1]).map(|_| [x + WIDE, row(ROW) + ROW * 0.5]).collect();
    let line = |y: f32, high: f32| Rect::new(x + EDGE, y, WIDE - EDGE * 2.0, high);
    let picture = (node.kind.id != OUTPUT).then(|| line(row(PICTURE + 6.0) + 1.0, PICTURE));
    let pick = (!node.kind.picks.is_empty()).then(|| line(row(ROW + 2.0) + 1.0, ROW - 2.0));
    let worded = VALUES.contains(&node.kind.id) || node.kind.id == OWN;
    let word = worded.then(|| line(row(ROW + 2.0) + 1.0, ROW - 2.0));
    let ins = (0..count[0]).map(|_| [x, row(ROW) + ROW * 0.5]).collect();
    Card {
        id: node.id,
        rect: Rect::new(x, y, WIDE, at + 6.0 - y),
        ins,
        outs,
        picture,
        pick,
        word,
    }
}

impl Card {
    pub fn point(&self, end: End) -> [f32; 2] {
        let found = match end {
            End::Out(_, index) => self.outs.get(index),
            End::In(_, index) => self.ins.get(index),
        };
        found.copied().unwrap_or([self.rect.x, self.rect.y])
    }

    pub fn boxes(&self, node: &Node, input: usize) -> Vec<Rect> {
        let wants = node.kind.ins[input].wants;
        let [x, y] = self.ins[input];
        let line = Rect::new(x + EDGE, y - ROW * 0.5 + 1.0, WIDE - EDGE * 2.0, ROW - 2.0);
        match wants {
            Wants::Place | Wants::Flat | Wants::Normal => Vec::new(),
            Wants::Number | Wants::Share => vec![line],
            Wants::Color => vec![Rect::new(line.right() - 74.0, line.y, 74.0, line.h)],
            Wants::Pair | Wants::Vector => {
                let count = wants.kind().count();
                let wide = 37.0;
                let left = line.right() - count as f32 * wide - (count as f32 - 1.0) * 2.0;
                (0..count)
                    .map(|index| Rect::new(left + index as f32 * (wide + 2.0), line.y, wide, line.h))
                    .collect()
            }
        }
    }
}

pub fn wire_points(cards: &[Card], from: End, to: End) -> Option<Vec<[f32; 2]>> {
    let of = |end: End| Some(cards.iter().find(|card| card.id == end.node())?.point(end));
    Some(strand(&[of(from)?, of(to)?]))
}

pub fn bounds(cards: &[Card], only: &[u32]) -> Option<Rect> {
    let some = cards.iter().any(|card| only.contains(&card.id));
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for card in cards.iter().filter(|card| !some || only.contains(&card.id)) {
        low = [low[0].min(card.rect.x), low[1].min(card.rect.y)];
        high = [high[0].max(card.rect.right()), high[1].max(card.rect.bottom())];
    }
    (low[0] <= high[0]).then(|| Rect::new(low[0], low[1], high[0] - low[0], high[1] - low[1]))
}

pub fn shown_color(color: [f32; 3]) -> Color {
    let most = color.into_iter().fold(1.0, f32::max);
    crate::colors::ink(to_screen(color.map(|side| side / most)))
}

pub fn to_screen(color: [f32; 3]) -> [f32; 3] {
    color.map(|side| side.max(0.0).powf(1.0 / 2.2))
}

pub fn from_screen(color: [f32; 3]) -> [f32; 3] {
    color.map(|side| (side.max(0.0).powf(2.2) * 10_000.0).round() / 10_000.0)
}

pub struct Mood<'a> {
    pub picked: &'a [u32],
    pub held: Option<End>,
    pub near: Option<End>,
    pub watched: Option<u32>,
    pub broken: &'a [(u32, String)],
}

impl Pen<'_> {
    pub fn point(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.origin[0] + x * self.zoom, self.origin[1] + y * self.zoom]
    }

    pub fn rect(&self, rect: Rect) -> Rect {
        let [x, y] = self.point([rect.x, rect.y]);
        Rect::new(x, y, rect.w * self.zoom, rect.h * self.zoom)
    }

    pub fn words(&mut self, rect: Rect, text: &str, ink: Color, share: f32) {
        if self.zoom >= LEAST {
            let place = self.rect(rect);
            self.ui.draw.label(place, text, LETTER * self.zoom, ink, share);
        }
    }

    pub fn wire(&mut self, points: &[[f32; 2]], wide: f32, ink: Color) {
        let points: Vec<_> = points.iter().map(|at| self.point(*at)).collect();
        self.ui.draw.path(&points, wide * self.zoom.max(0.6), ink);
    }

    fn pin(&mut self, graph: &Graph, end: End, at: [f32; 2], mood: &Mood) {
        let [x, y] = self.point(at);
        let joined = graph.wires.iter().any(|wire| match end {
            End::Out(id, out) => wire.from == (id, out),
            End::In(id, input) => wire.to == (id, input),
        });
        let fits = mood.held.is_none_or(|held| {
            let across = matches!(held, End::Out(..)) != matches!(end, End::Out(..));
            held == end || (across && held.node() != end.node())
        });
        let ink = ink_of_end(graph, end);
        let ink = if fits {
            ink
        } else {
            mix(ink, Theme::raised(), 0.75)
        };
        let near = mood.near == Some(end);
        if near || (mood.held.is_some() && fits) {
            let wide = if near { 11.0 } else { 8.0 };
            let glow = with_alpha(ink, if near { 130 } else { 60 });
            self.ui.draw.dot([x, y], wide * self.zoom, glow);
        }
        self.ui.draw.dot([x, y], 5.8 * self.zoom, Theme::ground());
        self.ui.draw.dot([x, y], 4.4 * self.zoom, ink);
        if !joined {
            self.ui.draw.dot([x, y], 2.3 * self.zoom, Theme::ground());
        }
    }

    pub fn card(&mut self, graph: &Graph, node: &Node, card: &Card, cell: Option<[u32; 4]>, mood: &Mood) {
        let place = self.rect(card.rect);
        let radius = 7.0 * self.zoom;
        let picked = mood.picked.contains(&node.id);
        let broken = mood.broken.iter().any(|(id, _)| *id == node.id);
        let own = ink_of(node.kind.group);
        self.ui.draw.shadow(place, radius, 8.0 * self.zoom);
        let fill = if node.off {
            Theme::ground()
        } else {
            Theme::raised()
        };
        self.ui.draw.fill(place, radius, fill);
        let mut head = card.rect;
        let head = head.take_top(HEAD);
        let bar = self.rect(head);
        let shade = mix(own, Theme::panel(), if node.off { 0.8 } else { 0.35 });
        self.ui.draw.fill(bar, radius, shade);
        if !node.shut {
            let low = Rect::new(bar.x, bar.bottom() - radius, bar.w, radius);
            self.ui.draw.fill(low, 0.0, shade);
        }
        let (ink, wide) = if broken {
            (Theme::bad(), 2.0)
        } else if picked {
            (Theme::accent(), 2.0)
        } else {
            (Theme::edge(), 1.0)
        };
        self.ui.draw.frame(place, radius, wide, ink);
        let mut line = head.inset(9.0, 0.0);
        if mood.watched == Some(node.id) && self.zoom >= LEAST {
            let mark = self.rect(line.take_right(18.0));
            self.ui.icon(Icon::Eye, mark.center(), 13.0 * self.zoom, [255; 4]);
        }
        let named = node.is_setting() && !node.name.is_empty();
        let text = if named {
            node.name.as_str()
        } else {
            title(self.language, node.kind)
        };
        self.words(line, text, [255, 255, 255, if node.off { 120 } else { 240 }], 0.0);
        if !node.shut {
            self.inner(graph, node, card, cell);
        }
        for (index, at) in card.outs.iter().enumerate() {
            self.pin(graph, End::Out(node.id, index), *at, mood);
        }
        for (index, at) in card.ins.iter().enumerate() {
            self.pin(graph, End::In(node.id, index), *at, mood);
        }
    }

    fn inner(&mut self, graph: &Graph, node: &Node, card: &Card, cell: Option<[u32; 4]>) {
        let language = self.language;
        let line = |y: f32| {
            Rect::new(
                card.rect.x + EDGE + 4.0,
                y - ROW * 0.5,
                WIDE - EDGE * 2.0 - 8.0,
                ROW,
            )
        };
        for (out, at) in node.kind.outs.iter().zip(&card.outs) {
            self.words(line(at[1]), socket(language, out.name), Theme::soft(), 1.0);
        }
        if let Some(picture) = card.picture {
            let place = self.rect(picture);
            self.ui.draw.fill(place, 4.0 * self.zoom, Theme::ground());
            if let Some(cell) = cell {
                self.ui.draw.baked(place, 4.0 * self.zoom, cell);
            }
        }
        if let (Some(pick), Some((name, _))) = (card.pick, node.kind.picks.get(node.pick)) {
            let place = self.rect(pick);
            self.ui.draw.fill(place, 4.0 * self.zoom, Theme::field());
            self.words(pick.inset(7.0, 0.0), choice(language, name), Theme::text(), 0.0);
            let mut end = place;
            let mark = end.take_right(18.0 * self.zoom).center();
            self.ui.icon(Icon::Down, mark, 9.0 * self.zoom, Theme::soft());
        }
        if let Some(word) = card.word {
            let text = if node.kind.id == OWN {
                &node.code
            } else {
                &node.name
            };
            let hint = if node.kind.id == OWN {
                "sock.formula"
            } else {
                "sock.setting"
            };
            let place = self.rect(word);
            self.ui.draw.fill(place, 4.0 * self.zoom, Theme::field());
            let (text, ink) = if text.is_empty() {
                (find(language, hint).unwrap_or_default(), Theme::faint())
            } else {
                (text.as_str(), Theme::text())
            };
            self.words(word.inset(7.0, 0.0), text, ink, 0.0);
        }
        for (index, (input, at)) in node.kind.ins.iter().zip(&card.ins).enumerate() {
            let wired = graph.source(node.id, index).is_some();
            if wired || input.wants.is_given() {
                self.words(line(at[1]), socket(language, input.name), Theme::soft(), 0.0);
                continue;
            }
            self.value(node, index, card);
        }
    }

    fn value(&mut self, node: &Node, index: usize, card: &Card) {
        let input = &node.kind.ins[index];
        let value = node.values[index];
        let name = socket(self.language, input.name);
        let boxes = card.boxes(node, index);
        let y = card.ins[index][1];
        let line = Rect::new(
            card.rect.x + EDGE + 4.0,
            y - ROW * 0.5,
            WIDE - EDGE * 2.0 - 8.0,
            ROW,
        );
        let round = 4.0 * self.zoom;
        for (side, place) in boxes.iter().enumerate() {
            let shown = self.rect(*place);
            if input.wants == Wants::Color {
                self.ui.draw.fill(shown, round, shown_color(value));
                self.ui
                    .draw
                    .frame(shown, round, 1.0, with_alpha(Theme::text(), 60));
                continue;
            }
            let over = self.ui.over(shown);
            let ink = if over { Theme::hover() } else { Theme::field() };
            self.ui.draw.fill(shown, round, ink);
            if input.wants == Wants::Share {
                let part = value[0].clamp(0.0, 1.0);
                let bar = Rect::new(shown.x, shown.y, shown.w * part, shown.h);
                self.ui.draw.fill(bar, round, with_alpha(Theme::accent(), 80));
            }
            let text = thrust_ui::tidy(f64::from(value[side]));
            let single = boxes.len() == 1;
            let inner = place.inset(if single { 7.0 } else { 2.0 }, 0.0);
            self.words(inner, &text, Theme::text(), if single { 1.0 } else { 0.5 });
        }
        self.words(line, name, Theme::soft(), 0.0);
    }
}

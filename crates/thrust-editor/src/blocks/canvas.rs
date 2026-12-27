use super::shapes::{Shape, edge_of, shape_of_slot};
use super::tree::{Ref, Spot};
use thrust_play_build::blocks::{Block, Fill, Form, Group, Program, Slot, Type, color};
use thrust_ui::{Color, Icon, Rect, Theme, Ui, mix, with_alpha};

pub const LETTERS: f32 = 13.0;
const WHITE: Color = [255, 255, 255, 255];
const LIT: Color = [255, 226, 90, 255];
const INK: Color = [32, 34, 42, 255];

#[derive(Clone, PartialEq, Debug)]
pub enum What {
    Block(Ref),
    Slot(Ref, usize),
    Pin(Spot),
    More(Spot),
}

pub struct Socket {
    pub place: Rect,
    pub spot: Spot,
    pub slot: Option<Slot>,
}

pub struct Canvas<'a> {
    pub ui: &'a mut Ui,
    pub origin: [f32; 2],
    pub zoom: f32,
    pub hits: Vec<(Rect, What)>,
    pub sockets: Vec<Socket>,
    pub chosen: Option<Ref>,
    pub running: Vec<*const Block>,
    pub kinds: Vec<(String, Type)>,
    pub ground: Color,
    pub hint: &'static str,
    pub ghost: Option<(Ref, usize)>,
    pub fade: bool,
}

pub fn ink_of(group: Group) -> Color {
    match group {
        Group::Events => [214, 158, 24, 255],
        Group::Motion => [66, 124, 232, 255],
        Group::Physics => [28, 150, 176, 255],
        Group::Looks => [136, 92, 232, 255],
        Group::Sound => [196, 76, 190, 255],
        Group::Control => [226, 118, 32, 255],
        Group::Sensing => [24, 142, 116, 255],
        Group::Math => [74, 156, 70, 255],
        Group::Data => [214, 74, 74, 255],
        Group::Own => [206, 72, 128, 255],
    }
}

pub fn ink_of_type(kind: Type) -> Color {
    match kind {
        Type::Number => [120, 200, 120, 255],
        Type::Text => [240, 150, 200, 255],
        Type::Flag => [240, 100, 90, 255],
        Type::List => [240, 180, 80, 255],
    }
}

pub fn paint_of(text: &str) -> Color {
    let [red, green, blue] = color(text).map(|side| (side * 255.0).round() as u8);
    [red, green, blue, 255]
}

pub fn is_list(slot: Slot) -> bool {
    !matches!(slot, Slot::Number(_) | Slot::Text(_) | Slot::Color(_))
}

pub fn shown(slot: Slot, text: &str) -> String {
    let plain = match slot {
        Slot::Flag if text.is_empty() => "yes?",
        _ if text.is_empty() && is_list(slot) => "choose",
        _ => text,
    };
    let short = plain
        .rsplit('/')
        .next()
        .filter(|_| matches!(slot, Slot::Picture | Slot::Sound));
    let plain = short.unwrap_or(plain);
    if plain.chars().count() > 24 {
        plain.chars().take(23).chain(['…']).collect()
    } else {
        plain.to_owned()
    }
}

impl<'a> Canvas<'a> {
    pub fn new(ui: &'a mut Ui, origin: [f32; 2], zoom: f32) -> Self {
        Self {
            ui,
            origin,
            zoom,
            hits: Vec::new(),
            sockets: Vec::new(),
            chosen: None,
            running: Vec::new(),
            kinds: Vec::new(),
            ground: Theme::ground(),
            hint: "",
            ghost: None,
            fade: false,
        }
    }

    pub fn knowing(mut self, program: &Program) -> Self {
        let known = program.variables.iter();
        self.kinds = known.map(|own| (own.name.clone(), own.kind)).collect();
        self
    }

    pub fn is_ghost(&self, at: &Ref) -> bool {
        self.ghost
            .as_ref()
            .is_some_and(|(first, count)| (0..*count).any(|index| first.moved(index) == *at))
    }

    pub fn tint(&self, ink: Color) -> Color {
        if self.fade {
            mix(ink, self.ground, 0.5)
        } else {
            ink
        }
    }

    pub fn point(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.origin[0] + x * self.zoom, self.origin[1] + y * self.zoom]
    }

    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let [left, top] = self.point([x, y]);
        Rect::new(left, top, w * self.zoom, h * self.zoom)
    }

    pub fn width(&mut self, text: &str) -> f32 {
        self.ui.draw.width(text, LETTERS)
    }

    pub fn words(&mut self, text: &str, x: f32, middle: f32, ink: Color) {
        let place = self.point([x, middle + LETTERS * 0.36]);
        self.ui.draw.text(text, place, LETTERS * self.zoom, ink);
    }

    pub fn seen(&self, rect: Rect) -> bool {
        let clip = self.ui.draw.clip();
        rect.right() > clip.x && rect.x < clip.right() && rect.bottom() > clip.y && rect.y < clip.bottom()
    }

    pub fn glow(&mut self, rect: Rect, shape: Shape, block: &Block) {
        if self.running.iter().any(|own| std::ptr::eq(*own, block)) {
            let wide = with_alpha(LIT, 90);
            self.frame_shape(rect.inset(-4.0, -4.0), shape, 4.0, wide);
            self.frame_shape(rect.inset(-1.5, -1.5), shape, 2.0, LIT);
        }
    }

    pub fn body(&mut self, rect: Rect, shape: Shape, block: &Block, at: &Ref) {
        let ink = self.tint(ink_of(block.is.group));
        self.fill_shape(rect, shape, ink);
        let edge = if self.fade {
            with_alpha(WHITE, 170)
        } else {
            edge_of(ink)
        };
        self.frame_shape(rect, shape, 1.0, edge);
        self.glow(rect, shape, block);
        if self.chosen.as_ref() == Some(at) {
            self.frame_shape(rect.inset(-1.5, -1.5), shape, 2.0, Theme::text());
        }
    }

    pub fn literal_width(&mut self, slot: Slot, text: &str) -> f32 {
        if let Slot::Color(_) = slot {
            return 34.0;
        }
        if slot == Slot::Flag && text.is_empty() {
            return 44.0;
        }
        let arrow = match slot {
            Slot::Flag => 26.0,
            _ if is_list(slot) => 14.0,
            _ => 0.0,
        };
        self.width(&shown(slot, text)).max(12.0) + 16.0 + arrow
    }

    pub fn literal(&mut self, slot: Slot, text: &str, x: f32, middle: f32, group: Group) -> Rect {
        let wide = self.literal_width(slot, text);
        let rect = self.rect(x, middle - 11.0, wide, 22.0);
        let shape = shape_of_slot(slot);
        let list = is_list(slot);
        let ground = match slot {
            Slot::Color(_) => paint_of(text),
            _ if list => mix(ink_of(group), [0, 0, 0, 255], 0.28),
            _ => WHITE,
        };
        let ground = self.tint(ground);
        self.fill_shape(rect, shape, ground);
        if self.ui.over(rect) {
            let ink = if list { WHITE } else { INK };
            self.frame_shape(rect, shape, 1.5, with_alpha(ink, 220));
        }
        if let Slot::Color(_) = slot {
            self.frame_shape(rect, shape, 1.5, WHITE);
            return rect;
        }
        let ink = if list { WHITE } else { INK };
        let empty = slot == Slot::Flag && text.is_empty();
        let lean = if slot == Slot::Flag { 7.0 } else { 0.0 };
        if !empty {
            self.words(&shown(slot, text), x + 8.0 + lean, middle, ink);
        }
        if list {
            let mark = if empty { wide * 0.5 } else { wide - 11.0 - lean };
            let mark = self.point([x + mark, middle]);
            self.ui.icon(Icon::Down, mark, 7.0 * self.zoom, WHITE);
        }
        rect
    }

    pub fn socket(&mut self, x: f32, y: f32, w: f32, spot: Spot) {
        let place = self.rect(x, y - 3.0, w, 6.0);
        if !self.fade {
            let slot = None;
            self.sockets.push(Socket { place, spot, slot });
        }
    }

    pub fn curve(&mut self, from: [f32; 2], to: [f32; 2], ink: Color, thick: f32) {
        let [a, b] = [self.point(from), self.point(to)];
        let bend = ((b[0] - a[0]).abs() * 0.5).clamp(18.0 * self.zoom, 120.0 * self.zoom);
        let points: Vec<_> = (0..=14)
            .map(|step| {
                let part = step as f32 / 14.0;
                let rest = 1.0 - part;
                let [first, second] = [3.0 * rest * rest * part, 3.0 * rest * part * part];
                let [start, end] = [rest * rest * rest, part * part * part];
                [
                    a[0] * start + (a[0] + bend) * first + (b[0] - bend) * second + b[0] * end,
                    a[1] * (start + first) + b[1] * (second + end),
                ]
            })
            .collect();
        self.ui.draw.path(&points, thick * self.zoom.max(0.6), ink);
    }
}

pub fn plain(fill: &Fill) -> Option<&str> {
    match fill {
        Fill::Plain(text) => Some(text),
        Fill::Block(_) => None,
    }
}

pub fn kind_among(block: &Block, kinds: &[(String, Type)]) -> Type {
    if block.is.id == "variable" {
        let name = block.slots.first().and_then(plain).unwrap_or_default();
        let known = kinds.iter().find(|(own, _)| own == name);
        return known.map_or(Type::Number, |(_, kind)| *kind);
    }
    match block.is.form {
        Form::Value(kind) => kind,
        _ => Type::Number,
    }
}

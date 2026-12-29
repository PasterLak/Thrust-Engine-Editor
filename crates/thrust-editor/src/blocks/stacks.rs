use super::canvas::{Canvas, Socket, What, ink_of_block, kind_among};
use super::shapes::{Shape, edge_of, shape_of};
use super::tree::{Ref, Spot, Step, is_event, is_value};
use crate::words::blocks as speech;
use thrust_play_build::blocks::{Block, Fill, Form, Program};
use thrust_ui::{Icon, Rect, Theme, mix, with_alpha};

const GAP: f32 = 6.0;
const PAD: f32 = 11.0;
const INDENT: f32 = 16.0;
pub const FOOT: f32 = 14.0;
pub const EMPTY: f32 = 32.0;
pub const ELSE: f32 = 28.0;
const HAT: f32 = 10.0;
const WHITE: [u8; 4] = [255; 4];

fn has_end(block: &Block) -> bool {
    !is_value(block) && block.is.form != Form::End
}

impl Canvas<'_> {
    fn head(&mut self, block: &Block) -> [f32; 2] {
        let mut wide = PAD * 2.0;
        let mut high = 22.0f32;
        let mut pieces = 0;
        for index in 0..=block.slots.len() {
            let words = speech::piece(self.language, block, index);
            if index > 0 {
                let [w, h] = match &block.slots[index - 1] {
                    Fill::Plain(text) => [self.literal_width(block.slot(index - 1), text), 22.0],
                    Fill::Block(inner) => self.measure(inner),
                };
                wide += w;
                high = high.max(h);
                pieces += 1;
            }
            if !words.is_empty() {
                wide += self.width(words);
                pieces += 1;
            }
        }
        wide += GAP * (pieces as f32 - 1.0).max(0.0);
        match block.is.form {
            Form::Value(_) if shape_of(kind_among(block, &self.kinds)) == Shape::Point => {
                [wide + 10.0, high + 8.0]
            }
            Form::Value(_) => [wide, high + 8.0],
            Form::Event => [wide.max(120.0), high + 14.0 + HAT],
            _ => [wide.max(96.0), high + 14.0],
        }
    }

    fn measure_list(&mut self, blocks: &[Block]) -> f32 {
        blocks.iter().map(|block| self.measure(block)[1]).sum()
    }

    pub fn measure(&mut self, block: &Block) -> [f32; 2] {
        let [wide, mut high] = self.head(block);
        for (index, arm) in block.arms.iter().enumerate() {
            high += self.measure_list(arm).max(EMPTY);
            high += if index + 1 < block.arms.len() { ELSE } else { FOOT };
        }
        [wide, high]
    }

    pub fn extent(&mut self, blocks: &[Block]) -> [f32; 2] {
        let mut size = [0.0f32, 0.0];
        for block in blocks {
            let [mut wide, high] = self.measure(block);
            for arm in &block.arms {
                wide = wide.max(INDENT + self.extent(arm)[0]);
            }
            size = [size[0].max(wide), size[1] + high];
        }
        size
    }

    pub fn block(&mut self, block: &Block, [x, y]: [f32; 2], at: &Ref) -> [f32; 2] {
        let was = self.fade;
        self.fade |= self.is_ghost(at);
        let [wide, head] = self.head(block);
        let [_, whole] = self.measure(block);
        let hat = if is_event(block) { HAT } else { 0.0 };
        let rect = self.rect(x, y + hat, wide, whole - hat);
        if hat > 0.0 {
            let ink = self.tint(ink_of_block(block.is));
            let cap = self.rect(x, y, 86.0, HAT * 2.6);
            self.ui.draw.fill(cap, 13.0 * self.zoom, ink);
        }
        let shape = match block.is.form {
            Form::Value(_) => shape_of(kind_among(block, &self.kinds)),
            _ => Shape::Soft,
        };
        if block.arms.is_empty() {
            self.body(rect, shape, block, at);
            self.hits.push((rect, What::Block(at.clone())));
        } else {
            self.wrap(block, [x, y], [wide, head, whole], at);
        }
        let middle = y + (head + hat) * 0.5;
        let lean = if shape == Shape::Point { 5.0 } else { 0.0 };
        let mut pen = x + PAD + lean;
        for index in 0..=block.slots.len() {
            let words = speech::piece(self.language, block, index);
            if index > 0 {
                let number = index - 1;
                let slot = block.slot(number);
                let place = match &block.slots[number] {
                    Fill::Plain(text) => {
                        let place = self.literal(slot, text, pen, middle, block.is.group);
                        self.hits.push((place, What::Slot(at.clone(), number)));
                        pen += place.w / self.zoom + GAP;
                        place
                    }
                    Fill::Block(inner) => {
                        let [w, h] = self.measure(inner);
                        let next = at.inside(Step::Slot(number));
                        self.block(inner, [pen, middle - h * 0.5], &next);
                        let place = self.rect(pen, middle - h * 0.5, w, h);
                        pen += w + GAP;
                        place
                    }
                };
                if slot.takes_blocks() && !self.fade {
                    let spot = Spot::Slot(at.clone(), number);
                    self.sockets.push(Socket {
                        place,
                        spot,
                        slot: Some(slot),
                    });
                }
            }
            if !words.is_empty() {
                let ink = self.tint(WHITE);
                self.words(words, pen, middle, ink);
                pen += self.width(words) + GAP;
            }
        }
        self.fade = was;
        [wide, whole]
    }

    fn wrap(&mut self, block: &Block, [x, y]: [f32; 2], [wide, head, whole]: [f32; 3], at: &Ref) {
        let ink = self.tint(ink_of_block(block.is));
        let edge = edge_of(ink);
        let mut parts: Vec<Rect> = vec![self.rect(x, y, wide, head)];
        let mut line = y + head;
        let mut arms = Vec::new();
        for (index, arm) in block.arms.iter().enumerate() {
            let high = self.measure_list(arm).max(EMPTY);
            arms.push((line, high));
            line += high;
            let last = index + 1 == block.arms.len();
            let thick = if last { FOOT } else { ELSE };
            parts.push(self.rect(x, line, wide, thick));
            line += thick;
        }
        let radius = 6.0 * self.zoom;
        let spine = self.rect(x, y, INDENT - 2.0, whole);
        self.ui.draw.fill(spine, radius, ink);
        self.ui.draw.frame(spine, radius, 1.0, edge);
        for part in &parts {
            self.ui.draw.frame(*part, radius, 1.0, edge);
            self.ui.draw.fill(part.inset(1.0, 1.0), radius, ink);
            self.hits.push((*part, What::Block(at.clone())));
        }
        self.ui.draw.fill(spine.inset(1.0, 3.0), radius, ink);
        self.hits.push((spine, What::Block(at.clone())));
        self.glow(parts[0], Shape::Soft, block);
        if self.chosen.as_ref() == Some(at) {
            for part in parts.iter().chain([&spine]) {
                self.ui
                    .draw
                    .frame(part.inset(-1.5, -1.5), 7.0, 2.0, Theme::text());
            }
            for part in &parts {
                self.ui.draw.fill(part.inset(1.0, 1.0), radius, ink);
            }
            self.ui.draw.fill(spine.inset(1.0, 3.0), radius, ink);
        }
        if let Form::Wrap(names) = block.is.form {
            for (name, part) in names.iter().skip(1).zip(parts.iter().skip(1)) {
                let middle = (part.center()[1] - self.origin[1]) / self.zoom;
                let white = self.tint(WHITE);
                self.words(speech::name(self.language, name), x + PAD, middle, white);
            }
        }
        for (index, (arm, (top, high))) in block.arms.iter().zip(arms).enumerate() {
            let first = at.inside(Step::Arm(index, 0));
            if arm.is_empty() {
                self.hollow([x + INDENT, top], high, &first);
                self.tooth(x + INDENT, top, ink, Some(edge));
            }
            self.links(arm, [x + INDENT, top], &first, Some(ink));
        }
    }

    fn hollow(&mut self, [x, y]: [f32; 2], high: f32, first: &Ref) {
        if self.hint.is_empty() || self.fade {
            return;
        }
        let wide = self.width(self.hint) + 34.0;
        let place = self.rect(x + 3.0, y + 5.0, wide, high - 9.0);
        let over = self.ui.over(place);
        let ink = with_alpha(Theme::text(), if over { 210 } else { 95 });
        self.ui
            .draw
            .fill(place, 5.0 * self.zoom, with_alpha(Theme::text(), 12));
        self.ui.draw.frame(place, 5.0 * self.zoom, 1.0, ink);
        let mark = self.point([x + 15.0, y + high * 0.5 + 0.5]);
        self.ui.icon(Icon::Plus, mark, 9.0 * self.zoom, ink);
        self.words(self.hint, x + 26.0, y + high * 0.5 + 0.5, ink);
        self.hits.push((place, What::More(Spot::Before(first.clone()))));
    }

    fn links(&mut self, blocks: &[Block], [x, mut y]: [f32; 2], first: &Ref, above: Option<[u8; 4]>) -> f32 {
        let mut above = above;
        for (index, block) in blocks.iter().enumerate() {
            let at = first.moved(index);
            self.socket(x, y, 130.0, Spot::Before(at.clone()));
            let high = self.block(block, [x, y], &at)[1];
            if !is_value(block) && !is_event(block) {
                let ink = above.unwrap_or(self.ground);
                self.tooth(x, y, ink, Some(edge_of(ink)));
            }
            y += high;
            let was = self.fade;
            self.fade |= self.is_ghost(&at);
            above = Some(self.tint(ink_of_block(block.is)));
            self.fade = was;
        }
        self.socket(x, y, 130.0, Spot::Before(first.moved(blocks.len())));
        if let (Some(last), Some(ink)) = (blocks.last(), above)
            && has_end(last)
        {
            self.tooth(x, y, ink, Some(edge_of(ink)));
        }
        y
    }

    pub fn chain(&mut self, blocks: &[Block], at: [f32; 2], first: &Ref) -> f32 {
        self.links(blocks, at, first, None)
    }

    pub fn stacks(&mut self, program: &Program) {
        for (number, stack) in program.stacks.iter().enumerate() {
            let low = self.chain(&stack.blocks, stack.at, &Ref::new(number, 0));
            if self.hint.is_empty() || !stack.blocks.last().is_some_and(has_end) {
                continue;
            }
            let [x, y] = [stack.at[0] + 24.0, low + 17.0];
            let place = self.rect(x - 9.0, y - 9.0, 18.0, 18.0);
            let over = self.ui.over(place);
            let ground = if over { Theme::accent() } else { Theme::raised() };
            let center = self.point([x, y]);
            self.ui
                .draw
                .dot(center, 8.0 * self.zoom, mix(self.ground, ground, 0.9));
            let ink = if over {
                Theme::on(Theme::accent())
            } else {
                Theme::soft()
            };
            self.ui.icon(Icon::Plus, center, 9.0 * self.zoom, ink);
            let next = Ref::new(number, stack.blocks.len());
            self.hits.push((place, What::More(Spot::Before(next))));
        }
    }
}

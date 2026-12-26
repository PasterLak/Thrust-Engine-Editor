use super::canvas::{Canvas, What, ink_of};
use super::tree::{Ref, Spot, Step};
use thrust_play_build::blocks::{Block, Fill, Form, Program, Type};
use thrust_ui::{Rect, Theme, mix};

const GAP: f32 = 6.0;
const PAD: f32 = 10.0;
const INDENT: f32 = 14.0;
const FOOT: f32 = 12.0;
const EMPTY: f32 = 24.0;
const ELSE: f32 = 26.0;
const WHITE: [u8; 4] = [255; 4];

impl Canvas<'_> {
    fn head(&mut self, block: &Block) -> [f32; 2] {
        let mut wide = PAD * 2.0;
        let mut high = 22.0f32;
        let mut pieces = 0;
        for (index, words) in block.is.words.split('%').enumerate() {
            if index > 0 {
                let [w, h] = match &block.slots[index - 1] {
                    Fill::Plain(text) => [self.literal_width(block.is.slots[index - 1], text), 22.0],
                    Fill::Block(inner) => self.measure(inner),
                };
                wide += w;
                high = high.max(h);
                pieces += 1;
            }
            if !words.trim().is_empty() {
                wide += self.width(words.trim());
                pieces += 1;
            }
        }
        wide += GAP * (pieces as f32 - 1.0).max(0.0);
        match block.is.form {
            Form::Value(_) => [wide, high + 6.0],
            Form::Event => [wide.max(120.0), high + 16.0],
            _ => [wide.max(90.0), high + 10.0],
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

    pub fn block(&mut self, block: &Block, [x, y]: [f32; 2], at: &Ref) -> [f32; 2] {
        let [wide, head] = self.head(block);
        let [_, whole] = self.measure(block);
        let rect = self.rect(x, y, wide, whole);
        let hat = block.is.form == Form::Event;
        let radius = match block.is.form {
            Form::Value(Type::Flag) => 4.0,
            Form::Value(_) => head * 0.5,
            Form::Event => 14.0,
            _ => 6.0,
        };
        if block.arms.is_empty() {
            self.body(rect, radius, block, at);
            self.hits.push((rect, What::Block(at.clone())));
        } else {
            self.wrap(block, [x, y], [wide, head, whole], at);
        }
        let middle = y + head * 0.5;
        let mut pen = x + PAD;
        for (index, words) in block.is.words.split('%').enumerate() {
            if index > 0 {
                let number = index - 1;
                let place = match &block.slots[number] {
                    Fill::Plain(text) => {
                        let slot = block.is.slots[number];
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
                if block.is.slots[number].takes_blocks() {
                    let spot = Spot::Slot(at.clone(), number);
                    self.sockets.push(super::canvas::Socket { place, spot });
                }
            }
            if !words.trim().is_empty() {
                self.words(words.trim(), pen, middle, WHITE);
                pen += self.width(words.trim()) + GAP;
            }
        }
        if hat {
            let line = self.rect(x + 14.0, y + 3.5, 26.0, 2.5);
            self.ui
                .draw
                .fill(line, 1.0, mix(ink_of(block.is.group), WHITE, 0.45));
        }
        [wide, whole]
    }

    fn wrap(&mut self, block: &Block, [x, y]: [f32; 2], [wide, head, whole]: [f32; 3], at: &Ref) {
        let ink = ink_of(block.is.group);
        let mut parts: Vec<Rect> = vec![self.rect(x, y, wide, head)];
        let mut line = y + head;
        let mut arms = Vec::new();
        for (index, arm) in block.arms.iter().enumerate() {
            let high = self.measure_list(arm).max(EMPTY);
            arms.push(line);
            line += high;
            let last = index + 1 == block.arms.len();
            let thick = if last { FOOT } else { ELSE };
            parts.push(self.rect(x, line, wide, thick));
            line += thick;
        }
        let spine = self.rect(x, y, INDENT - 3.0, whole);
        for part in &parts {
            self.ui.draw.fill(*part, 6.0 * self.zoom, ink);
            self.hits.push((*part, What::Block(at.clone())));
        }
        self.ui.draw.fill(spine, 5.0 * self.zoom, ink);
        self.hits.push((spine, What::Block(at.clone())));
        self.glow(parts[0], 6.0 * self.zoom, block);
        if self.chosen.as_ref() == Some(at) {
            self.ui
                .draw
                .frame(parts[0].inset(-1.5, -1.5), 7.0, 2.0, Theme::text());
        }
        if let Form::Wrap(names) = block.is.form {
            for (name, part) in names.iter().skip(1).zip(parts.iter().skip(1)) {
                let middle = (part.center()[1] - self.origin[1]) / self.zoom;
                self.words(name, x + PAD, middle, WHITE);
            }
        }
        for (index, (arm, top)) in block.arms.iter().zip(arms).enumerate() {
            let first = at.inside(Step::Arm(index, 0));
            self.chain(arm, [x + INDENT, top], &first);
        }
    }

    pub fn chain(&mut self, blocks: &[Block], [x, mut y]: [f32; 2], first: &Ref) -> f32 {
        for (index, block) in blocks.iter().enumerate() {
            let at = first.moved(index);
            self.socket(x, y, 130.0, Spot::Before(at.clone()));
            y += self.block(block, [x, y], &at)[1];
        }
        self.socket(x, y, 130.0, Spot::Before(first.moved(blocks.len())));
        y
    }

    pub fn stacks(&mut self, program: &Program) {
        for (number, stack) in program.stacks.iter().enumerate() {
            self.chain(&stack.blocks, stack.at, &Ref::new(number, 0));
        }
    }
}

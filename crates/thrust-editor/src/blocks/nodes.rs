use super::canvas::{Canvas, What, ink_of, ink_of_type, kind_among};
use super::shapes::Shape;
use super::tree::{Ref, Spot, Step, is_value};
use thrust_play_build::blocks::{Block, Fill, Form, Program};
use thrust_ui::{Color, Theme, with_alpha};

const HEAD: f32 = 26.0;
const LINE: f32 = 27.0;
const APART: f32 = 46.0;
const UNDER: f32 = 22.0;

fn title(block: &Block) -> String {
    let words = block.is.words.split('%').map(str::trim);
    let words: Vec<_> = words.filter(|piece| !piece.is_empty()).collect();
    if words.is_empty() {
        "value".into()
    } else {
        words.join(" … ")
    }
}

fn label(block: &Block, slot: usize) -> &'static str {
    let words = block.is.words.split('%').nth(slot).unwrap_or_default().trim();
    if words.is_empty() { "value" } else { words }
}

fn lowered(block: &Block) -> f32 {
    if is_value(block) { 0.0 } else { HEAD + 16.0 }
}

fn arm_name(block: &Block, arm: usize) -> &'static str {
    match (block.is.form, arm) {
        (Form::Wrap(names), arm) if arm > 0 => names[arm],
        _ => "do",
    }
}

impl Canvas<'_> {
    fn own_size(&mut self, block: &Block) -> [f32; 2] {
        let mut wide = self.width(&title(block)) + 44.0;
        for (index, (slot, fill)) in block.is.slots.iter().zip(&block.slots).enumerate() {
            let value = match fill {
                Fill::Plain(text) => self.literal_width(*slot, text),
                Fill::Block(_) => 20.0,
            };
            wide = wide.max(self.width(label(block, index)) + value + 44.0);
        }
        let lines = block.slots.len() + block.arms.len();
        let tail = if lines > 0 { 6.0 } else { 0.0 };
        [wide.max(112.0), HEAD + lines as f32 * LINE + tail]
    }

    fn values_size(&mut self, block: &Block) -> [f32; 2] {
        let mut size = [0.0f32, 0.0];
        for fill in &block.slots {
            if let Fill::Block(inner) = fill {
                let [wide, high] = self.whole_size(inner);
                size = [size[0].max(wide), size[1] + high + 12.0];
            }
        }
        if size[0] > 0.0 {
            size[1] += lowered(block);
        }
        size
    }

    fn whole_size(&mut self, block: &Block) -> [f32; 2] {
        let [own_wide, own_high] = self.own_size(block);
        let [wide, high] = self.values_size(block);
        if wide > 0.0 {
            [own_wide + wide + APART, own_high.max(high)]
        } else {
            [own_wide, own_high]
        }
    }

    fn pin(&mut self, x: f32, y: f32, ink: Color, joined: bool) -> thrust_ui::Rect {
        let at = self.point([x, y]);
        let size = self.zoom;
        self.ui.draw.dot(at, 5.5 * size, Theme::ground());
        self.ui.draw.dot(at, 4.2 * size, ink);
        if !joined {
            self.ui.draw.dot(at, 2.2 * size, Theme::ground());
        }
        self.rect(x - 9.0, y - 9.0, 18.0, 18.0)
    }

    fn node(&mut self, block: &Block, [x, y]: [f32; 2], at: &Ref, ends: bool) -> [f32; 3] {
        let [values, values_high] = self.values_size(block);
        let left = if values > 0.0 { x + values + APART } else { x };
        let [wide, high] = self.own_size(block);
        let rect = self.rect(left, y, wide, high);
        let seen = self.seen(self.rect(x, y, wide + values + APART, high.max(values_high)));
        let was = self.fade;
        self.fade |= self.is_ghost(at);
        let ink = self.tint(ink_of(block.is.group));
        if seen {
            self.ui.draw.shadow(rect, 8.0 * self.zoom, 8.0 * self.zoom);
            self.ui.draw.fill(rect, 8.0 * self.zoom, Theme::raised());
            let head = self.rect(left, y, wide, HEAD);
            self.ui.draw.fill(head, 8.0 * self.zoom, ink);
            self.glow(rect, Shape::Soft, block);
            let edge = if self.chosen.as_ref() == Some(at) {
                Theme::text()
            } else {
                with_alpha(ink, 160)
            };
            self.ui.draw.frame(rect, 8.0 * self.zoom, 1.5, edge);
            self.words(&title(block), left + 16.0, y + HEAD * 0.5, [255; 4]);
        }
        self.hits.push((rect, What::Block(at.clone())));
        let mut value_y = y + lowered(block);
        for (index, fill) in block.slots.iter().enumerate() {
            let middle = y + HEAD + LINE * (index as f32 + 0.5) + 2.0;
            let slot = block.is.slots[index];
            let name = label(block, index);
            let after = left + 14.0 + self.width(name) + 8.0;
            if seen {
                self.words(name, left + 14.0, middle, Theme::soft());
            }
            let spot = Spot::Slot(at.clone(), index);
            let mut place = self.rect(left, middle - LINE * 0.5, wide, LINE);
            match fill {
                Fill::Plain(text) => {
                    place = self.literal(slot, text, after, middle, block.is.group);
                    self.hits.push((place, What::Slot(at.clone(), index)));
                }
                Fill::Block(inner) => {
                    let next = at.inside(Step::Slot(index));
                    let [_, inner_wide, inner_high] = self.node(inner, [x, value_y], &next, false);
                    let ink = ink_of_type(kind_among(inner, &self.kinds));
                    self.curve([x + inner_wide, value_y + HEAD * 0.5], [left, middle], ink, 2.0);
                    value_y += inner_high + 12.0;
                }
            }
            if slot.takes_blocks() {
                let ink = ink_of_type(slot.wants());
                let pin = self.pin(left, middle, ink, matches!(fill, Fill::Block(_)));
                self.hits.push((pin, What::Pin(spot.clone())));
                let slot = Some(slot);
                self.sockets.push(super::canvas::Socket { place, spot, slot });
            }
        }
        let middle = y + HEAD * 0.5;
        if is_value(block) {
            let ink = ink_of_type(kind_among(block, &self.kinds));
            self.pin(left + wide, middle, ink, !at.steps.is_empty());
        } else {
            if block.is.form != Form::Event {
                self.pin(left, middle, Theme::text(), true);
            }
            if block.is.form != Form::End {
                let pin = self.pin(left + wide, middle, Theme::text(), !ends);
                self.hits.push((pin, What::Pin(Spot::Before(at.moved(1)))));
            }
        }
        self.fade = was;
        [left - x, left - x + wide, high.max(values_high)]
    }

    pub fn flow(&mut self, blocks: &[Block], [x, y]: [f32; 2], first: &Ref) -> [f32; 2] {
        let (mut pen, mut low) = (x, y);
        let mut before: Option<[f32; 2]> = None;
        self.socket(x - 8.0, y + HEAD * 0.5, 16.0, Spot::Before(first.clone()));
        for (index, block) in blocks.iter().enumerate() {
            let at = first.moved(index);
            let ends = index + 1 == blocks.len();
            let [left, right, high] = self.node(block, [pen, y], &at, ends);
            let middle = y + HEAD * 0.5;
            if let Some(from) = before {
                self.curve(from, [pen + left, middle], Theme::text(), 2.5);
            }
            before = Some([pen + right, middle]);
            low = low.max(y + high);
            let mut edge = pen + right;
            let mut top = y + high + UNDER;
            for (arm, inner) in block.arms.iter().enumerate() {
                let line = y + HEAD + LINE * ((block.slots.len() + arm) as f32 + 0.5) + 2.0;
                let name = arm_name(block, arm);
                let wide = self.width(name);
                self.words(name, pen + right - 14.0 - wide, line, Theme::text());
                let start = at.inside(Step::Arm(arm, 0));
                let from = [pen + right, line];
                let pin = self.pin(from[0], from[1], Theme::text(), !inner.is_empty());
                self.hits.push((pin, What::Pin(Spot::Before(start.clone()))));
                let begin = [pen + right + APART, top];
                if inner.is_empty() {
                    self.socket(from[0] - 4.0, from[1], 60.0, Spot::Before(start));
                    continue;
                }
                let [values, _] = self.values_size(&inner[0]);
                let shift = if values > 0.0 { values + APART } else { 0.0 };
                self.curve(from, [begin[0] + shift, top + HEAD * 0.5], Theme::text(), 2.5);
                let [end, bottom] = self.flow(inner, begin, &start);
                edge = edge.max(end);
                low = low.max(bottom);
                top = bottom + UNDER;
            }
            let next = Spot::Before(first.moved(index + 1));
            self.socket(pen + right - 6.0, middle, 60.0, next);
            pen = edge + APART;
        }
        [pen - APART, low]
    }

    pub fn nodes(&mut self, program: &Program) {
        let mut order: Vec<_> = (0..program.stacks.len()).collect();
        order.sort_by(|a, b| program.stacks[*a].at[1].total_cmp(&program.stacks[*b].at[1]));
        let mut free = f32::MIN;
        for number in order {
            let stack = &program.stacks[number];
            let top = stack.at[1].max(free);
            let [_, low] = self.flow(&stack.blocks, [stack.at[0], top], &Ref::new(number, 0));
            free = low + 40.0;
        }
    }
}

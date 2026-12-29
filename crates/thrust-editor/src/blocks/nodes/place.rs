use super::super::canvas::Canvas;
use super::super::tree::is_value;
use super::links::{Pin, Seated, after, each, each_mut, get, shift, target};
use super::{APART, HEAD, UNDER};
use thrust_play_build::blocks::{Block, Fill, Program};

const TRIES: usize = 90;
const LIFT: f32 = 24.0;

struct Placing<'c, 'u> {
    canvas: &'c mut Canvas<'u>,
    taken: Vec<[f32; 4]>,
    partial: bool,
}

fn lowered(block: &Block) -> f32 {
    if is_value(block) { 0.0 } else { HEAD + 16.0 }
}

impl Placing<'_, '_> {
    fn values_size(&mut self, block: &Block) -> [f32; 2] {
        let mut size = [0.0f32, 0.0];
        for fill in &block.slots {
            if let Fill::Block(inner) = fill {
                let [wide, high] = self.whole_size(inner);
                size = [size[0].max(wide + APART), size[1] + high + 12.0];
            }
        }
        size
    }

    fn whole_size(&mut self, block: &Block) -> [f32; 2] {
        let [own_wide, own_high] = self.canvas.own_size(block);
        let [wide, high] = self.values_size(block);
        [own_wide + wide, own_high.max(high + lowered(block))]
    }

    fn seat(&mut self, block: &mut Block, at: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let size = self.canvas.own_size(block);
        if let Some(at) = block.seat.at {
            return (at, size);
        }
        let mut at = at.map(f32::round);
        let [w, h] = size;
        if self.partial {
            for _ in 0..TRIES {
                let [x, y] = at;
                let hit = self.taken.iter().any(|other| {
                    x < other[0] + other[2] + 8.0
                        && other[0] < x + w + 8.0
                        && y < other[1] + other[3] + 8.0
                        && other[1] < y + h + 8.0
                });
                if !hit {
                    break;
                }
                at[1] += LIFT;
            }
        }
        self.taken.push([at[0], at[1], w, h]);
        block.seat.at = Some(at);
        (at, size)
    }

    fn values(&mut self, block: &mut Block, at: [f32; 2]) -> f32 {
        let mut y = at[1] + lowered(block);
        let mut low = at[1];
        for fill in &mut block.slots {
            if let Fill::Block(inner) = fill {
                let [_, whole] = self.whole_size(inner);
                let wide = self.canvas.own_size(inner)[0];
                let (own, size) = self.seat(inner, [at[0] - APART - wide, y]);
                low = low.max(own[1] + size[1]).max(self.values(inner, own));
                y += whole + 12.0;
            }
        }
        low
    }

    fn lay(&mut self, blocks: &mut [Block], [x, y]: [f32; 2]) -> [f32; 2] {
        let (mut pen, mut line) = (x, y);
        let (mut right, mut whole) = (x, y);
        for block in blocks {
            let [values, _] = self.values_size(block);
            let (at, [wide, high]) = self.seat(block, [pen + values, line]);
            let mut low = (at[1] + high).max(self.values(block, at));
            let mut edge = at[0] + wide;
            let mut top = low + UNDER;
            for arm in block.arms.iter_mut().filter(|arm| !arm.is_empty()) {
                let [end, bottom] = self.lay(arm, [at[0] + wide + APART, top]);
                (edge, low) = (edge.max(end), low.max(bottom));
                top = bottom + UNDER;
            }
            (right, whole) = (right.max(edge), whole.max(low));
            (pen, line) = (edge + APART, at[1]);
        }
        [right, whole]
    }
}

pub fn settle(canvas: &mut Canvas, program: &mut Program) -> bool {
    let mut known = std::collections::HashSet::new();
    let mut missing = false;
    each_mut(program, |block| {
        let own = block.seat.at.map(|at| at.map(f32::to_bits));
        if own.is_none_or(|own| !known.insert(own)) {
            (block.seat.at, missing) = (None, true);
        }
    });
    if !missing {
        return false;
    }
    let mut taken = Vec::new();
    each(program, |_, block| {
        if let Some([x, y]) = block.seat.at {
            let [w, h] = canvas.own_size(block);
            taken.push([x, y, w, h]);
        }
    });
    let partial = !taken.is_empty();
    let mut placing = Placing {
        canvas,
        taken,
        partial,
    };
    let mut order: Vec<_> = (0..program.stacks.len()).collect();
    order.sort_by(|a, b| program.stacks[*a].at[1].total_cmp(&program.stacks[*b].at[1]));
    let mut free = f32::MIN;
    for number in order {
        let stack = &mut program.stacks[number];
        let top = if partial {
            stack.at[1]
        } else {
            stack.at[1].max(free)
        };
        let start = [stack.at[0], top];
        let [_, low] = placing.lay(&mut stack.blocks, start);
        free = low + 40.0;
    }
    true
}

pub fn arrange(canvas: &mut Canvas, program: &mut Program, picked: &[Seated]) {
    let some = picked.len() > 1;
    each_mut(program, |block| {
        if !some || block.seat.at.is_some_and(|at| picked.contains(&at)) {
            block.seat.at = None;
            block.seat.bends.clear();
        }
    });
    settle(canvas, program);
}

pub fn make_room(canvas: &mut Canvas, program: &mut Program, at: Seated) -> bool {
    let Some(block) = get(program, at) else {
        return false;
    };
    let [wide, high] = canvas.own_size(block);
    let Some(Pin::Into(next)) = target(program, Pin::Next(at)) else {
        return false;
    };
    let short = at[0] + wide + APART - next[0];
    if short <= 0.0 || (next[1] - at[1]).abs() > high.max(160.0) {
        return false;
    }
    let tail = after(program, next);
    shift(program, &tail, [short, 0.0]);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::Language;
    use thrust_play_build::blocks::{Stack, find};
    use thrust_ui::{Pointer, Ui};

    fn block(id: &str) -> Block {
        Block::new(find(id).unwrap())
    }

    fn seats(program: &Program) -> Vec<Seated> {
        let mut found = Vec::new();
        each(program, |_, block| found.push(block.seat.at.unwrap()));
        found
    }

    #[test]
    fn only_new_nodes_get_a_place_and_the_others_stay() {
        let mut ui = Ui::new(&thrust_platform::system_font().unwrap(), None).unwrap();
        ui.begin([800, 600], 1.0, Pointer::default(), 0.0);
        let mut canvas = Canvas::new(&mut ui, [0.0; 2], 1.0, Language::English);
        let mut program = Program::default();
        let blocks = vec![block("when_start"), block("jump"), block("show")];
        program.stacks.push(Stack { at: [0.0; 2], blocks });
        assert!(settle(&mut canvas, &mut program));
        assert!(!settle(&mut canvas, &mut program));
        let before = seats(&program);
        assert!(before[0][0] < before[1][0] && before[1][0] < before[2][0]);
        program.stacks[0].blocks.insert(2, block("hide"));
        let twin = program.stacks[0].blocks[1].clone();
        program.stacks.push(Stack {
            at: [0.0; 2],
            blocks: vec![twin],
        });
        assert!(settle(&mut canvas, &mut program));
        let next = seats(&program);
        assert_eq!([next[0], next[1], next[3]], [before[0], before[1], before[2]]);
        assert!(next[2] != next[3] && next[4] != next[1]);
        assert!(make_room(&mut canvas, &mut program, next[1]) || next[2][1] > next[1][1]);
    }
}

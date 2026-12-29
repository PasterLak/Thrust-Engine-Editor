use super::ask::{Answer, Ask, Deed, Want, value_menu};
use super::nodes::links;
use super::tree::{self, Ref, Spot, Step};
use super::{Bench, Known, Wish, shelf};
use thrust_play_build::blocks::{Block, Fill, Program, Slot, Stack};
use thrust_ui::{Stroke, Typed, Ui};

const COLUMN: f32 = 900.0;
const BETWEEN: [f32; 2] = [48.0, 44.0];

impl Bench {
    pub(super) fn deed(&mut self, program: &mut Program, at: &Ref, deed: Deed) -> bool {
        match deed {
            Deed::Copy | Deed::Duplicate | Deed::Cut => {
                let Some(mut block) = tree::get(program, at).cloned() else {
                    return false;
                };
                links::strip(std::slice::from_mut(&mut block));
                if deed != Deed::Duplicate {
                    self.copied = vec![block];
                    links::strip(&mut self.copied);
                    self.net.copied = vec![Stack {
                        at: [0.0; 2],
                        blocks: self.copied.clone(),
                    }];
                    return deed == Deed::Cut && self.deed(program, at, Deed::Delete);
                }
                let [x, y] = program.stacks[at.stack].at;
                let next = Spot::Before(at.moved(1));
                let blocks = vec![block];
                let inside = !matches!(at.steps.last(), Some(Step::Slot(_)));
                let spot = if inside && tree::accepts(program, &next, &blocks) {
                    next
                } else {
                    Spot::Free([x + 40.0, y + 60.0])
                };
                tree::put(program, &spot, blocks);
                true
            }
            Deed::Delete | Deed::DeleteAll => {
                self.chosen = None;
                !tree::take(program, at, deed == Deed::DeleteAll).is_empty()
            }
            Deed::Unwrap => {
                self.chosen = None;
                tree::unwrap(program, at)
            }
            Deed::Usual(number) => {
                let Some(block) = tree::get_mut(program, at) else {
                    return false;
                };
                let usual = Fill::Plain(block.slot(number).usual().into());
                let changed = block.slots[number] != usual;
                block.slots[number] = usual;
                changed
            }
            Deed::Save => {
                self.wish = Some(Wish::Save(at.stack));
                false
            }
            Deed::Source => {
                self.wish = tree::get(program, at).map(|block| Wish::Open(block.is.id));
                false
            }
            _ => false,
        }
    }

    pub(super) fn keys(
        &mut self,
        ui: &mut Ui,
        program: &mut Program,
        middle: [f32; 2],
    ) -> (bool, Option<bool>) {
        let (mut changed, mut travel) = (false, None);
        for stroke in std::mem::take(&mut ui.pointer.typed) {
            let Stroke { typed, modifiers } = stroke;
            let chosen = self.chosen.clone();
            match (typed, chosen) {
                (Typed::Shortcut('z'), _) => travel = Some(!modifiers.shift),
                (Typed::Shortcut('y'), _) => travel = Some(false),
                (Typed::Delete | Typed::Backspace, Some(at)) => {
                    changed |= self.deed(program, &at, Deed::Delete);
                }
                (Typed::Shortcut('d'), Some(at)) => changed |= self.deed(program, &at, Deed::Duplicate),
                (Typed::Shortcut('c'), Some(at)) => changed |= self.deed(program, &at, Deed::Copy),
                (Typed::Shortcut('x'), Some(at)) => changed |= self.deed(program, &at, Deed::Cut),
                (Typed::Shortcut('v'), chosen) if !self.copied.is_empty() => {
                    self.paste(program, chosen.as_ref(), middle);
                    changed = true;
                }
                (Typed::Escape, _) => {
                    self.chosen = None;
                    if let Some(drag) = self.drag.take() {
                        *program = drag.left;
                    }
                }
                _ => ui.pointer.typed.push(stroke),
            }
        }
        (changed, travel)
    }

    fn paste(&mut self, program: &mut Program, chosen: Option<&Ref>, middle: [f32; 2]) {
        let spot = Self::free_place(program, chosen, middle, &self.copied[0]);
        tree::put(program, &spot, self.copied.clone());
    }

    pub(super) fn fill(program: &mut Program, at: &Ref, number: usize, text: &str) -> bool {
        let Some(block) = tree::get_mut(program, at) else {
            return false;
        };
        let text = match block.slot(number) {
            Slot::Number(_) => {
                let text = text.trim().replace(',', ".");
                if text.parse::<f32>().is_err() {
                    return false;
                }
                text
            }
            _ => text.to_owned(),
        };
        if block.slot(number) == Slot::Inputs {
            return tree::set_inputs(program, at, &text);
        }
        let head = block.is.id == "define";
        let next = Fill::Plain(text.clone());
        if block.slots[number] == next || (head && text.trim().is_empty()) {
            return false;
        }
        let old = std::mem::replace(&mut block.slots[number], next);
        if let (true, Fill::Plain(old)) = (head, old)
            && program.defined(&old).is_none()
        {
            tree::rename_block(program, &old, &text);
        }
        true
    }

    pub(super) fn follow(
        &mut self,
        program: &mut Program,
        known: &Known,
        place: [f32; 2],
        (want, answer): (Want, Answer),
    ) -> bool {
        match (want, answer) {
            (Want::Fill(at, number), Answer::Fill(text)) => Self::fill(program, &at, number, &text),
            (Want::Add(spot), Answer::Add(kind)) => {
                let mut block = shelf::fresh(kind, program, known);
                shelf::ensure_variable(program, &mut block);
                let blocks = vec![block];
                let spot = if tree::accepts(program, &spot, &blocks) {
                    spot
                } else {
                    let place = match &spot {
                        Spot::Free(at) => *at,
                        Spot::Before(at) | Spot::Slot(at, _) => program
                            .stacks
                            .get(at.stack)
                            .map_or([0.0; 2], |stack| [stack.at[0] + 40.0, stack.at[1] - 70.0]),
                    };
                    Spot::Free(place)
                };
                self.chosen = match &spot {
                    Spot::Before(at) => Some(at.clone()),
                    Spot::Slot(at, slot) => Some(at.inside(Step::Slot(*slot))),
                    Spot::Free(_) => Some(Ref::new(program.stacks.len(), 0)),
                };
                tree::put(program, &spot, blocks);
                true
            }
            (Want::Block(at), Answer::Deed(Deed::Below)) => {
                self.ask = Some(Ask::finder(place, Spot::Before(at.moved(1)), self.language));
                false
            }
            (Want::Block(at), Answer::Deed(Deed::Value(number))) => {
                self.ask = Some(value_menu(place, Spot::Slot(at, number), self.language));
                false
            }
            (Want::Block(at), Answer::Deed(deed)) => self.deed(program, &at, deed),
            (Want::Ground(at), Answer::Deed(deed)) => {
                match deed {
                    Deed::Find => self.ask = Some(Ask::finder(place, Spot::Free(at), self.language)),
                    Deed::Paste if !self.copied.is_empty() => {
                        tree::put(program, &Spot::Free(at), self.copied.clone());
                        return true;
                    }
                    Deed::Tidy => self.tidying = true,
                    Deed::Home => self.homing = true,
                    _ => {}
                }
                false
            }
            _ => false,
        }
    }

    pub(super) fn free_place(
        program: &Program,
        chosen: Option<&Ref>,
        middle: [f32; 2],
        block: &Block,
    ) -> Spot {
        let blocks = std::slice::from_ref(block);
        let Some(at) = chosen else {
            return Spot::Free(middle);
        };
        if let (thrust_play_build::blocks::Form::Value(kind), Some(owner)) =
            (block.is.form, tree::get(program, at))
        {
            let mut slots = owner.kinds().zip(&owner.slots);
            let free = slots.position(|(slot, fill)| {
                slot.takes_blocks() && slot.wants() == kind && matches!(fill, Fill::Plain(_))
            });
            return free.map_or(Spot::Free(middle), |slot| Spot::Slot(at.clone(), slot));
        }
        let next = Spot::Before(at.moved(1));
        let inside = !matches!(at.steps.last(), Some(Step::Slot(_)));
        if inside && tree::accepts(program, &next, blocks) {
            next
        } else {
            Spot::Free(middle)
        }
    }
}

pub fn tidy(canvas: &mut super::canvas::Canvas, program: &mut Program) {
    let mut order: Vec<_> = (0..program.stacks.len()).collect();
    let key = |index: &usize| program.stacks[*index].at;
    order.sort_by(|one, two| {
        let ([x, y], [across, down]) = (key(one), key(two));
        ((x / 260.0).floor(), y)
            .partial_cmp(&((across / 260.0).floor(), down))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let ([mut x, mut y], mut wide) = ([0.0f32; 2], 0.0f32);
    for index in order {
        let size = canvas.extent(&program.stacks[index].blocks);
        if y > 0.0 && y + size[1] > COLUMN {
            (x, y, wide) = (x + wide + BETWEEN[0], 0.0, 0.0);
        }
        program.stacks[index].at = [x, y];
        y += size[1] + BETWEEN[1];
        wide = wide.max(size[0]);
    }
}

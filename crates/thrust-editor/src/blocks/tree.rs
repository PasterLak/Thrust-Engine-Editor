use thrust_play_build::blocks::{Block, Fill, Form, Program, Slot, Stack, Type, Variable, field};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Step {
    Slot(usize),
    Arm(usize, usize),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Ref {
    pub stack: usize,
    pub index: usize,
    pub steps: Vec<Step>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Spot {
    Free([f32; 2]),
    Before(Ref),
    Slot(Ref, usize),
}

impl Ref {
    pub fn new(stack: usize, index: usize) -> Self {
        Self {
            stack,
            index,
            steps: Vec::new(),
        }
    }

    pub fn inside(&self, step: Step) -> Self {
        let mut next = self.clone();
        next.steps.push(step);
        next
    }

    pub fn moved(&self, by: usize) -> Self {
        let mut next = self.clone();
        match next.steps.last_mut() {
            Some(Step::Arm(_, index)) => *index += by,
            Some(Step::Slot(_)) => {}
            None => next.index += by,
        }
        next
    }
}

fn step_into(block: &Block, step: Step) -> Option<&Block> {
    match step {
        Step::Slot(slot) => match block.slots.get(slot)? {
            Fill::Block(inner) => Some(inner),
            Fill::Plain(_) => None,
        },
        Step::Arm(arm, index) => block.arms.get(arm)?.get(index),
    }
}

fn step_into_mut(block: &mut Block, step: Step) -> Option<&mut Block> {
    match step {
        Step::Slot(slot) => match block.slots.get_mut(slot)? {
            Fill::Block(inner) => Some(inner),
            Fill::Plain(_) => None,
        },
        Step::Arm(arm, index) => block.arms.get_mut(arm)?.get_mut(index),
    }
}

pub fn get<'a>(program: &'a Program, at: &Ref) -> Option<&'a Block> {
    let first = program.stacks.get(at.stack)?.blocks.get(at.index)?;
    at.steps
        .iter()
        .try_fold(first, |block, step| step_into(block, *step))
}

pub fn get_mut<'a>(program: &'a mut Program, at: &Ref) -> Option<&'a mut Block> {
    let first = program.stacks.get_mut(at.stack)?.blocks.get_mut(at.index)?;
    at.steps
        .iter()
        .try_fold(first, |block, step| step_into_mut(block, *step))
}

fn list_in<'a>(program: &'a Program, at: &Ref) -> Option<(&'a [Block], usize)> {
    match at.steps.split_last() {
        None => Some((&program.stacks.get(at.stack)?.blocks, at.index)),
        Some((Step::Arm(arm, index), before)) => {
            let first = program.stacks.get(at.stack)?.blocks.get(at.index)?;
            let owner = before
                .iter()
                .try_fold(first, |block, step| step_into(block, *step))?;
            Some((owner.arms.get(*arm)?, *index))
        }
        Some((Step::Slot(_), _)) => None,
    }
}

pub fn unwrap(program: &mut Program, at: &Ref) -> bool {
    let Some((list, index)) = list(program, at) else {
        return false;
    };
    if list.get(index).is_none_or(|block| block.arms.is_empty()) {
        return false;
    }
    let inside = std::mem::take(&mut list[index].arms);
    list.splice(index..=index, inside.into_iter().flatten());
    if at.steps.is_empty() && list.is_empty() {
        program.stacks.remove(at.stack);
    }
    true
}

fn list<'a>(program: &'a mut Program, at: &Ref) -> Option<(&'a mut Vec<Block>, usize)> {
    match at.steps.split_last() {
        None => Some((&mut program.stacks.get_mut(at.stack)?.blocks, at.index)),
        Some((Step::Arm(arm, index), before)) => {
            let owner = Ref {
                steps: before.to_vec(),
                ..at.clone()
            };
            Some((get_mut(program, &owner)?.arms.get_mut(*arm)?, *index))
        }
        Some((Step::Slot(_), _)) => None,
    }
}

pub fn take(program: &mut Program, at: &Ref, tail: bool) -> Vec<Block> {
    if let Some((Step::Slot(slot), before)) = at.steps.split_last() {
        let owner = Ref {
            steps: before.to_vec(),
            ..at.clone()
        };
        let Some(owner) = get_mut(program, &owner) else {
            return Vec::new();
        };
        let Some(kind) = owner.is.slots.get(*slot) else {
            return Vec::new();
        };
        let plain = Fill::Plain(kind.usual().into());
        return match std::mem::replace(&mut owner.slots[*slot], plain) {
            Fill::Block(block) => vec![*block],
            Fill::Plain(_) => Vec::new(),
        };
    }
    let Some((list, index)) = list(program, at) else {
        return Vec::new();
    };
    if index >= list.len() {
        return Vec::new();
    }
    let end = if tail { list.len() } else { index + 1 };
    let taken = list.drain(index..end).collect();
    if at.steps.is_empty() && program.stacks[at.stack].blocks.is_empty() {
        program.stacks.remove(at.stack);
    }
    taken
}

pub fn put(program: &mut Program, spot: &Spot, blocks: Vec<Block>) {
    match spot {
        Spot::Free(at) => program.stacks.push(Stack { at: *at, blocks }),
        Spot::Before(at) => {
            if let Some((list, index)) = list(program, at) {
                let index = index.min(list.len());
                list.splice(index..index, blocks);
            }
        }
        Spot::Slot(at, slot) => {
            let place = program.stacks.get(at.stack).map(|stack| stack.at);
            let value = blocks.into_iter().next();
            let slot = get_mut(program, at).and_then(|block| block.slots.get_mut(*slot));
            let (Some(slot), Some(value)) = (slot, value) else {
                return;
            };
            if let Fill::Block(old) = std::mem::replace(slot, Fill::Block(Box::new(value))) {
                let [x, y] = place.unwrap_or_default();
                program.stacks.push(Stack {
                    at: [x + 60.0, y - 50.0],
                    blocks: vec![*old],
                });
            }
        }
    }
}

pub fn is_value(block: &Block) -> bool {
    matches!(block.is.form, Form::Value(_))
}

pub fn value_kind(block: &Block) -> Option<Type> {
    match block.is.form {
        Form::Value(kind) => Some(kind),
        _ => None,
    }
}

pub fn is_event(block: &Block) -> bool {
    block.is.form == Form::Event
}

pub fn accepts(program: &Program, spot: &Spot, blocks: &[Block]) -> bool {
    let Some(first) = blocks.first() else {
        return false;
    };
    match spot {
        Spot::Free(_) => true,
        Spot::Slot(..) => is_value(first),
        Spot::Before(at) => {
            let head = program
                .stacks
                .get(at.stack)
                .and_then(|stack| stack.blocks.first());
            let top = at.steps.is_empty() && at.index == 0;
            let fits = match head {
                Some(head) if is_value(head) => false,
                Some(head) if top => !is_event(head),
                _ => true,
            };
            let list = list_in(program, at);
            let ends = |block: &Block| block.is.form == Form::End;
            let after_end = list.is_some_and(|(list, index)| {
                index
                    .checked_sub(1)
                    .and_then(|before| list.get(before))
                    .is_some_and(ends)
            });
            let has_next = list.is_some_and(|(list, index)| index < list.len());
            let cuts = has_next && blocks.last().is_some_and(ends);
            fits && !after_end && !cuts && !is_value(first) && (!is_event(first) || top)
        }
    }
}

pub fn lists(program: &Program) -> impl Iterator<Item = &Variable> {
    program.variables.iter().filter(|known| known.kind == Type::List)
}

pub fn free_block(program: &Program, wanted: &str) -> String {
    let mut names = (1..).map(|number| match number {
        1 => wanted.to_owned(),
        _ => format!("{wanted} {number}"),
    });
    names
        .find(|name| program.defined(name).is_none())
        .unwrap_or_default()
}

pub fn rename_block(program: &mut Program, old: &str, new: &str) {
    for block in program.stacks.iter_mut().flat_map(|stack| &mut stack.blocks) {
        block.walk_mut(&mut |block| {
            if matches!(block.is.id, "do" | "do_with") && block.slots[0] == Fill::Plain(old.to_owned()) {
                block.slots[0] = Fill::Plain(new.to_owned());
            }
        });
    }
}

pub fn free_name(program: &Program, wanted: &str) -> String {
    let taken = |name: &str| {
        program
            .variables
            .iter()
            .any(|known| field(&known.name) == field(name))
    };
    if !taken(wanted) {
        return wanted.to_owned();
    }
    let mut names = (2..).map(|number| format!("{wanted} {number}"));
    names.find(|name| !taken(name)).unwrap_or_default()
}

pub fn rename(program: &mut Program, old: &str, new: &str) -> bool {
    let new = new.trim();
    let same = |known: &Variable| known.name != old && field(&known.name) == field(new);
    if new.is_empty() || program.variables.iter().any(same) {
        return false;
    }
    for variable in &mut program.variables {
        if variable.name == old {
            new.clone_into(&mut variable.name);
        }
    }
    for block in program.stacks.iter_mut().flat_map(|stack| &mut stack.blocks) {
        block.walk_mut(&mut |block| {
            for (slot, fill) in block.is.slots.iter().zip(&mut block.slots) {
                if let (Slot::Variable | Slot::List, Fill::Plain(name)) = (slot, fill)
                    && name == old
                {
                    new.clone_into(name);
                }
            }
        });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_play_build::blocks::{Type, find};

    fn block(id: &str) -> Block {
        Block::new(find(id).unwrap())
    }

    fn sample() -> Program {
        let mut repeat = block("repeat");
        repeat.arms[0] = vec![block("jump"), block("show"), block("hide")];
        let blocks = vec![block("when_start"), repeat, block("show")];
        Program {
            variables: Vec::new(),
            stacks: vec![Stack { at: [0.0; 2], blocks }],
            notes: Vec::new(),
        }
    }

    #[test]
    fn blocks_are_taken_and_put_back_anywhere() {
        let whole = sample();
        let mut program = whole.clone();
        let inner = Ref::new(0, 1).inside(Step::Arm(0, 1));
        assert_eq!(get(&program, &inner).unwrap().is.id, "show");
        let taken = take(&mut program, &inner, true);
        assert_eq!(taken.len(), 2);
        assert_eq!(program.stacks[0].blocks[1].arms[0].len(), 1);
        put(&mut program, &Spot::Before(inner), taken);
        assert_eq!(program, whole);
        let taken = take(&mut program, &Ref::new(0, 0), true);
        assert!(program.stacks.is_empty());
        put(&mut program, &Spot::Free([0.0; 2]), taken);
        assert_eq!(program, whole);
    }

    #[test]
    fn values_live_in_slots_and_push_the_old_one_out() {
        let mut program = sample();
        let spot = Spot::Slot(Ref::new(0, 1), 0);
        assert!(accepts(&program, &spot, &[block("add")]));
        assert!(!accepts(&program, &spot, &[block("jump")]));
        put(&mut program, &spot, vec![block("add")]);
        put(&mut program, &spot, vec![block("random")]);
        assert_eq!(program.stacks[1].blocks[0].is.id, "add");
        let taken = take(&mut program, &Ref::new(0, 1).inside(Step::Slot(0)), true);
        assert_eq!(taken[0].is.id, "random");
        assert_eq!(program.stacks[0].blocks[1].slots[0], Fill::Plain("10".into()));
        let after_value = Spot::Before(Ref::new(1, 1));
        assert!(!accepts(&program, &after_value, &[block("jump")]));
        assert!(!accepts(
            &program,
            &Spot::Before(Ref::new(0, 0)),
            &[block("jump")]
        ));
        assert!(!accepts(
            &program,
            &Spot::Before(Ref::new(0, 1)),
            &[block("when_key")]
        ));
    }

    #[test]
    fn nothing_follows_an_end_and_a_wrap_can_be_taken_off() {
        let mut program = sample();
        assert!(!accepts(
            &program,
            &Spot::Before(Ref::new(0, 1)),
            &[block("stop")]
        ));
        let last = Spot::Before(Ref::new(0, 3));
        assert!(accepts(&program, &last, &[block("stop")]));
        put(&mut program, &last, vec![block("stop")]);
        assert!(!accepts(
            &program,
            &Spot::Before(Ref::new(0, 4)),
            &[block("jump")]
        ));
        assert!(!unwrap(&mut program, &Ref::new(0, 0)));
        assert!(unwrap(&mut program, &Ref::new(0, 1)));
        let ids: Vec<_> = program.stacks[0].blocks.iter().map(|block| block.is.id).collect();
        assert_eq!(ids, ["when_start", "jump", "show", "hide", "show", "stop"]);
    }

    #[test]
    fn a_renamed_variable_is_renamed_everywhere() {
        let mut program = sample();
        for name in ["score", "lives"] {
            program.variables.push(Variable {
                name: name.into(),
                kind: Type::Number,
                start: "0".into(),
                shared: false,
            });
        }
        let mut change = block("change");
        change.slots[0] = Fill::Plain("score".into());
        program.stacks[0].blocks.push(change);
        assert!(!rename(&mut program, "score", "Lives"));
        assert!(rename(&mut program, "score", "points"));
        assert_eq!(program.stacks[0].blocks[3].slots[0], Fill::Plain("points".into()));
        assert_eq!(free_name(&program, "lives"), "lives 2");
    }
}

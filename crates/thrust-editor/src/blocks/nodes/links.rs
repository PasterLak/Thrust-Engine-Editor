use super::super::tree::{self, Ref, Spot, Step, is_event, is_value};
use thrust_play_build::blocks::{Block, Fill, Form, Program, Seat, Stack};

pub type Seated = [f32; 2];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pin {
    Into(Seated),
    Next(Seated),
    Arm(Seated, usize),
    Slot(Seated, usize),
    Value(Seated),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    Kind,
    Loop,
    Own,
}

impl Pin {
    pub fn seat(self) -> Seated {
        match self {
            Self::Into(at) | Self::Next(at) | Self::Arm(at, _) | Self::Slot(at, _) | Self::Value(at) => at,
        }
    }

    pub fn gives(self) -> bool {
        matches!(self, Self::Next(_) | Self::Arm(..) | Self::Value(_))
    }

    pub fn is_flow(self) -> bool {
        !matches!(self, Self::Slot(..) | Self::Value(_))
    }
}

fn dig<'a>(block: &'a Block, own: &Ref, see: &mut impl FnMut(&Ref, &'a Block)) {
    see(own, block);
    for (index, fill) in block.slots.iter().enumerate() {
        if let Fill::Block(inner) = fill {
            dig(inner, &own.inside(Step::Slot(index)), see);
        }
    }
    for (arm, blocks) in block.arms.iter().enumerate() {
        for (index, inner) in blocks.iter().enumerate() {
            dig(inner, &own.inside(Step::Arm(arm, index)), see);
        }
    }
}

pub fn each<'a>(program: &'a Program, mut see: impl FnMut(&Ref, &'a Block)) {
    for (number, stack) in program.stacks.iter().enumerate() {
        for (index, block) in stack.blocks.iter().enumerate() {
            dig(block, &Ref::new(number, index), &mut see);
        }
    }
}

pub fn each_mut(program: &mut Program, mut see: impl FnMut(&mut Block)) {
    for block in program.stacks.iter_mut().flat_map(|stack| &mut stack.blocks) {
        block.walk_mut(&mut see);
    }
}

pub fn find(program: &Program, at: Seated) -> Option<Ref> {
    let mut found = None;
    each(program, |own, block| {
        if block.seat.at == Some(at) {
            found = Some(own.clone());
        }
    });
    found
}

pub fn get(program: &Program, at: Seated) -> Option<&Block> {
    tree::get(program, &find(program, at)?)
}

pub fn get_mut(program: &mut Program, at: Seated) -> Option<&mut Block> {
    let own = find(program, at)?;
    tree::get_mut(program, &own)
}

fn free(program: &mut Program, mut blocks: Vec<Block>) {
    let Some(first) = blocks.first_mut() else { return };
    first.seat.bends.clear();
    let at = first.seat.at.unwrap_or_default();
    program.stacks.push(Stack { at, blocks });
}

fn is_linked(own: &Ref) -> bool {
    own.index > 0 || !own.steps.is_empty()
}

pub fn source(program: &Program, pin: Pin) -> Option<Pin> {
    match pin {
        Pin::Slot(at, slot) => match get(program, at)?.slots.get(slot)? {
            Fill::Block(inner) => Some(Pin::Value(inner.seat.at?)),
            Fill::Plain(_) => None,
        },
        Pin::Into(at) => {
            let own = find(program, at)?;
            let (last, before) = match own.steps.split_last() {
                None => {
                    let before = Ref::new(own.stack, own.index.checked_sub(1)?);
                    return Some(Pin::Next(tree::get(program, &before)?.seat.at?));
                }
                Some(found) => found,
            };
            let mut owner = Ref {
                steps: before.to_vec(),
                ..own.clone()
            };
            let Step::Arm(arm, index) = *last else {
                return None;
            };
            if index == 0 {
                return Some(Pin::Arm(tree::get(program, &owner)?.seat.at?, arm));
            }
            owner.steps.push(Step::Arm(arm, index - 1));
            Some(Pin::Next(tree::get(program, &owner)?.seat.at?))
        }
        _ => None,
    }
}

pub fn target(program: &Program, pin: Pin) -> Option<Pin> {
    let own = find(program, pin.seat())?;
    match pin {
        Pin::Next(_) => Some(Pin::Into(tree::get(program, &own.moved(1))?.seat.at?)),
        Pin::Arm(_, arm) => {
            let first = tree::get(program, &own.inside(Step::Arm(arm, 0)))?;
            Some(Pin::Into(first.seat.at?))
        }
        Pin::Value(_) => {
            let (last, before) = own.steps.split_last()?;
            let owner = Ref {
                steps: before.to_vec(),
                ..own.clone()
            };
            let Step::Slot(slot) = *last else { return None };
            Some(Pin::Slot(tree::get(program, &owner)?.seat.at?, slot))
        }
        _ => None,
    }
}

pub fn unlink(program: &mut Program, pin: Pin) -> bool {
    let into = if pin.gives() {
        target(program, pin)
    } else {
        Some(pin)
    };
    let Some(into) = into else { return false };
    let Some(own) = find(program, into.seat()) else {
        return false;
    };
    let own = match into {
        Pin::Slot(_, slot) => own.inside(Step::Slot(slot)),
        _ if is_linked(&own) => own,
        _ => return false,
    };
    let blocks = tree::take(program, &own, true);
    let done = !blocks.is_empty();
    free(program, blocks);
    done
}

fn holds(outer: &Ref, inner: &Ref, tail: bool) -> bool {
    if outer.stack != inner.stack {
        return false;
    }
    let Some((last, before)) = outer.steps.split_last() else {
        return inner.index == outer.index || (tail && inner.index > outer.index);
    };
    if inner.index != outer.index || !inner.steps.starts_with(before) {
        return false;
    }
    match (last, inner.steps.get(before.len())) {
        (Step::Arm(arm, from), Some(Step::Arm(other, index))) => {
            arm == other && (index == from || (tail && index > from))
        }
        (own, Some(other)) => own == other,
        _ => false,
    }
}

pub fn sorted(one: Pin, two: Pin) -> Option<(Pin, Pin)> {
    let (from, to) = if one.gives() { (one, two) } else { (two, one) };
    (from.gives() && !to.gives()).then_some((from, to))
}

pub fn judge(program: &Program, one: Pin, two: Pin) -> Result<(Pin, Pin), Refusal> {
    let (from, to) = sorted(one, two).ok_or(Refusal::Kind)?;
    if from.seat() == to.seat() {
        return Err(Refusal::Own);
    }
    if from.is_flow() != to.is_flow() {
        return Err(Refusal::Kind);
    }
    let own = |pin: Pin| find(program, pin.seat()).ok_or(Refusal::Kind);
    let (giver, taker) = (own(from)?, own(to)?);
    let round = if from.is_flow() {
        holds(&taker, &giver, true)
    } else {
        target(program, from).is_none() && holds(&giver, &taker, false)
    };
    if round { Err(Refusal::Loop) } else { Ok((from, to)) }
}

pub fn link(program: &mut Program, one: Pin, two: Pin) -> Result<bool, Refusal> {
    let (from, to) = judge(program, one, two)?;
    if source(program, to) == Some(from) {
        return Ok(false);
    }
    if let Pin::Slot(at, slot) = to {
        let linked = target(program, from).is_some();
        let value = find(program, from.seat()).ok_or(Refusal::Kind)?;
        let mut taken = if linked {
            let copy = tree::get(program, &value).ok_or(Refusal::Kind)?;
            let mut copy = vec![copy.clone()];
            let [x, y] = [at[0] - 200.0, at[1] + slot as f32 * 40.0];
            let shift = [x - from.seat()[0], y - from.seat()[1]];
            shift_all(&mut copy, shift);
            apart(program, &mut copy);
            copy
        } else {
            tree::take(program, &value, true)
        };
        let first = taken.first_mut().ok_or(Refusal::Kind)?;
        first.seat.bends.clear();
        unlink(program, to);
        let owner = find(program, at).ok_or(Refusal::Kind)?;
        tree::put(program, &Spot::Slot(owner, slot), taken);
        return Ok(true);
    }
    unlink(program, from);
    let own = find(program, to.seat()).ok_or(Refusal::Kind)?;
    let mut taken = tree::take(program, &own, true);
    if let Some(first) = taken.first_mut() {
        first.seat.bends.clear();
    }
    let owner = find(program, from.seat()).ok_or(Refusal::Kind)?;
    let spot = match from {
        Pin::Arm(_, arm) => owner.inside(Step::Arm(arm, 0)),
        _ => owner.moved(1),
    };
    tree::put(program, &Spot::Before(spot), taken);
    Ok(true)
}

pub fn insert(program: &mut Program, into: Seated, node: Seated) -> bool {
    let Some(own) = find(program, node) else {
        return false;
    };
    let alone = own.steps.is_empty() && program.stacks[own.stack].blocks.len() == 1;
    let fits = tree::get(program, &own)
        .is_some_and(|block| !is_value(block) && !is_event(block) && block.is.form != Form::End);
    if !alone || !fits || into == node || source(program, Pin::Into(into)).is_none() {
        return false;
    }
    let taken = tree::take(program, &own, false);
    let Some(next) = find(program, into) else {
        free(program, taken);
        return false;
    };
    tree::put(program, &Spot::Before(next), taken);
    true
}

fn shift_all(blocks: &mut [Block], [x, y]: [f32; 2]) {
    for block in blocks {
        block.walk_mut(&mut |block| {
            if let Some(at) = &mut block.seat.at {
                *at = [at[0] + x, at[1] + y];
            }
            for bend in &mut block.seat.bends {
                *bend = [bend[0] + x, bend[1] + y];
            }
        });
    }
}

pub fn apart(program: &Program, blocks: &mut [Block]) {
    let mut known = Vec::new();
    each(program, |_, block| known.extend(block.seat.at));
    let hits = |blocks: &[Block]| {
        let mut hit = false;
        for block in blocks {
            block.walk(&mut |block| hit |= block.seat.at.is_some_and(|at| known.contains(&at)));
        }
        hit
    };
    while hits(blocks) {
        shift_all(blocks, [24.0, 24.0]);
    }
}

pub fn shift(program: &mut Program, picked: &[Seated], [mut x, y]: [f32; 2]) -> Vec<Seated> {
    let mut others = Vec::new();
    each(program, |_, block| {
        others.extend(block.seat.at.filter(|at| !picked.contains(at)));
    });
    let next = |at: &Seated, x: f32| [(at[0] + x).round(), (at[1] + y).round()];
    while picked.iter().any(|at| others.contains(&next(at, x))) {
        x += 1.0;
    }
    let mut moved = Vec::new();
    each_mut(program, |block| {
        let Some(at) = block.seat.at.filter(|at| picked.contains(at)) else {
            return;
        };
        let next = next(&at, x);
        block.seat.at = Some(next);
        moved.push(next);
        for bend in &mut block.seat.bends {
            *bend = [(bend[0] + x).round(), (bend[1] + y).round()];
        }
    });
    moved
}

pub fn remove(program: &mut Program, picked: &[Seated]) -> bool {
    let mut done = false;
    for at in picked {
        let Some(own) = find(program, *at) else { continue };
        for block in tree::take(program, &own, false) {
            done = true;
            for fill in block.slots {
                if let Fill::Block(inner) = fill {
                    free(program, vec![*inner]);
                }
            }
            for arm in block.arms {
                free(program, arm);
            }
        }
    }
    done
}

pub fn copy(program: &Program, picked: &[Seated]) -> Vec<Stack> {
    let mut rest = program.clone();
    rest.notes.clear();
    let mut others = Vec::new();
    each(program, |_, block| {
        others.extend(block.seat.at.filter(|at| !picked.contains(at)));
    });
    remove(&mut rest, &others);
    rest.stacks
}

pub fn paste(program: &mut Program, stacks: &[Stack], at: Option<[f32; 2]>) -> Vec<Seated> {
    let mut low = [f32::MAX; 2];
    let whole = stacks.iter().flat_map(|stack| &stack.blocks);
    whole.for_each(|block| {
        block.walk(&mut |block| {
            if let Some([x, y]) = block.seat.at {
                low = [low[0].min(x), low[1].min(y)];
            }
        });
    });
    let by = at
        .filter(|_| low[0] < f32::MAX)
        .map_or([32.0; 2], |at| [at[0] - low[0], at[1] - low[1]]);
    let by = by.map(f32::round);
    let mut blocks: Vec<Vec<Block>> = stacks.iter().map(|stack| stack.blocks.clone()).collect();
    let mut all: Vec<Block> = Vec::new();
    let sizes: Vec<_> = blocks.iter().map(Vec::len).collect();
    blocks.iter_mut().for_each(|own| all.append(own));
    shift_all(&mut all, by);
    apart(program, &mut all);
    let mut seats = Vec::new();
    for size in sizes {
        let own: Vec<_> = all.drain(..size).collect();
        own.iter()
            .for_each(|block| block.walk(&mut |block| seats.extend(block.seat.at)));
        let at = own.first().and_then(|block| block.seat.at).unwrap_or_default();
        program.stacks.push(Stack { at, blocks: own });
    }
    seats
}

pub fn family(program: &Program, at: Seated) -> Vec<Seated> {
    let Some(own) = find(program, at) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for block in &program.stacks[own.stack].blocks {
        block.walk(&mut |block| found.extend(block.seat.at));
    }
    found
}

pub fn after(program: &Program, at: Seated) -> Vec<Seated> {
    let Some(own) = find(program, at) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    each(program, |other, block| {
        if holds(&own, other, true) {
            found.extend(block.seat.at);
        }
    });
    found
}

pub fn strip(blocks: &mut [Block]) {
    for block in blocks {
        block.walk_mut(&mut |block| block.seat = Seat::default());
    }
}

#[cfg(test)]
mod tests;

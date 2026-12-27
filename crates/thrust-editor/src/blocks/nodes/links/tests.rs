use super::*;
use thrust_play_build::blocks::{find as kind, mark};

fn node(id: &str, x: f32) -> Block {
    let mut block = Block::new(kind(id).unwrap());
    block.seat.at = Some([x, 0.0]);
    block
}

fn sample() -> Program {
    let mut repeat = node("repeat", 2.0);
    repeat.slots[0] = Fill::Block(Box::new(node("add", 3.0)));
    repeat.arms[0] = vec![node("jump", 4.0), node("show", 5.0)];
    let blocks = vec![node("when_start", 1.0), repeat, node("hide", 6.0)];
    let mut program = Program::default();
    program.stacks.push(Stack { at: [0.0; 2], blocks });
    program.stacks.push(Stack {
        at: [0.0; 2],
        blocks: vec![node("random", 7.0)],
    });
    program.stacks.push(Stack {
        at: [0.0; 2],
        blocks: vec![node("show", 8.0)],
    });
    program
}

fn wires(program: &Program) -> Vec<(Pin, Pin)> {
    let mut found = Vec::new();
    each(program, |_, block| {
        let at = block.seat.at.unwrap();
        let slots = (0..block.slots.len()).map(|slot| Pin::Slot(at, slot));
        for pin in slots.chain([Pin::Into(at)]) {
            found.extend(source(program, pin).map(|from| (from, pin)));
        }
    });
    found
}

#[test]
fn moving_nodes_keeps_every_link_and_the_meaning() {
    let mut program = sample();
    let (count, meaning) = (wires(&program).len(), mark(&program));
    let moved = shift(&mut program, &[[2.0, 0.0], [5.0, 0.0]], [300.0, 40.4]);
    assert_eq!(moved, [[302.0, 40.0], [305.0, 40.0]]);
    assert_eq!((wires(&program).len(), mark(&program)), (count, meaning));
    let read = Program::read(&program.show()).unwrap();
    assert_eq!((read.stacks, mark(&program)), (program.stacks, meaning));
}

#[test]
fn both_ends_of_a_wire_find_each_other() {
    let program = sample();
    let found = wires(&program);
    assert_eq!(found.len(), 5);
    for (from, to) in found {
        assert_eq!(target(&program, from), Some(to));
    }
}

#[test]
fn a_new_wire_replaces_the_old_one_and_loses_no_node() {
    let mut program = sample();
    let count = |program: &Program| {
        let mut count = 0;
        each(program, |_, _| count += 1);
        count
    };
    let all = count(&program);
    let (from, to) = (Pin::Next([1.0, 0.0]), Pin::Into([8.0, 0.0]));
    assert_eq!(link(&mut program, to, from), Ok(true));
    assert_eq!(source(&program, to), Some(from));
    assert_eq!(source(&program, Pin::Into([2.0, 0.0])), None);
    assert_eq!(count(&program), all);
    let slot = Pin::Slot([2.0, 0.0], 0);
    assert_eq!(link(&mut program, Pin::Value([7.0, 0.0]), slot), Ok(true));
    assert_eq!(source(&program, slot), Some(Pin::Value([7.0, 0.0])));
    assert_eq!(target(&program, Pin::Value([3.0, 0.0])), None);
    assert_eq!(count(&program), all);
    assert!(unlink(&mut program, slot) && !unlink(&mut program, slot));
    assert_eq!(count(&program), all);
}

#[test]
fn loops_and_unlike_pins_are_refused() {
    let program = sample();
    let judge = |one, two| judge(&program, one, two).err();
    let first = Pin::Into([2.0, 0.0]);
    assert_eq!(judge(Pin::Next([6.0, 0.0]), first), Some(Refusal::Loop));
    assert_eq!(judge(Pin::Next([5.0, 0.0]), first), Some(Refusal::Loop));
    assert_eq!(judge(Pin::Next([2.0, 0.0]), first), Some(Refusal::Own));
    assert_eq!(judge(Pin::Value([7.0, 0.0]), first), Some(Refusal::Kind));
    assert_eq!(judge(first, Pin::Into([6.0, 0.0])), Some(Refusal::Kind));
}

#[test]
fn a_used_value_is_copied_for_the_second_place() {
    let mut program = sample();
    let (value, slot) = (Pin::Value([3.0, 0.0]), Pin::Slot([7.0, 0.0], 0));
    assert_eq!(link(&mut program, value, slot), Ok(true));
    assert_eq!(target(&program, value), Some(Pin::Slot([2.0, 0.0], 0)));
    assert_ne!(source(&program, slot), Some(value));
    assert!(source(&program, slot).is_some());
}

#[test]
fn a_node_goes_into_a_wire_and_out_of_it() {
    let mut program = sample();
    assert!(insert(&mut program, [5.0, 0.0], [8.0, 0.0]));
    assert_eq!(
        source(&program, Pin::Into([5.0, 0.0])),
        Some(Pin::Next([8.0, 0.0]))
    );
    assert!(!insert(&mut program, [2.0, 0.0], [7.0, 0.0]));
    assert!(remove(&mut program, &[[2.0, 0.0]]));
    assert_eq!(
        source(&program, Pin::Into([6.0, 0.0])),
        Some(Pin::Next([1.0, 0.0]))
    );
    assert_eq!(family(&program, [4.0, 0.0]).len(), 3);
    assert!(get(&program, [3.0, 0.0]).is_some());
}

#[test]
fn copies_keep_the_links_between_them_and_get_their_own_place() {
    let mut program = sample();
    let picked = [[2.0, 0.0], [4.0, 0.0], [5.0, 0.0]];
    let copied = copy(&program, &picked);
    assert_eq!(copied.len(), 1);
    let first = paste(&mut program, &copied, None);
    let second = paste(&mut program, &copied, None);
    assert_eq!((first.len(), second.len()), (3, 3));
    assert!(first.iter().all(|at| !second.contains(at)));
    assert_eq!(after(&program, first[0]).len(), 3);
}

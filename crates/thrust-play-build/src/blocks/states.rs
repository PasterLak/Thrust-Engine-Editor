use super::model::{Block, Fill, Program};

pub enum Step<'a> {
    Do(&'a Block),
    Stop,
    Gone,
    Back,
    Call(usize, usize, &'a Block),
    Wait(&'a Block, usize, usize),
    Waits,
    Glide(&'a Block, usize, usize),
    Gliding(usize),
    Swing(&'a Block, usize, usize),
    Swinging(usize),
    Go(usize),
    Pause(usize),
    Until(&'a Block),
    Tell(&'a Block),
    Ask(&'a Block, Vec<usize>),
    Count(&'a Block, usize, usize),
    Left(usize, usize),
    Leave(&'a Block, usize),
    Branch(&'a Block, usize, usize),
}

pub type States<'a> = Vec<Vec<Step<'a>>>;

pub struct Walk<'a> {
    program: &'a Program,
    states: States<'a>,
    marks: Vec<Option<&'a Block>>,
    calls: Vec<(&'a str, usize)>,
    slots: usize,
}

fn waits(block: &Block) -> bool {
    let own = matches!(
        block.is.id,
        "wait"
            | "wait_until"
            | "glide"
            | "turn_slowly"
            | "say_for"
            | "tell"
            | "ask_two"
            | "ask_three"
            | "repeat"
            | "forever"
            | "repeat_until"
            | "stop"
            | "remove"
            | "do"
            | "back"
    );
    own || block.arms.iter().flatten().any(waits)
}

impl<'a> Walk<'a> {
    pub fn over(program: &'a Program, blocks: &'a [Block]) -> Self {
        let mut walk = Self {
            program,
            states: Vec::new(),
            marks: Vec::new(),
            calls: Vec::new(),
            slots: 0,
        };
        let first = walk.state(None);
        walk.arm(blocks, first, Step::Stop);
        let mut done = 0;
        while let Some((name, entry)) = walk.calls.get(done).copied() {
            walk.slots = program.inputs(name).len();
            walk.arm(program.defined(name).unwrap_or_default(), entry, Step::Back);
            done += 1;
        }
        walk
    }

    pub fn states(self) -> States<'a> {
        self.states
    }

    pub fn running(&self, at: usize) -> Option<&'a Block> {
        self.marks.get(at.checked_sub(1)?).copied().flatten()
    }

    fn state(&mut self, mark: Option<&'a Block>) -> usize {
        self.marks.push(mark);
        self.states.push(Vec::new());
        self.states.len()
    }

    fn put(&mut self, state: usize, step: Step<'a>) {
        self.states[state - 1].push(step);
    }

    fn kept(&mut self, count: usize) -> usize {
        self.slots += count;
        self.slots - count
    }

    fn arm(&mut self, blocks: &'a [Block], from: usize, end: Step<'a>) {
        let mut now = from;
        for block in blocks {
            match self.flow(block, now) {
                Some(next) => now = next,
                None => return,
            }
        }
        self.put(now, end);
    }

    fn call(&mut self, block: &'a Block, now: usize) -> usize {
        let Some(Fill::Plain(name)) = block.slots.first() else {
            return now;
        };
        if self.program.defined(name).is_none() {
            return now;
        }
        let known = self.calls.iter().find(|(known, _)| known == name);
        let entry = known.map(|(_, entry)| *entry);
        let entry = entry.unwrap_or_else(|| {
            let entry = self.state(None);
            self.calls.push((name, entry));
            entry
        });
        let after = self.state(None);
        self.put(now, Step::Call(entry, after, block));
        after
    }

    fn flow(&mut self, block: &'a Block, now: usize) -> Option<usize> {
        if !waits(block) {
            self.put(now, Step::Do(block));
            return Some(now);
        }
        let end = match block.is.id {
            "stop" => Some(Step::Stop),
            "remove" => Some(Step::Gone),
            "back" => Some(Step::Back),
            "do" => return Some(self.call(block, now)),
            _ => None,
        };
        if let Some(end) = end {
            self.put(now, end);
            return None;
        }
        let next = self.state(Some(block));
        match block.is.id {
            "wait" | "say_for" => {
                let says = block.is.id == "say_for";
                if says {
                    self.put(now, Step::Do(block));
                }
                self.put(now, Step::Wait(block, usize::from(says), next));
                self.put(next, Step::Waits);
            }
            "glide" => {
                let kept = self.kept(3);
                self.put(now, Step::Glide(block, kept, next));
                self.put(next, Step::Gliding(kept));
            }
            "turn_slowly" => {
                let kept = self.kept(2);
                self.put(now, Step::Swing(block, kept, next));
                self.put(next, Step::Swinging(kept));
            }
            "wait_until" => {
                self.put(now, Step::Go(next));
                self.put(next, Step::Until(block));
            }
            "tell" => {
                self.put(now, Step::Go(next));
                self.put(next, Step::Tell(block));
            }
            "ask_two" | "ask_three" => {
                let after = self.state(None);
                let arms: Vec<_> = block.arms.iter().map(|_| self.state(None)).collect();
                self.put(now, Step::Go(next));
                self.put(next, Step::Ask(block, arms.clone()));
                for (arm, entry) in block.arms.iter().zip(arms) {
                    self.arm(arm, entry, Step::Go(after));
                }
                return Some(after);
            }
            "forever" => {
                self.put(now, Step::Go(next));
                self.arm(&block.arms[0], next, Step::Pause(next));
                return None;
            }
            "repeat" | "at_once" => {
                let (kept, after) = (self.kept(1), self.state(None));
                self.put(now, Step::Count(block, kept, next));
                self.put(next, Step::Left(kept, after));
                let end = if block.is.id == "repeat" {
                    Step::Pause(next)
                } else {
                    Step::Go(next)
                };
                self.arm(&block.arms[0], next, end);
                return Some(after);
            }
            "repeat_until" => {
                let after = self.state(None);
                self.put(now, Step::Go(next));
                self.put(next, Step::Leave(block, after));
                self.arm(&block.arms[0], next, Step::Pause(next));
                return Some(after);
            }
            _ => {
                let after = self.state(None);
                let other = if block.arms.len() > 1 {
                    self.state(None)
                } else {
                    after
                };
                self.put(now, Step::Branch(block, next, other));
                self.arm(&block.arms[0], next, Step::Go(after));
                if let Some(arm) = block.arms.get(1) {
                    self.arm(arm, other, Step::Go(after));
                }
                return Some(after);
            }
        }
        Some(next)
    }
}

use super::works::{Work, Worth, function, number, text, work};
use thrust_play::blocks::{self as run, Flow, Me};
use thrust_play::lua::slots::{Cell, Cells, Play};
use thrust_play_build::blocks::{self, Block, Fill, Form, Program, Slot, Step, Type, Variable, Walk};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    shared: bool,
    place: usize,
}

pub struct Stand<'a, 'w> {
    pub me: &'a mut Me<'w>,
    pub flow: &'a mut Flow,
    pub cells: Cells<'a>,
}

pub const MOST: usize = 6;
#[cfg(test)]
pub const QUICK: [&str; 10] = [
    "add", "subtract", "multiply", "divide", "less", "more", "and", "or", "same", "not",
];

#[derive(Clone, Copy)]
enum Sum {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Clone, Copy)]
enum Test {
    Less,
    More,
    And,
    Or,
    Same,
    Alike,
}

enum Ask {
    Known(Worth<'static>),
    Sum(Sum, Box<[Ask; 2]>),
    Test(Test, Box<[Ask; 2]>),
    Not(Box<Ask>),
    Variable(Home),
    Work(Work, Vec<Ask>),
    Turned(Type, Box<Ask>),
}

enum Deed {
    Ask(Ask),
    Set(Home, Ask),
    Change(Home, Ask),
    If(Ask, Vec<Deed>, Vec<Deed>),
    AtOnce(Ask, Vec<Deed>),
    Stop,
    Gone,
    Back,
    Call(u32, u32, Vec<Ask>),
    Wait(Ask, u32),
    Waits,
    Glide([Ask; 3], usize, u32),
    Gliding(usize),
    Swing([Ask; 3], usize, u32),
    Swinging(usize),
    Go(u32),
    Pause(u32),
    Until(Ask),
    Tell(Ask),
    Choose(Vec<Ask>, Vec<u32>),
    Count(Ask, bool, usize, u32),
    Left(usize, u32),
    Leave(Ask, u32),
    Branch(Ask, u32, u32),
}

#[derive(PartialEq)]
enum Then {
    On,
    Again,
    Rest,
}

struct Line {
    event: Ask,
    states: Vec<Vec<Deed>>,
}

pub struct Player {
    code: u32,
    lines: Vec<Line>,
}

struct Maker<'a> {
    program: &'a Program,
    shared: &'a [String],
}

impl Stand<'_, '_> {
    pub fn cell(&self, home: Home) -> Option<&Cell> {
        let cells = if home.shared {
            &*self.cells.all
        } else {
            &*self.cells.own
        };
        cells.get(home.place)
    }

    pub fn cell_mut(&mut self, home: Home) -> Option<&mut Cell> {
        let cells = if home.shared {
            &mut *self.cells.all
        } else {
            &mut *self.cells.own
        };
        cells.get_mut(home.place)
    }

    fn worth<'k>(&mut self, ask: &'k Ask) -> Worth<'k> {
        match ask {
            Ask::Known(worth) => worth.lent(),
            Ask::Sum(..) => Worth::Number(self.number(ask)),
            Ask::Test(..) | Ask::Not(_) => Worth::Flag(self.flag(ask)),
            Ask::Variable(home) => match self.cell(*home) {
                Some(Cell::Number(value)) => Worth::Number(*value),
                Some(Cell::Text(text)) => Worth::Text(text.clone()),
                Some(Cell::Flag(flag)) => Worth::Flag(*flag),
                Some(Cell::List(list)) => Worth::List(list.clone()),
                _ => Worth::Number(0.0),
            },
            Ask::Work(work, asks) => {
                let mut given = [const { Worth::Nothing }; MOST];
                for (place, ask) in given.iter_mut().zip(asks) {
                    *place = self.worth(ask);
                }
                work(self, &given[..asks.len().min(MOST)])
            }
            Ask::Turned(kind, ask) => self.worth(ask).into_type(*kind),
        }
    }

    fn number(&mut self, ask: &Ask) -> f32 {
        match ask {
            Ask::Known(Worth::Number(value)) => *value,
            Ask::Variable(home) => match self.cell(*home) {
                Some(Cell::Number(value)) => *value,
                _ => 0.0,
            },
            Ask::Sum(sum, sides) => {
                let (one, other) = (self.number(&sides[0]), self.number(&sides[1]));
                match sum {
                    Sum::Add => one + other,
                    Sum::Subtract => one - other,
                    Sum::Multiply => one * other,
                    Sum::Divide => run::divide(one, other),
                }
            }
            _ => number(&[self.worth(ask)], 0),
        }
    }

    fn flag(&mut self, ask: &Ask) -> bool {
        match ask {
            Ask::Test(test, sides) => {
                let [one, other] = &**sides;
                match test {
                    Test::Less => self.number(one) < self.number(other),
                    Test::More => self.number(one) > self.number(other),
                    Test::Same => self.same(one, other),
                    Test::Alike => run::alike(self.number(one), self.number(other)),
                    Test::And => self.flag(one) & self.flag(other),
                    Test::Or => self.flag(one) | self.flag(other),
                }
            }
            Ask::Not(inner) => !self.flag(inner),
            _ => self.worth(ask) == Worth::Flag(true),
        }
    }

    fn seen<'k>(&'k self, ask: &'k Ask) -> Option<&'k str> {
        match ask {
            Ask::Known(Worth::Text(text)) => Some(text),
            Ask::Variable(home) => match self.cell(*home) {
                Some(Cell::Text(text)) => Some(text),
                _ => None,
            },
            _ => None,
        }
    }

    fn same(&mut self, one: &Ask, other: &Ask) -> bool {
        if let (Some(one), Some(other)) = (self.seen(one), self.seen(other)) {
            return one == other;
        }
        let (one, other) = ([self.worth(one)], [self.worth(other)]);
        text(&one, 0) == text(&other, 0)
    }

    fn set(&mut self, home: Home, worth: Worth) {
        match (self.cell_mut(home), worth) {
            (Some(Cell::Number(own)), Worth::Number(value)) => *own = value,
            (Some(Cell::Text(own)), Worth::Text(text)) => *own = text,
            (Some(Cell::Text(own)), Worth::Said(text)) => text.clone_into(own),
            (Some(Cell::Flag(own)), Worth::Flag(flag)) => *own = flag,
            (Some(Cell::List(own)), Worth::List(list)) => *own = list,
            _ => {}
        }
    }

    fn change(&mut self, home: Home, more: f32) {
        match self.cell_mut(home) {
            Some(Cell::Number(own)) => *own += more,
            Some(Cell::Text(own)) => *own = run::text(run::number(own) + more),
            Some(Cell::Flag(own)) => *own = more != 0.0,
            _ => {}
        }
    }

    fn all_of(&mut self, deeds: &[Deed]) -> Then {
        for deed in deeds {
            let then = self.act(deed);
            if then != Then::On {
                return then;
            }
        }
        Then::On
    }

    fn act(&mut self, deed: &Deed) -> Then {
        match deed {
            Deed::Ask(ask) => {
                self.worth(ask);
            }
            Deed::Set(home, ask) => {
                let worth = self.worth(ask);
                self.set(*home, worth);
            }
            Deed::Change(home, ask) => {
                let more = self.number(ask);
                self.change(*home, more);
            }
            Deed::If(ask, yes, no) => {
                let arm = if self.flag(ask) { yes } else { no };
                return self.all_of(arm);
            }
            Deed::AtOnce(ask, deeds) => {
                for _ in 0..run::at_once(self.number(ask)) {
                    self.all_of(deeds);
                }
            }
            Deed::Stop => {
                self.flow.at = 0;
                return Then::Rest;
            }
            Deed::Gone => {
                self.me.gone = true;
                return Then::Rest;
            }
            Deed::Back => self.flow.back(),
            Deed::Call(entry, after, asks) => {
                let mut given = [0.0; blocks::MOST_INPUTS];
                for (place, ask) in given.iter_mut().zip(asks) {
                    *place = self.number(ask);
                }
                let count = asks.len().min(given.len());
                self.flow.call(*entry, *after, &given[..count]);
            }
            Deed::Wait(ask, next) => {
                self.flow.wait = self.number(ask);
                self.flow.at = *next;
            }
            Deed::Waits => {
                if self.flow.waits(self.me.delta) {
                    return Then::Rest;
                }
            }
            Deed::Glide([seconds, x, y], kept, next) => {
                self.flow.wait = self.number(seconds);
                let x = self.number(x);
                self.flow.keep(*kept, x);
                let y = self.number(y);
                self.flow.keep(kept + 1, y);
                self.flow.keep(kept + 2, self.me.position().z);
                self.flow.at = *next;
            }
            Deed::Gliding(kept) => {
                let to = [0, 1, 2].map(|axis| self.flow.kept(kept + axis));
                self.me.glide(self.flow.wait, to);
                if self.flow.waits(self.me.delta) {
                    return Then::Rest;
                }
            }
            Deed::Swing([degrees, axis, seconds], kept, next) => {
                self.flow.wait = run::moment(self.number(seconds));
                let axis = [self.worth(axis)];
                let axis = self.me.axis(text(&axis, 0));
                self.flow.keep(*kept, axis as f32);
                let speed = self.number(degrees) / self.flow.wait;
                self.flow.keep(kept + 1, speed);
                self.flow.at = *next;
            }
            Deed::Swinging(kept) => {
                let [axis, speed] = [0, 1].map(|place| self.flow.kept(kept + place));
                self.me.swing(self.flow.wait, axis as usize, speed);
                if self.flow.waits(self.me.delta) {
                    return Then::Rest;
                }
            }
            Deed::Go(next) => self.flow.at = *next,
            Deed::Pause(next) => {
                self.flow.at = *next;
                return Then::Rest;
            }
            Deed::Until(ask) => {
                if !self.flag(ask) {
                    return Then::Rest;
                }
            }
            Deed::Tell(words) => {
                let words = self.worth(words);
                if !self.me.tell(text(&[words], 0), None, 0.0, None) {
                    return Then::Rest;
                }
            }
            Deed::Choose(words, arms) => {
                let words = words.iter().map(|own| text(&[self.worth(own)], 0).to_owned());
                let words = words.collect();
                let Some(place) = self.me.ask(words) else {
                    return Then::Rest;
                };
                self.flow.at = arms[place.clamp(1, arms.len()) - 1];
            }
            Deed::Count(ask, once, kept, next) => {
                let count = self.number(ask);
                let count = if *once {
                    run::at_once(count) as f32
                } else {
                    run::times(count)
                };
                self.flow.keep(*kept, count);
                self.flow.at = *next;
            }
            Deed::Left(kept, after) => {
                let left = self.flow.kept(*kept);
                if left < 0.5 {
                    self.flow.at = *after;
                    return Then::Again;
                }
                self.flow.keep(*kept, left - 1.0);
            }
            Deed::Leave(ask, after) => {
                if self.flag(ask) {
                    self.flow.at = *after;
                    return Then::Again;
                }
            }
            Deed::Branch(ask, next, other) => {
                self.flow.at = if self.flag(ask) { *next } else { *other };
            }
        }
        Then::On
    }

    fn follow(&mut self, line: &Line) {
        if self.flag(&line.event) {
            self.flow.start();
        }
        let mut turns = 0;
        while !self.me.gone && turns < run::TURNS {
            turns += 1;
            let state = (self.flow.at as usize).checked_sub(1);
            let Some(state) = state.and_then(|state| line.states.get(state)) else {
                return;
            };
            if self.all_of(state) == Then::Rest {
                return;
            }
        }
    }
}

impl Play for Player {
    fn code(&self) -> u32 {
        self.code
    }

    fn flows(&self) -> usize {
        self.lines.len()
    }

    fn step(&self, mut cells: Cells, me: &mut Me, flows: &mut [Flow]) {
        for (line, flow) in self.lines.iter().zip(flows) {
            let cells = cells.again();
            let mut stand = Stand { me, flow, cells };
            stand.follow(line);
        }
    }
}

impl Player {
    pub fn new(program: &Program, shared: &[String]) -> Self {
        let program = &program.placed();
        let maker = Maker { program, shared };
        let lines = program.flows().map(|stack| Line {
            event: maker.filled(&stack.blocks[0]),
            states: Walk::over(program, &stack.blocks[1..])
                .states()
                .iter()
                .map(|steps| steps.iter().filter_map(|step| maker.step(step)).collect())
                .collect(),
        });
        Self {
            code: blocks::mark(program),
            lines: lines.collect(),
        }
    }
}

impl Maker<'_> {
    fn home(&self, variable: &Variable) -> Option<Home> {
        let name = blocks::field(&variable.name);
        let place = if variable.shared {
            self.shared.iter().position(|known| *known == name)
        } else {
            let mut own = self.program.variables.iter().filter(|known| !known.shared);
            own.position(|known| known.name == variable.name)
        };
        Some(Home {
            shared: variable.shared,
            place: place?,
        })
    }

    fn named(&self, block: &Block, place: usize) -> Option<(&Variable, Home)> {
        let Some(Fill::Plain(name)) = block.slots.get(place) else {
            return None;
        };
        let variable = self.program.variable(name)?;
        Some((variable, self.home(variable)?))
    }

    fn value(&self, block: &Block) -> Ask {
        match (block.is.id, block.slots.first()) {
            ("variable", _) => {
                let found = self.named(block, 0);
                found.map_or(Ask::Known(Worth::Number(0.0)), |(_, home)| Ask::Variable(home))
            }
            ("given", _) => match (block.slots.get(1), work("given")) {
                (Some(Fill::Plain(place)), Some(work)) => {
                    let place = Worth::Number(blocks::decimal_of(place));
                    Ask::Work(work, vec![Ask::Known(place)])
                }
                _ => Ask::Known(Worth::Number(0.0)),
            },
            ("function", Some(Fill::Plain(name))) => {
                Ask::Work(function(name), vec![self.slot(block, 1, Type::Number)])
            }
            _ => self.filled(block),
        }
    }

    fn slot(&self, block: &Block, place: usize, wanted: Type) -> Ask {
        Ask::Known(match block.slots.get(place) {
            Some(Fill::Block(inner)) => {
                let ask = self.value(inner);
                return if blocks::type_of(self.program, inner) == wanted {
                    ask
                } else {
                    Ask::Turned(wanted, Box::new(ask))
                };
            }
            Some(Fill::Plain(text)) => match wanted {
                Type::Number => Worth::Number(blocks::decimal_of(text)),
                Type::Text => Worth::Text(text.clone()),
                Type::Flag => Worth::Flag(matches!(text.as_str(), "yes" | "true")),
                Type::List => Worth::List(run::list(text)),
            },
            None => Worth::Nothing,
        })
    }

    fn quick(&self, block: &Block) -> Option<Ask> {
        let sides = |kind: Type| Box::new([0, 1].map(|place| self.slot(block, place, kind)));
        let sum = |sum: Sum| Some(Ask::Sum(sum, sides(Type::Number)));
        let test = |test: Test, kind: Type| Some(Ask::Test(test, sides(kind)));
        match block.is.id {
            "add" => sum(Sum::Add),
            "subtract" => sum(Sum::Subtract),
            "multiply" => sum(Sum::Multiply),
            "divide" => sum(Sum::Divide),
            "less" => test(Test::Less, Type::Number),
            "more" => test(Test::More, Type::Number),
            "and" => test(Test::And, Type::Flag),
            "or" => test(Test::Or, Type::Flag),
            "same" if blocks::compares_numbers(self.program, block) => test(Test::Alike, Type::Number),
            "same" => test(Test::Same, Type::Text),
            "not" => Some(Ask::Not(Box::new(self.slot(block, 0, Type::Flag)))),
            _ => None,
        }
    }

    fn filled(&self, block: &Block) -> Ask {
        let empty = Ask::Known(match block.is.form {
            Form::Value(Type::Text) => Worth::Text(String::new()),
            Form::Value(Type::Flag) => Worth::Flag(false),
            Form::Value(_) => Worth::Number(0.0),
            _ => Worth::Nothing,
        });
        if let Some(ask) = self.quick(block) {
            return ask;
        }
        let Some(work) = work(block.is.id) else {
            return empty;
        };
        let mut given = Vec::new();
        for (place, slot) in block.is.slots.iter().enumerate() {
            match (slot, &block.slots[place]) {
                (Slot::List, Fill::Plain(_)) => match self.named(block, place) {
                    Some((variable, home)) if variable.kind == Type::List => {
                        given.push(Ask::Known(Worth::Spot(home)));
                    }
                    _ => return empty,
                },
                (Slot::Color(_), Fill::Plain(text)) => {
                    let sides = blocks::color(text).map(|side| Ask::Known(Worth::Number(side)));
                    given.extend(sides);
                }
                _ => given.push(self.slot(block, place, slot.wants())),
            }
        }
        Ask::Work(work, given)
    }

    fn deeds(&self, arm: Option<&Vec<Block>>) -> Vec<Deed> {
        let blocks = arm.into_iter().flatten();
        blocks.filter_map(|block| self.deed(block)).collect()
    }

    fn deed(&self, block: &Block) -> Option<Deed> {
        Some(match block.is.id {
            "set" => {
                let (variable, home) = self.named(block, 0)?;
                Deed::Set(home, self.slot(block, 1, variable.kind))
            }
            "change" => match self.named(block, 0)? {
                (variable, _) if variable.kind == Type::List => return None,
                (_, home) => Deed::Change(home, self.slot(block, 1, Type::Number)),
            },
            "if" | "if_else" => Deed::If(
                self.slot(block, 0, Type::Flag),
                self.deeds(block.arms.first()),
                self.deeds(block.arms.get(1)),
            ),
            "at_once" => Deed::AtOnce(self.slot(block, 0, Type::Number), self.deeds(block.arms.first())),
            _ => Deed::Ask(self.filled(block)),
        })
    }

    fn step(&self, step: &Step) -> Option<Deed> {
        let flag = |block: &Block| self.slot(block, 0, Type::Flag);
        let number = |block: &Block, place: usize| self.slot(block, place, Type::Number);
        Some(match *step {
            Step::Do(block) => return self.deed(block),
            Step::Stop => Deed::Stop,
            Step::Gone => Deed::Gone,
            Step::Back => Deed::Back,
            Step::Call(entry, after, block) => Deed::Call(
                entry as u32,
                after as u32,
                (1..block.slots.len()).map(|place| number(block, place)).collect(),
            ),
            Step::Wait(block, place, next) => Deed::Wait(number(block, place), next as u32),
            Step::Waits => Deed::Waits,
            Step::Glide(block, kept, next) => {
                Deed::Glide([0, 1, 2].map(|place| number(block, place)), kept, next as u32)
            }
            Step::Gliding(kept) => Deed::Gliding(kept),
            Step::Swing(block, kept, next) => Deed::Swing(
                [
                    number(block, 0),
                    self.slot(block, 1, Type::Text),
                    number(block, 2),
                ],
                kept,
                next as u32,
            ),
            Step::Swinging(kept) => Deed::Swinging(kept),
            Step::Go(next) => Deed::Go(next as u32),
            Step::Pause(next) => Deed::Pause(next as u32),
            Step::Until(block) => Deed::Until(flag(block)),
            Step::Tell(block) => Deed::Tell(self.slot(block, 0, Type::Text)),
            Step::Ask(block, ref arms) => Deed::Choose(
                (0..arms.len())
                    .map(|place| self.slot(block, place, Type::Text))
                    .collect(),
                arms.iter().map(|arm| *arm as u32).collect(),
            ),
            Step::Count(block, kept, next) => {
                Deed::Count(number(block, 0), block.is.id == "at_once", kept, next as u32)
            }
            Step::Left(kept, after) => Deed::Left(kept, after as u32),
            Step::Leave(block, after) => Deed::Leave(flag(block), after as u32),
            Step::Branch(block, next, other) => Deed::Branch(flag(block), next as u32, other as u32),
        })
    }
}

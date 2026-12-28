mod body;
mod tests;
mod value;

use super::packs::{self, Pack};
use super::to_lua::{STAND_IN, exchanged};
use super::{Block, Fill, Note, Program, Stack, Type, Variable, field, find};
use crate::script::flows::{global, waiting_names};
use crate::script::lexer::{Sort, Token, tokens};
use crate::script::names::mentions;
use crate::script::print;
use crate::script::tree::{Do, Expr, Function, Key, Stat, What, read};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turned {
    pub program: Program,
    pub pieces: usize,
    pub renamed: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
enum Seen {
    Variable(String, usize),
    Input,
    Delta,
    Raw,
}

#[derive(Default)]
struct Reader {
    me: String,
    part: Vec<(String, Option<Type>)>,
    shared: Vec<(String, Option<Type>)>,
    packs: Vec<&'static Pack>,
    owns: Vec<(String, usize)>,
    waiting: Vec<String>,
    bad_owns: BTreeSet<String>,
    bad_locals: BTreeSet<usize>,
    now: String,
    inside: bool,
    seen: Vec<(String, Seen)>,
    program: Program,
}

pub(super) fn made(id: &str, slots: Vec<Fill>) -> Block {
    let kind = find(id).unwrap_or(&super::KINDS[0]);
    let mut block = Block::new(kind);
    if id == "do" {
        block.slots.resize(slots.len(), Fill::Plain("0".into()));
    }
    for (own, given) in block.slots.iter_mut().zip(slots) {
        *own = given;
    }
    block
}

fn said(text: impl Into<String>) -> Fill {
    Fill::Plain(text.into())
}

fn starting(value: &Expr) -> Option<(Type, String)> {
    if let Some(number) = super::speech::said(value) {
        return Some((Type::Number, super::to_lua::decimal(number as f32)));
    }
    if let Some(list) = super::speech::texts(value) {
        let plain = |item: &&str| !item.contains(',') && item.trim() == *item && !item.is_empty();
        return list.iter().all(plain).then(|| (Type::List, list.join(", ")));
    }
    match &value.what {
        What::Text(text) => Some((Type::Text, text.clone())),
        What::Flag(flag) => Some((Type::Flag, if *flag { "yes" } else { "no" }.into())),
        _ => None,
    }
}

fn renamed(text: &str) -> (String, Vec<(String, String)>) {
    let mut text = text.to_owned();
    let mut all = Vec::new();
    let Ok(block) = read(&text) else {
        return (text, all);
    };
    for own in &block.list {
        for (_, fields) in tables(own) {
            for (key, _) in fields {
                if let Key::Named(name) = key
                    && field(name) != *name
                {
                    all.push((name.clone(), field(name)));
                }
            }
        }
    }
    for (old, new) in &all {
        let Ok((list, _)) = tokens(&text) else { break };
        let named = |token: &&Token| token.sort == Sort::Name && text[token.from..token.to] == *old;
        let places: Vec<_> = list
            .iter()
            .filter(named)
            .map(|token| (token.from, token.to))
            .collect();
        for (from, to) in places.into_iter().rev() {
            text.replace_range(from..to, new);
        }
    }
    (text, all)
}

fn tables(own: &Stat) -> Vec<(&'static str, &Vec<(Key, Expr)>)> {
    let call = match &own.what {
        Do::Call(call) => call,
        Do::Local(_, values) if values.len() == 1 => &values[0],
        _ => return Vec::new(),
    };
    let found = ["part", "shared"].into_iter().filter_map(|word| {
        let given = global(call, word)?;
        match given.first().map(|own| &own.what) {
            Some(What::Table(fields)) => Some((word, fields)),
            _ => None,
        }
    });
    found.collect()
}

fn unquoted(own: &Expr) -> Option<&str> {
    match &own.what {
        What::Text(text) => Some(text),
        _ => None,
    }
}

pub fn from_lua(text: &str) -> Result<Turned, String> {
    let (text, renamed) = renamed(text.trim_start_matches('\u{feff}'));
    let block = read(&text).map_err(|wrong| format!("{}: {}", wrong.line, wrong.text))?;
    let (_, notes) = tokens(&text).map_err(|wrong| wrong.text)?;
    let mut reader = Reader::default();
    for own in &block.list {
        if let Do::Function(_, Some(name), function) = &own.what {
            reader.owns.push((name.clone(), function.inputs.len()));
        }
        if let Do::Local(names, _) = &own.what
            && tables(own).iter().any(|(word, _)| *word == "part")
        {
            reader.me.clone_from(&names[0].0);
        }
    }
    if reader.me.is_empty() {
        return Err("only a script with `local Name = part { }` can become blocks".into());
    }
    reader.waiting = waiting_names(&block);
    let shown: Vec<_> = block.list.iter().map(|own| print::stat(own, 0)).collect();
    let mut skipped = Vec::new();
    for pack in packs::known() {
        let own = read(&pack.lua(&reader.me))
            .map(|own| own.list)
            .unwrap_or_default();
        let own: Vec<_> = own.iter().map(|own| print::stat(own, 0)).collect();
        if own.iter().all(|own| shown.contains(own)) {
            reader.owns.retain(|(name, _)| *name != pack.name());
            reader.packs.push(pack);
            skipped.extend(own);
        }
    }
    loop {
        let before = (reader.bad_owns.len(), reader.bad_locals.len());
        reader.program = Program::default();
        (reader.part, reader.shared, reader.seen) = (Vec::new(), Vec::new(), Vec::new());
        let mut sources = Vec::new();
        for (own, shown) in block.list.iter().zip(&shown) {
            if skipped.contains(shown) {
                continue;
            }
            let from = reader.program.stacks.len();
            reader.top(own)?;
            sources.push((from, reader.program.stacks.len(), own));
        }
        if before == (reader.bad_owns.len(), reader.bad_locals.len()) {
            place(&mut reader.program, &notes, &sources);
            break;
        }
    }
    reader.program.settle();
    let mut pieces = 0;
    reader
        .program
        .blocks(|block| pieces += usize::from(block.is.id.starts_with("lua")));
    Ok(Turned {
        program: reader.program,
        pieces,
        renamed,
    })
}

fn rows(blocks: &[Block]) -> f32 {
    let one = |block: &Block| {
        let arms = block.arms.iter().map(|arm| rows(arm) + 0.7);
        1.0 + arms.sum::<f32>()
    };
    blocks.iter().map(one).sum()
}

fn place(program: &mut Program, notes: &[Token], sources: &[(usize, usize, &Stat)]) {
    let (mut x, mut y) = (40.0, 40.0);
    for stack in &mut program.stacks {
        let high = rows(&stack.blocks) * 44.0 + 40.0;
        if y > 60.0 && y + high > 1100.0 {
            (x, y) = (x + 760.0, 40.0);
        }
        stack.at = [x, y];
        y += high;
    }
    for (index, (from, to, own)) in sources.iter().enumerate() {
        let after = index.checked_sub(1).map_or(0, |last| sources[last].2.to);
        let last = index + 1 == sources.len();
        let near = |note: &&Token| note.from >= after && (note.from < own.to || last);
        let lines: Vec<_> = notes
            .iter()
            .filter(near)
            .map(|note| note.given.as_str())
            .collect();
        let text = lines.join("\n");
        let text = text.lines().map(|line| line.trim_start_matches('-').trim());
        let text: Vec<_> = text.filter(|line| !line.is_empty()).collect();
        if text.is_empty() {
            continue;
        }
        let stack = if from < to {
            *from
        } else {
            (*from).min(program.stacks.len().max(1) - 1)
        };
        let [x, y] = program.stacks.get(stack).map_or([40.0, 40.0], |stack| stack.at);
        program.notes.push(Note {
            place: [x + 480.0, y, 240.0, (text.len() as f32 * 22.0 + 30.0).max(60.0)],
            text: text.join("\n"),
            paint: 0,
        });
    }
}

impl Reader {
    fn outside(&mut self, own: &Stat) {
        let text = print::stat(own, 0);
        self.top_text(&text);
    }

    fn top_text(&mut self, text: &str) {
        let text = print::line(&exchanged(text, &self.me, STAND_IN));
        let blocks = vec![made("lua_file", vec![said(text)])];
        self.program.stacks.push(Stack { at: [0.0; 2], blocks });
    }

    fn stack(&mut self, head: Block, mut body: Vec<Block>) {
        body.insert(0, head);
        let at = [0.0; 2];
        self.program.stacks.push(Stack { at, blocks: body });
    }

    fn fields(&mut self, word: &str, fields: &[(Key, Expr)]) {
        let mut left = Vec::new();
        for (key, value) in fields {
            let Key::Named(name) = key else { continue };
            let start = starting(value);
            let list = if word == "part" {
                &mut self.part
            } else {
                &mut self.shared
            };
            list.push((name.clone(), start.as_ref().map(|(kind, _)| *kind)));
            match start {
                Some((kind, start)) => self.program.variables.push(Variable {
                    name: name.clone(),
                    kind,
                    start,
                    shared: word == "shared",
                }),
                None => left.push(format!("{} = {}", print::key(name), print::expr(value, 0, 0))),
            }
        }
        if !left.is_empty() {
            self.top_text(&format!("{word} {{ {} }}", left.join(", ")));
        }
    }

    fn top(&mut self, own: &Stat) -> Result<(), String> {
        let found = tables(own);
        if let Some((word, fields)) = found.first() {
            self.fields(word, fields);
            return Ok(());
        }
        match &own.what {
            Do::Function(path, Some(name), function) if path.len() == 1 && path[0] == self.me => {
                self.function(own, name, function);
            }
            Do::Call(call) => {
                if !self.when(call) {
                    self.outside(own);
                }
            }
            Do::Return(values) if values.is_empty() => {}
            Do::Return(_) => return Err("a script that gives a value back cannot become blocks".into()),
            _ => self.outside(own),
        }
        Ok(())
    }

    fn body(
        &mut self,
        function: &Function,
        seen: Vec<(String, Seen)>,
        now: &str,
        inside: bool,
    ) -> Vec<Block> {
        (self.seen, self.inside) = (seen, inside);
        now.clone_into(&mut self.now);
        let body = self.arm(&function.body.list);
        self.seen.clear();
        body
    }

    fn when(&mut self, call: &Expr) -> bool {
        let What::Method(from, name, given) = &call.what else {
            return false;
        };
        let Some((last, given)) = given.split_last().filter(|_| name == "when") else {
            return false;
        };
        let What::Function(function) = &last.what else {
            return false;
        };
        if from.what != What::Name(self.me.clone()) || function.inputs != ["self"] {
            return false;
        }
        let Some(head) = self.head(given) else {
            return false;
        };
        let body = self.body(function, Vec::new(), "", false);
        self.stack(head, body);
        true
    }

    fn asked(&mut self, own: &Expr, wanted: Type) -> Option<Fill> {
        let What::Function(function) = &own.what else {
            return unquoted(own).map(said);
        };
        match function.body.list.as_slice() {
            [
                Stat {
                    what: Do::Return(values),
                    ..
                },
            ] if values.len() == 1 && function.inputs == ["self"] => {
                (self.seen, self.now) = (Vec::new(), String::new());
                Some(self.fill(&values[0], wanted))
            }
            _ => None,
        }
    }

    fn head(&mut self, given: &[Expr]) -> Option<Block> {
        let (first, more) = given.split_first()?;
        if matches!(first.what, What::Function(_)) {
            return Some(made("when_true", vec![self.asked(first, Type::Flag)?]));
        }
        let what = unquoted(first)?;
        let id = match what {
            "start" => "when_start",
            "copied" => "when_copied",
            "step" => "when_step",
            "key" => "when_key",
            "mouse" => "when_clicked",
            "touch" => "when_touch",
            "apart" => "when_apart",
            "hear" => "when_hear",
            _ => return None,
        };
        let mut slots = Vec::new();
        for (index, own) in more.iter().enumerate() {
            let fill = self.asked(own, Type::Text)?;
            if let super::Slot::Pick(choices) = find(id)?.slots.get(index)? {
                let known = |text: &String| choices.contains(&text.as_str());
                if !matches!(&fill, Fill::Plain(text) if known(text)) {
                    return None;
                }
            }
            slots.push(fill);
        }
        Some(made(id, slots))
    }

    fn function(&mut self, own: &Stat, name: &str, function: &Function) {
        let simple = match name {
            "start" => Some("when_start"),
            "copied" => Some("when_copied"),
            "click" => Some("when_clicked"),
            "update" => Some("when_step"),
            _ => None,
        };
        if let Some(id) = simple {
            let delta = function.inputs.first().filter(|_| name == "update");
            let seen = delta.map(|delta| (delta.clone(), Seen::Delta));
            if function.inputs.len() > usize::from(name == "update") {
                return self.outside(own);
            }
            let body = self.body(function, seen.into_iter().collect(), "", false);
            return self.stack(made(id, Vec::new()), body);
        }
        if matches!(name, "touch" | "message") {
            if !self.named(function, name) {
                self.outside(own);
            }
            return;
        }
        if self.bad_owns.contains(name) || function.rest || function.inputs.len() > super::MOST_INPUTS {
            self.bad_owns.insert(name.to_owned());
            return self.outside(own);
        }
        let seen = function.inputs.iter().map(|input| (input.clone(), Seen::Input));
        let body = self.body(function, seen.collect(), name, true);
        let head = made("define", vec![said(name), said(function.inputs.join(", "))]);
        self.stack(head, body);
    }

    fn named(&mut self, function: &Function, name: &str) -> bool {
        let Some(other) = function.inputs.first() else {
            return false;
        };
        let mut found = Vec::new();
        for own in &function.body.list {
            let Do::If(arms, None) = &own.what else {
                return false;
            };
            for (when, body) in arms {
                let What::Two("==", one, two) = &when.what else {
                    return false;
                };
                let (What::Name(one), Some(text)) = (&one.what, unquoted(two)) else {
                    return false;
                };
                if one != other || function.inputs.iter().any(|own| mentions(&body.list, own)) {
                    return false;
                }
                found.push((text.to_owned(), body));
            }
        }
        let id = if name == "touch" {
            "when_touch"
        } else {
            "when_hear"
        };
        for (text, body) in &found {
            (self.inside, self.now) = (false, String::new());
            self.seen.clear();
            let body = self.arm(&body.list);
            self.stack(made(id, vec![said(text.as_str())]), body);
        }
        !found.is_empty()
    }
}

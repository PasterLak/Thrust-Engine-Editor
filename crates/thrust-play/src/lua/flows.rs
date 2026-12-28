mod keeps;

use super::names::{Names, declared};
use super::tree::{Block, Do, Expr, Function, Read, Stat, Trouble, What, read};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    Run(usize),
    Clear(u32, u32),
    Wait(usize, u32),
    Waits,
    Glide(usize, u32, u32),
    Gliding(u32),
    Swing(usize, u32, u32),
    Swinging(u32),
    Go(u32),
    Rest(u32),
    Branch(usize, u32, u32),
    Call(usize, u32, u32),
    Begin(usize, u32, u32),
    Left(u32, u32),
    More(u32, u32),
    Stop,
    Back,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Woven {
    pub text: String,
    pub states: Vec<Vec<Step>>,
    pub places: Vec<Vec<u32>>,
    pub outs: Vec<Vec<u32>>,
}

struct Piece {
    from: usize,
    to: usize,
    text: String,
    wraps: bool,
}

struct Own {
    name: String,
    entry: u32,
}

struct Weaver<'a> {
    text: &'a str,
    out: Woven,
    pieces: Vec<Piece>,
    waiting: Vec<Own>,
    me: String,
    inputs: Vec<(String, u32)>,
    lost: Vec<String>,
    slots: u32,
    ends: Vec<u32>,
    called: bool,
    keeps: bool,
}

pub const PAUSES: [&str; 2] = ["glide", "turn_slowly"];

fn trouble<T>(line: usize, text: &str) -> Read<T> {
    let text = text.to_owned();
    Err(Trouble { line, text })
}

pub fn global<'e>(own: &'e Expr, name: &str) -> Option<&'e [Expr]> {
    match &own.what {
        What::Call(from, given) if matches!(&from.what, What::Name(own) if own == name) => Some(given),
        _ => None,
    }
}

pub fn method<'e>(own: &'e Expr, me: &str) -> Option<(&'e str, &'e [Expr])> {
    match &own.what {
        What::Method(from, name, given) if matches!(&from.what, What::Name(own) if own == me) => {
            Some((name, given))
        }
        _ => None,
    }
}

fn pauses(own: &Block, me: &str, waiting: &dyn Fn(&str) -> bool, loops: bool) -> bool {
    own.list.iter().any(|own| pausing(own, me, waiting, loops))
}

pub fn pausing(own: &Stat, me: &str, waiting: &dyn Fn(&str) -> bool, breaks: bool) -> bool {
    let inside = |body: &Block, breaks: bool| pauses(body, me, waiting, breaks);
    match &own.what {
        Do::Call(call) => {
            global(call, "wait").is_some()
                || global(call, "stop").is_some()
                || method(call, me).is_some_and(|(name, _)| PAUSES.contains(&name) || waiting(name))
        }
        Do::If(arms, other) => {
            arms.iter().any(|(_, body)| inside(body, breaks))
                || other.as_ref().is_some_and(|body| inside(body, breaks))
        }
        Do::Inside(body) => inside(body, breaks),
        Do::While(_, body) | Do::Until(body, _) | Do::For(_, _, body) | Do::Each(_, _, body) => {
            inside(body, false)
        }
        Do::Return(_) => true,
        Do::Break => breaks,
        _ => false,
    }
}

pub fn rests(own: &Block, me: &str, waiting: &dyn Fn(&str) -> bool) -> bool {
    own.list.iter().any(|own| match &own.what {
        Do::Return(_) => false,
        Do::If(arms, other) => {
            arms.iter().any(|(_, body)| rests(body, me, waiting))
                || other.as_ref().is_some_and(|body| rests(body, me, waiting))
        }
        Do::Inside(body)
        | Do::While(_, body)
        | Do::Until(body, _)
        | Do::For(_, _, body)
        | Do::Each(_, _, body) => rests(body, me, waiting),
        _ => pausing(own, me, waiting, false),
    })
}

pub fn waiting_names(block: &Block) -> Vec<String> {
    let own: Vec<_> = block
        .list
        .iter()
        .filter_map(|own| match &own.what {
            Do::Function(_, Some(name), function) => Some((name, function)),
            _ => None,
        })
        .collect();
    let mut names: Vec<String> = Vec::new();
    loop {
        let known = |name: &str| names.iter().any(|own| own == name);
        let more = own
            .iter()
            .find(|(name, function)| !known(name) && rests(&function.body, "self", &known));
        match more {
            Some((name, _)) => {
                let name = (*name).clone();
                names.push(name);
            }
            None => return names,
        }
    }
}

const HOOKS: [&str; 6] = ["start", "copied", "update", "touch", "message", "click"];

pub fn weave(text: &str) -> Read<Woven> {
    let plain = || Woven {
        text: text.to_owned(),
        ..Woven::default()
    };
    if !["when", "wait", "stop", "glide", "turn_slowly"]
        .iter()
        .any(|word| text.contains(word))
    {
        return Ok(plain());
    }
    let Ok(block) = read(text) else {
        return Ok(plain());
    };
    let mut weaver = Weaver {
        text,
        out: Woven::default(),
        pieces: Vec::new(),
        waiting: Vec::new(),
        me: String::new(),
        inputs: Vec::new(),
        lost: Vec::new(),
        slots: 0,
        ends: Vec::new(),
        called: false,
        keeps: text.contains(keeps::MARK),
    };
    for name in waiting_names(&block) {
        let entry = weaver.state();
        weaver.waiting.push(Own { name, entry });
    }
    for own in &block.list {
        weaver.top(own)?;
    }
    weaver.finish();
    Ok(weaver.out)
}

impl Weaver<'_> {
    fn state(&mut self) -> u32 {
        self.out.states.push(Vec::new());
        self.out.states.len() as u32
    }

    fn put(&mut self, state: u32, step: Step) {
        self.out.states[state as usize - 1].push(step);
    }

    fn entry(&self, name: &str) -> Option<u32> {
        let own = self.waiting.iter().find(|own| own.name == name);
        own.map(|own| own.entry)
    }

    fn mark(&mut self, from: usize, to: usize, text: String) {
        self.pieces.push(Piece {
            from,
            to,
            text,
            wraps: false,
        });
    }

    fn top(&mut self, own: &Stat) -> Read<()> {
        match &own.what {
            Do::Function(path, Some(name), function) => {
                let Some(entry) = self.entry(name) else {
                    return Ok(());
                };
                if HOOKS.contains(&name.as_str()) {
                    let text = format!(
                        "`{name}` cannot wait, write {}:when(\"start\", function(self) ... end)",
                        path[0]
                    );
                    return trouble(own.line, &text);
                }
                let head = format!("{}.{name} = __flow({entry}, {{", path.join("."));
                self.mark(own.from, own.from, head);
                "self".clone_into(&mut self.me);
                self.called = true;
                self.function(function, 0, entry, own.line)?;
                self.mark(own.to, own.to, "})".into());
            }
            Do::Call(call) => {
                let What::Method(_, name, given) = &call.what else {
                    return Ok(());
                };
                let Some((
                    Expr {
                        what: What::Function(function),
                        from,
                        to,
                        line,
                    },
                    _,
                )) = given.split_last().filter(|_| name == "when")
                else {
                    return Ok(());
                };
                let entry = self.state();
                self.mark(own.from, *from, self.text[own.from..*from].to_owned());
                self.mark(*from, *from, format!("__flow({entry}, {{"));
                self.me = function.inputs.first().cloned().unwrap_or_else(|| "self".into());
                self.called = false;
                self.function(function, 1, entry, *line)?;
                self.mark(*to, *to, "})".into());
                self.mark(*to, own.to, self.text[*to..own.to].to_owned());
            }
            _ => {}
        }
        Ok(())
    }

    fn function(&mut self, own: &Function, skip: usize, entry: u32, line: usize) -> Read<()> {
        if own.rest {
            return trouble(line, "a function that waits cannot take `...`");
        }
        let inputs = own.inputs.iter().skip(skip);
        self.inputs = inputs
            .zip(0..)
            .map(|(name, place)| (name.clone(), place))
            .collect();
        self.slots = self.inputs.len() as u32;
        self.lost.clear();
        self.ends.clear();
        let end = if self.called { Step::Back } else { Step::Stop };
        let mut body = own.body.clone();
        if let Some(Do::Local(names, values)) = body.list.first().map(|own| &own.what)
            && self.keeps
            && values.is_empty()
        {
            let (start, count) = (self.slots, names.len() as u32);
            let names = names.iter().map(|(name, _)| name.clone());
            self.inputs.extend(names.zip(start..));
            self.slots += count;
            self.put(entry, Step::Clear(start, count));
            body.list.remove(0);
        }
        if let Some(last) = self.arm(&body, entry)? {
            self.put(last, end);
        }
        Ok(())
    }

    fn check(&self, what: impl FnOnce(&mut Names)) -> Read<()> {
        let mut found = None;
        let mut see = |name: &str, line: usize| {
            if found.is_none() && self.lost.iter().any(|lost| lost == name) {
                found = Some((name.to_owned(), line));
            }
        };
        what(&mut Names::new(&mut see));
        found.map_or(Ok(()), |(name, line)| {
            let text = format!("`{name}` is forgotten while the script waits, keep it in part {{ }}");
            trouble(line, &text)
        })
    }

    fn piece(&mut self, from: usize, to: usize, gives: bool) -> usize {
        self.work((from, to), gives, &[])
    }

    fn work(&mut self, (from, to): (usize, usize), gives: bool, outs: &[String]) -> usize {
        self.out
            .places
            .push(self.inputs.iter().map(|(_, place)| *place).collect());
        let kept = |name: &String| self.inputs.iter().find(|(own, _)| own == name);
        let kept: Vec<_> = outs.iter().filter_map(kept).cloned().collect();
        self.out.outs.push(kept.iter().map(|(_, place)| *place).collect());
        let number = self.out.places.len();
        let mut head = format!("[{number}] = function({}", self.me);
        for (name, _) in &self.inputs {
            let _ = write!(head, ", {name}");
        }
        head.push_str(if gives { ") return " } else { ") " });
        let names: Vec<_> = kept.into_iter().map(|(name, _)| name).collect();
        let last = if names.is_empty() {
            String::new()
        } else {
            format!(" return {}", names.join(", "))
        };
        let text = format!("{head}{}{last} end, ", &self.text[from..to]);
        self.pieces.push(Piece {
            from,
            to,
            text,
            wraps: true,
        });
        number - 1
    }

    fn value(&mut self, own: &Expr) -> Read<usize> {
        self.check(|names| names.expr(own))?;
        Ok(self.piece(own.from, own.to, true))
    }

    fn values(&mut self, all: &[Expr], line: usize) -> Read<usize> {
        self.check(|names| names.exprs(all))?;
        match all {
            [first, .., last] => Ok(self.piece(first.from, last.to, true)),
            [only] => Ok(self.piece(only.from, only.to, true)),
            [] => trouble(line, "a value is missing here"),
        }
    }

    fn flush(&mut self, held: &mut Vec<&Stat>, now: u32) -> Read<()> {
        let (Some(first), Some(last)) = (held.first(), held.last()) else {
            return Ok(());
        };
        for own in held.iter().filter(|_| !self.keeps) {
            if let Do::Set(targets, _) = &own.what {
                for target in targets {
                    if let What::Name(name) = &target.what
                        && self.inputs.iter().any(|(known, _)| known == name)
                    {
                        let text = format!("`{name}` cannot be changed here, keep it in part {{ }}");
                        return trouble(own.line, &text);
                    }
                }
            }
        }
        self.check(|names| held.iter().for_each(|own| names.stat(own)))?;
        let (from, to) = (first.from, last.to);
        let mut outs = Vec::new();
        if self.keeps {
            held.iter().for_each(|own| keeps::changed(own, &mut outs));
        }
        let work = self.work((from, to), false, &outs);
        self.put(now, Step::Run(work));
        let names = held.iter().flat_map(|own| declared(own)).cloned();
        self.lost.extend(names);
        held.clear();
        Ok(())
    }

    fn arm(&mut self, own: &Block, from: u32) -> Read<Option<u32>> {
        let known = self.lost.len();
        let end = self.stats(own, from);
        self.lost.truncate(known);
        end
    }

    fn stats(&mut self, own: &Block, from: u32) -> Read<Option<u32>> {
        let mut now = from;
        let mut held = Vec::new();
        for own in &own.list {
            if matches!(own.what, Do::Goto(_) | Do::Label(_)) {
                return trouble(own.line, "goto does not work in a function that waits");
            }
            let names: Vec<_> = self.waiting.iter().map(|own| own.name.clone()).collect();
            let waiting = |name: &str| names.iter().any(|own| own == name);
            if !pausing(own, &self.me, &waiting, true) {
                held.push(own);
                continue;
            }
            self.flush(&mut held, now)?;
            match self.flow(own, now)? {
                Some(next) => now = next,
                None => return Ok(None),
            }
        }
        self.flush(&mut held, now)?;
        Ok(Some(now))
    }

    fn kept(&mut self, count: u32) -> u32 {
        self.slots += count;
        self.slots - count
    }

    fn call(&mut self, own: &Expr, now: u32) -> Read<Option<u32>> {
        if global(own, "stop").is_some() {
            self.put(now, Step::Stop);
            return Ok(None);
        }
        let next = self.state();
        if let Some(given) = global(own, "wait") {
            if given.is_empty() {
                self.put(now, Step::Rest(next));
            } else {
                let work = self.values(given, own.line)?;
                self.put(now, Step::Wait(work, next));
                self.put(next, Step::Waits);
            }
            return Ok(Some(next));
        }
        let me = self.me.clone();
        let Some((name, given)) = method(own, &me) else {
            return trouble(own.line, "this cannot wait");
        };
        if let Some(entry) = self.entry(name) {
            let work = if given.is_empty() {
                self.piece(own.from, own.from, true)
            } else {
                self.values(given, own.line)?
            };
            self.put(now, Step::Call(work, entry, next));
            return Ok(Some(next));
        }
        if given.len() != 3 {
            return trouble(own.line, &format!("`{name}` needs three values"));
        }
        let work = self.values(given, own.line)?;
        if name == "glide" {
            let kept = self.kept(3);
            self.put(now, Step::Glide(work, kept, next));
            self.put(next, Step::Gliding(kept));
        } else {
            let kept = self.kept(2);
            self.put(now, Step::Swing(work, kept, next));
            self.put(next, Step::Swinging(kept));
        }
        Ok(Some(next))
    }

    fn turns(&mut self, own: &Block, head: u32, body: u32, after: u32) -> Read<()> {
        self.ends.push(after);
        let last = self.arm(own, body)?;
        self.ends.pop();
        if let Some(last) = last {
            self.put(last, Step::Go(head));
        }
        Ok(())
    }

    fn flow(&mut self, own: &Stat, now: u32) -> Read<Option<u32>> {
        match &own.what {
            Do::Call(call) => return self.call(call, now),
            Do::Return(values) => {
                if !values.is_empty() {
                    return trouble(own.line, "a function that waits cannot give a value back");
                }
                self.put(now, if self.called { Step::Back } else { Step::Stop });
                return Ok(None);
            }
            Do::Break => {
                let Some(after) = self.ends.last().copied() else {
                    return trouble(own.line, "break belongs inside a loop");
                };
                self.put(now, Step::Go(after));
                return Ok(None);
            }
            _ => {}
        }
        let after = self.state();
        match &own.what {
            Do::Inside(body) => {
                if let Some(last) = self.arm(body, now)? {
                    self.put(last, Step::Go(after));
                }
            }
            Do::If(arms, other) => {
                let mut now = now;
                for (index, (when, body)) in arms.iter().enumerate() {
                    let last = index + 1 == arms.len() && other.is_none();
                    let work = self.value(when)?;
                    let yes = self.state();
                    let no = if last { after } else { self.state() };
                    self.put(now, Step::Branch(work, yes, no));
                    if let Some(last) = self.arm(body, yes)? {
                        self.put(last, Step::Go(after));
                    }
                    now = no;
                }
                if let Some(body) = other
                    && let Some(last) = self.arm(body, now)?
                {
                    self.put(last, Step::Go(after));
                }
            }
            Do::While(when, body) => {
                let head = self.state();
                self.put(now, Step::Go(head));
                let inside = if when.what == What::Flag(true) {
                    head
                } else {
                    let work = self.value(when)?;
                    let inside = self.state();
                    self.put(head, Step::Branch(work, inside, after));
                    inside
                };
                self.turns(body, head, inside, after)?;
            }
            Do::Until(body, when) => {
                let head = self.state();
                self.put(now, Step::Go(head));
                self.ends.push(after);
                let known = self.lost.len();
                let last = self.stats(body, head)?;
                self.ends.pop();
                if let Some(last) = last {
                    let work = self.value(when)?;
                    self.put(last, Step::Branch(work, after, head));
                }
                self.lost.truncate(known);
            }
            Do::For(name, limits, body) => {
                let work = self.values(limits, own.line)?;
                let kept = self.kept(3);
                let (head, inside, more) = (self.state(), self.state(), self.state());
                self.put(now, Step::Begin(work, kept, head));
                self.put(head, Step::Left(kept, after));
                self.put(head, Step::Go(inside));
                self.put(more, Step::More(kept, head));
                let known = self.inputs.clone();
                self.inputs.retain(|(own, _)| own != name);
                self.inputs.push((name.clone(), kept));
                self.turns(body, more, inside, after)?;
                self.inputs = known;
            }
            _ => return trouble(own.line, "this loop cannot wait, use for i = 1, 10 or while"),
        }
        Ok(Some(after))
    }

    fn finish(&mut self) {
        self.pieces.sort_by_key(|piece| (piece.from, piece.to));
        let mut out = String::new();
        let (mut at, mut inside) = (0, false);
        for piece in &self.pieces {
            let gap = &self.text[at..piece.from.max(at)];
            if inside {
                out.extend(gap.matches('\n'));
            } else {
                out.push_str(gap);
            }
            if !piece.wraps {
                inside = piece.text != "})" && (piece.text.ends_with('{') || inside);
            }
            out.push_str(&piece.text);
            at = piece.to.max(at);
        }
        out.push_str(&self.text[at..]);
        self.out.text = out;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

use super::super::tree::Read;
use super::Spoken;
use super::guards::{self, Range};
use super::known::{self, Kind, PAUSES};
use super::names::{constant, one_of};
use super::syntax::{Body, Do, Event, Expr, Own, Page, Stat, What, When};
use super::words::trouble;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

const HOOKS: [&str; 7] = ["start", "copied", "update", "message", "touch", "click", "when"];
const LUA: [&str; 9] = [
    "do", "elseif", "end", "goto", "local", "nil", "then", "until", "repeat",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Event,
    Step,
    Function,
}

#[derive(Debug)]
pub(super) struct Scope {
    pub(super) place: Place,
    pub(super) locals: BTreeMap<String, (Kind, usize)>,
    pub(super) read: RefCell<BTreeSet<String>>,
    counters: Vec<String>,
    waits: bool,
    loops: usize,
    pub(super) turns: usize,
    lists: usize,
    pub(super) picks: usize,
    pub(super) guests: Vec<String>,
    pub(super) ones: RefCell<Vec<Kind>>,
    gives: bool,
    pub(super) promise: Option<String>,
}

pub(super) struct Speaker<'p> {
    pub(super) base: Option<(&'p str, &'static super::base::Fields)>,
    pub(super) fields: BTreeMap<&'p str, Kind>,
    pub(super) shared: BTreeMap<&'p str, Kind>,
    pub(super) functions: BTreeMap<&'p str, &'p Own>,
    waiting: BTreeSet<&'p str>,
    pub(super) hidden: BTreeSet<&'p str>,
    pub(super) in_common: bool,
    pub(super) asked: RefCell<Vec<super::Asked>>,
    changed: RefCell<Vec<(String, usize)>>,
    pub(super) scope: Scope,
    pub(super) guards: bool,
    pub(super) ranges: BTreeMap<&'p str, Range>,
    out: String,
    line: usize,
}

pub(super) fn plain(name: &str) -> String {
    let mut out = String::new();
    for letter in name.chars() {
        if letter.is_ascii_alphanumeric() || letter == '_' {
            out.push(letter);
        } else {
            let _ = write!(out, "_{:x}_", u32::from(letter));
        }
    }
    out
}

pub(super) fn local(name: &str) -> String {
    format!("_{}", plain(name))
}

pub(super) fn of(from: &str, name: &str) -> String {
    if name.is_ascii() && !LUA.contains(&name) {
        format!("{from}.{name}")
    } else {
        format!("{from}[{}]", super::super::print::quoted(name))
    }
}

pub(super) fn function(name: &str) -> String {
    if name.is_ascii() && !LUA.contains(&name) && !HOOKS.contains(&name) {
        name.to_owned()
    } else {
        format!("own_{}", plain(name))
    }
}

pub(super) fn each<'s>(body: &'s Body, see: &mut dyn FnMut(&'s Stat)) {
    for own in body {
        see(own);
        match &own.what {
            Do::If(arms, other) => {
                arms.iter().for_each(|(_, body)| each(body, see));
                other.iter().for_each(|body| each(body, see));
            }
            Do::Repeat(_, body)
            | Do::Count(_, _, _, body)
            | Do::Each(_, _, body)
            | Do::While(_, body)
            | Do::Forever(body) => each(body, see),
            Do::Ask(_, all) => all.iter().for_each(|own| each(&own.body, see)),
            _ => {}
        }
    }
}

fn rests(body: &Body, waiting: &BTreeSet<&str>) -> bool {
    let mut found = false;
    each(body, &mut |own| {
        found |= match &own.what {
            Do::Forever(_) | Do::Ask(..) => true,
            Do::Call(Expr {
                what: What::Call(name, _),
                ..
            })
            | Do::Set(
                _,
                _,
                Expr {
                    what: What::Call(name, _),
                    ..
                },
            ) => PAUSES.contains(&name.as_str()) || waiting.contains(name.as_str()),
            _ => false,
        };
    });
    found
}

fn pauses_itself(body: &Body) -> bool {
    body.iter().any(|own| {
        let Do::Call(call) = &own.what else {
            return false;
        };
        matches!(&call.what, What::Call(name, _) if name == "wait")
    })
}

fn leaves(body: &Body) -> bool {
    let mut found = false;
    each(body, &mut |own| {
        found |= matches!(own.what, Do::Stop | Do::Return(_));
    });
    found
}

fn waiting(page: &Page) -> BTreeSet<&str> {
    let mut found = BTreeSet::new();
    loop {
        let next = page
            .functions
            .iter()
            .find(|own| !found.contains(own.name.as_str()) && rests(&own.body, &found));
        match next {
            Some(own) => found.insert(own.name.as_str()),
            None => return found,
        };
    }
}

pub(super) fn joined(one: Kind, other: Kind) -> Kind {
    if one == other { one } else { Kind::Any }
}

fn ranged(own: &super::syntax::Value) -> Option<(String, Range, bool)> {
    let range = guards::range(own).ok()??;
    Some((own.name.clone(), range, own.shared))
}

pub fn speak(page: &Page, guards: bool) -> Read<Spoken> {
    let base = match &page.extends {
        Some((name, line)) => Some((name.as_str(), super::base::fields(name, *line)?)),
        None => None,
    };
    let mut speaker = Speaker {
        base,
        fields: BTreeMap::new(),
        shared: BTreeMap::new(),
        functions: BTreeMap::new(),
        waiting: waiting(page),
        hidden: BTreeSet::new(),
        in_common: false,
        asked: RefCell::default(),
        changed: RefCell::default(),
        scope: Scope::new(Place::Event, false),
        guards,
        ranges: BTreeMap::new(),
        out: String::new(),
        line: 1,
    };
    speaker.names(page)?;
    speaker.values(page)?;
    let steps = page.events.iter().filter(|own| own.when == When::Step).count();
    for own in &page.functions {
        if own.shared {
            speaker.common(own)?;
        } else {
            speaker.own(own)?;
        }
    }
    for own in &page.events {
        speaker.event(own, steps == 1)?;
    }
    let wanted = page.values.iter().filter(|own| own.start.is_none());
    let is_foreign = |(name, _): &(String, usize)| {
        let mut own = page.values.iter().filter(|own| own.shared && own.name == *name);
        own.all(|own| own.start.is_none())
    };
    let owned = page.values.iter().filter(|own| own.shared && own.start.is_some());
    let private = page.values.iter().filter(|own| own.private);
    let mut changed = speaker.changed.into_inner();
    changed.retain(is_foreign);
    let gives = page.functions.iter().filter(|own| own.shared);
    Ok(Spoken {
        lua: speaker.out,
        extends: page.extends.as_ref().map(|(name, _)| name.clone()),
        wanted: wanted.map(|own| (own.name.clone(), own.line)).collect(),
        changed,
        owned: owned.map(|own| (own.name.clone(), own.open)).collect(),
        private: private.map(|own| own.name.clone()).collect(),
        asked: speaker.asked.into_inner(),
        gives: gives.map(|own| (own.name.clone(), own.inputs.len())).collect(),
        needs: guards::needs(page),
        ranges: page.values.iter().filter_map(ranged).collect(),
    })
}

impl Scope {
    pub(super) fn has_pauses(&self) -> bool {
        self.waits
    }

    fn new(place: Place, waits: bool) -> Self {
        Self {
            place,
            waits,
            locals: BTreeMap::new(),
            read: RefCell::default(),
            counters: Vec::new(),
            loops: 0,
            turns: 0,
            lists: 0,
            picks: 0,
            guests: Vec::new(),
            ones: RefCell::default(),
            gives: false,
            promise: None,
        }
    }
}

impl<'p> Speaker<'p> {
    pub(super) fn put(&mut self, line: usize, text: &str) {
        while self.line < line {
            self.out.push('\n');
            self.line += 1;
        }
        if !self.out.is_empty() && !self.out.ends_with(['\n', ' ']) {
            self.out.push(' ');
        }
        self.out.push_str(text);
    }

    fn whole(&mut self, line: usize, head: &str, body: &Body, start: &str, end: &str) -> Read<()> {
        let mut names = self.gather(body)?;
        if self.scope.waits {
            let (mut lists, mut picks) = (0, 0);
            each(body, &mut |own| {
                lists += usize::from(matches!(own.what, Do::Each(..)));
                picks += usize::from(matches!(own.what, Do::Ask(..) | Do::Set(..)) && self.asks(own));
            });
            for place in 1..=picks {
                names.extend([format!("pick{place}"), format!("once{place}")]);
            }
            for place in 1..=lists {
                names.extend([format!("list{place}"), format!("place{place}")]);
            }
        }
        self.put(line, head);
        if !names.is_empty() {
            let names = format!("local {}", names.join(", "));
            self.put(line, &names);
        }
        self.put(line, start);
        self.body(body)?;
        if let Some(promise) = self.scope.promise.clone() {
            self.close(&format!("do local _result = nil {promise} end"));
        }
        if self.scope.gives {
            self.close("kit.give()");
        }
        self.put(line, end);
        for (name, (_, line)) in &self.scope.locals {
            if !self.scope.read.borrow().contains(name) {
                let hint = self.guess(name);
                if !hint.is_empty() {
                    return trouble(*line, format!("`{name}` is used nowhere else{hint}"));
                }
            }
        }
        Ok(())
    }

    fn own(&mut self, own: &'p Own) -> Read<()> {
        self.written(own, &format!("function Own:{}", function(&own.name)), "")
    }

    pub(super) fn written(&mut self, own: &'p Own, head: &str, first: &str) -> Read<()> {
        let waits = self.waiting.contains(own.name.as_str());
        self.scope = Scope::new(Place::Function, waits);
        self.scope.gives = waits;
        for name in &own.inputs {
            if self.scope.locals.contains_key(name) {
                return trouble(own.line, format!("`{name}` stands twice in the brackets"));
            }
            self.input(name, Kind::Any, own.line)?;
        }
        let inputs = own.inputs.iter().map(|name| local(name));
        let me = (!first.is_empty()).then(|| first.to_owned());
        let inputs: Vec<_> = me.into_iter().chain(inputs).collect();
        let head = format!("{head}({})", inputs.join(", "));
        let needed = self.needed(own)?;
        self.scope.promise = self.promised(own)?;
        self.whole(own.line, &head, &own.body, &needed, "end")
    }

    fn event(&mut self, own: &'p Event, only: bool) -> Read<()> {
        let timed = matches!(own.when, When::Every(_));
        let waits = timed || rests(&own.body, &self.waiting);
        let place = if own.when == When::Step {
            Place::Step
        } else {
            Place::Event
        };
        self.scope = Scope::new(place, waits);
        if only && place == Place::Step && !waits {
            return self.whole(own.line, "function Own:update()", &own.body, "", "end");
        }
        let (what, input) = self.reason(&own.when)?;
        let input = match input {
            Some((name, kind)) => {
                self.scope.locals.insert(name.to_owned(), (kind, own.line));
                self.scope.read.get_mut().insert(name.to_owned());
                format!(", {}", local(name))
            }
            None => String::new(),
        };
        let (open, close) = if waits { ("", "end)") } else { ("(", "end))") };
        let head = format!("Own:when({what}, {open}function(self{input})");
        let When::Every(seconds) = &own.when else {
            return self.whole(own.line, &head, &own.body, "", close);
        };
        let start = format!("while true do wait({})", self.number(seconds)?);
        self.whole(own.line, &head, &own.body, &start, &format!("end {close}"))
    }

    fn reason(&self, when: &When) -> Read<(String, Option<(&'static str, Kind)>)> {
        let given = |own: &Expr| -> Read<String> {
            let (text, kind) = self.expr(own)?;
            Ok(match own.what {
                What::Text(_) if constant(own) => text,
                _ if matches!(kind, Kind::Text | Kind::Any) => {
                    format!("function(self) return {text} end")
                }
                _ => {
                    return trouble(
                        own.line,
                        format!("a text is expected here, not {}", kind.called()),
                    );
                }
            })
        };
        let text = match when {
            When::Start => "\"start\"".into(),
            When::Copied => "\"copied\"".into(),
            When::Click => "\"mouse\"".into(),
            When::Step | When::Every(_) => "\"step\"".into(),
            When::Touch(None) => return Ok(("\"meet\"".into(), Some(("other", Kind::Thing)))),
            When::Touch(Some(name)) => {
                let text = format!("\"meet\", {}", given(name)?);
                return Ok((text, Some(("other", Kind::Thing))));
            }
            When::Hear(None) => return Ok(("\"news\"".into(), Some(("message", Kind::Text)))),
            When::Hear(Some(name)) => {
                let text = format!("\"hear\", {}", given(name)?);
                return Ok((text, Some(("message", Kind::Record))));
            }
            When::Changes(own) => {
                format!(
                    "\"changes\", function(self) return kit.held({}) end",
                    self.expr(own)?.0
                )
            }
            When::Apart(name) => format!("\"apart\", {}", given(name)?),
            When::Mouse(state) => {
                one_of(state, &known::MOUSE)?;
                format!("\"mouse\", {}", given(state)?)
            }
            When::Key(key, None) => format!("\"key\", {}", given(key)?),
            When::Key(key, Some(state)) => {
                one_of(state, &known::KEYS)?;
                format!("\"key\", {}, {}", given(key)?, given(state)?)
            }
            When::True(question) => {
                format!("function(self) return {} end", self.condition(question)?)
            }
        };
        Ok((text, None))
    }

    pub(super) fn body(&mut self, body: &Body) -> Read<()> {
        body.iter().try_for_each(|own| self.stat(own))
    }

    fn turns(&mut self, body: &Body, forever: bool) -> Read<()> {
        self.scope.loops += 1;
        let pauses = forever || rests(body, &self.waiting);
        self.scope.turns += usize::from(pauses);
        self.body(body)?;
        self.scope.turns -= usize::from(pauses);
        self.scope.loops -= 1;
        Ok(())
    }

    pub(super) fn enter(&mut self, by: isize) {
        self.scope.loops = self.scope.loops.saturating_add_signed(by);
        self.scope.turns = self.scope.turns.saturating_add_signed(by);
    }

    pub(super) fn close(&mut self, text: &str) {
        self.put(self.line, text);
    }

    fn stat(&mut self, own: &Stat) -> Read<()> {
        let line = own.line;
        match &own.what {
            Do::Set(target, math, value) if self.asks(own) => {
                let new = self.answer(value)?;
                let text = self.set(target, *math, (new, Kind::Any), value.line)?;
                let text = self.bounded(target, None, text)?;
                self.put(line, &text);
            }
            Do::Ask(loops, all) => self.choices(line, *loops, all)?,
            Do::Set(target, math, value) => {
                let text = self.set(target, *math, self.expr(value)?, value.line)?;
                let text = self.bounded(target, math.is_none().then_some(value), text)?;
                self.put(line, &text);
            }
            Do::Call(call) => {
                let text = self.command(call)?;
                self.put(line, &text);
            }
            Do::If(arms, other) => {
                for (index, (when, body)) in arms.iter().enumerate() {
                    let word = if index == 0 { "if" } else { "elseif" };
                    let text = format!("{word} {} then", self.condition(when)?);
                    self.put(when.line, &text);
                    self.body(body)?;
                }
                if let Some(other) = other {
                    self.close("else");
                    self.body(other)?;
                }
                self.close("end");
            }
            Do::Repeat(times, body) => {
                let text = format!("for _ = 1, {} do", self.number(times)?);
                self.put(line, &text);
                self.turns(body, false)?;
                self.close("end");
            }
            Do::Count(name, limits, down, body) => {
                let (from, to) = (self.number(&limits[0])?, self.number(&limits[1])?);
                let step = if *down { ", -1" } else { "" };
                let text = format!("for {} = {from}, {to}{step} do", local(name));
                self.put(line, &text);
                self.scope.counters.push(name.clone());
                self.turns(body, false)?;
                self.scope.counters.pop();
                self.close("end");
            }
            Do::Each(name, list, body) => self.each(line, name, list, body)?,
            Do::While(when, body) => {
                let text = format!("while {} do", self.condition(when)?);
                self.put(line, &text);
                self.turns(body, false)?;
                self.close("end");
            }
            Do::Forever(body) => {
                if self.scope.place == Place::Step {
                    return trouble(
                        line,
                        "every step repeats already, forever is not needed inside it",
                    );
                }
                self.put(line, "while true do");
                self.turns(body, true)?;
                self.close(if pauses_itself(body) { "end" } else { "wait() end" });
            }
            Do::Break if self.scope.loops == 0 => {
                return trouble(
                    line,
                    "break leaves a loop, but there is none here. To end the event write stop",
                );
            }
            Do::Break => self.put(line, "break"),
            Do::Stop if self.scope.place == Place::Function => {
                return trouble(line, "a function ends with return, stop is for events");
            }
            Do::Stop if self.scope.waits => self.put(line, "stop()"),
            Do::Stop => self.put(line, "do return end"),
            Do::Return(_) if self.scope.place != Place::Function => {
                return trouble(line, "an event ends with stop, return is for functions");
            }
            Do::Return(value) if self.scope.promise.is_some() => {
                let value = value.as_ref().map(|value| self.expr(value)).transpose()?;
                let value = value.map_or_else(|| "nil".into(), |(text, _)| text);
                let text = self.answered(&value, self.scope.waits).unwrap_or_default();
                self.put(line, &text);
            }
            Do::Return(None) if self.scope.waits => self.put(line, "kit.give() do return end"),
            Do::Return(None) => self.put(line, "do return end"),
            Do::Return(Some(value)) if self.scope.waits => {
                let text = format!("kit.give({}) do return end", self.expr(value)?.0);
                self.put(line, &text);
            }
            Do::Return(Some(value)) => {
                let text = format!("do return {} end", self.expr(value)?.0);
                self.put(line, &text);
            }
        }
        Ok(())
    }

    fn each(&mut self, line: usize, name: &str, list: &Expr, body: &Body) -> Read<()> {
        let (text, kind) = self.expr(list)?;
        if !matches!(kind, Kind::Any | Kind::List | Kind::Things) {
            let text = format!("for goes through a list, not {}", kind.called());
            return trouble(list.line, text);
        }
        let own = local(name);
        if self.scope.waits && (rests(body, &self.waiting) || leaves(body)) {
            self.scope.lists += 1;
            let (list, place) = (
                format!("list{}", self.scope.lists),
                format!("place{}", self.scope.lists),
            );
            let text = format!(
                "{list} = kit.all_of({text}) {place} = 0 while {place} < #{list} do {place} = {place} + 1 {own} = {list}[{place}]"
            );
            self.put(line, &text);
        } else {
            self.put(line, &format!("for _, {own} in ipairs(kit.all_of({text})) do"));
        }
        self.turns(body, false)?;
        self.close("end");
        Ok(())
    }

    fn set(
        &self,
        target: &Expr,
        math: Option<&'static str>,
        (new, kind): (String, Kind),
        from: usize,
    ) -> Read<String> {
        let line = target.line;
        let beside = self.beside(target);
        let target = beside.as_ref().unwrap_or(target);
        let changed = |old: &str, known: Kind| -> Read<String> {
            let Some(sign) = math else {
                return self.fitting(&new, kind, known, target, from);
            };
            if matches!(known, Kind::Text) {
                let text = "a text grows like this: words = \"{words} more\"";
                return trouble(line, text);
            }
            let numbers = |kind| matches!(kind, Kind::Number | Kind::Any | Kind::Vector);
            if !numbers(known) || !numbers(kind) {
                return trouble(line, format!("{sign}= changes numbers only"));
            }
            Ok(format!("{old} {sign} ({new})"))
        };
        match &target.what {
            What::Name(name) if self.scope.counters.contains(name) => trouble(
                line,
                format!("the loop counts `{name}` itself, use another value here"),
            ),
            What::Name(name)
                if !self.scope.locals.contains_key(name)
                    && known::property(name).is_some_and(|(_, changes)| !changes) =>
            {
                trouble(line, format!("`{name}` cannot be changed"))
            }
            What::Name(name) => {
                if self.shared.contains_key(name.as_str()) && !self.scope.locals.contains_key(name) {
                    self.changed.borrow_mut().push((name.clone(), line));
                }
                let seen = self.scope.read.borrow().contains(name);
                let (old, known) = self.name_of(target)?;
                if !seen {
                    self.scope.read.borrow_mut().remove(name);
                }
                let new = changed(&old, known)?;
                Ok(match (known, self.scope.locals.contains_key(name)) {
                    (Kind::Record, false) if self.shared.contains_key(name.as_str()) => {
                        format!("{} = {new}", of("shared", name))
                    }
                    (Kind::Record, false) => format!("{} = {new}", of("self", name)),
                    _ => format!("{old} = {new}"),
                })
            }
            What::Field(from, name)
                if known::property(name).is_some_and(|(_, changes)| !changes)
                    && !matches!(self.kind(from), Kind::Any | Kind::Record) =>
            {
                trouble(line, format!("`{name}` cannot be changed"))
            }
            What::Field(from, name) if self.of_neighbour(from, name).is_some() => {
                let old = self.of_neighbour(from, name).unwrap_or_default();
                Ok(format!("{old} = {}", changed(&old, Kind::Any)?))
            }
            What::Field(from, name) => {
                if let What::Name(own) = &from.what
                    && self.scope.guests.contains(own)
                    && self.kind(from) == Kind::Any
                {
                    let text = format!(
                        "`{own}` is a copy in a loop that waits, write for place in 1 to list.count {{ list[place].{name} = ... }}"
                    );
                    return trouble(line, text);
                }
                let (from, kind) = self.expr(from)?;
                if !matches!(kind, Kind::Any | Kind::Thing | Kind::Vector | Kind::Record) {
                    return trouble(line, format!("{} has no `{name}` to change", kind.called()));
                }
                let known = known::property(name).filter(|_| kind == Kind::Thing);
                let known = known.map_or(Kind::Any, |(kind, _)| kind);
                let old = of(&from, name);
                Ok(format!("{old} = {}", changed(&old, known)?))
            }
            What::Item(list, place) => {
                let ((list, _), place) = (self.expr(list)?, self.number(place)?);
                let old = format!("kit.item({list}, {place})");
                Ok(format!("kit.put({list}, {place}, {})", changed(&old, Kind::Any)?))
            }
            _ => trouble(line, "this cannot be changed"),
        }
    }

    fn fitting(&self, new: &str, kind: Kind, known: Kind, target: &Expr, line: usize) -> Read<String> {
        let What::Name(name) = &target.what else {
            return Ok(new.to_owned());
        };
        if self.scope.locals.contains_key(name) || known == Kind::Any {
            return Ok(new.to_owned());
        }
        if known == Kind::Record && matches!(kind, Kind::Record | Kind::Any) {
            return Ok(format!("kit.held({new})"));
        }
        if known == kind {
            return Ok(new.to_owned());
        }
        match (known, kind) {
            (Kind::Text, Kind::Any | Kind::Thing | Kind::Number) => Ok(format!("kit.text({new})")),
            (Kind::List, Kind::Things) | (_, Kind::Any) => Ok(new.to_owned()),
            _ => {
                let (own, other) = (known.called(), kind.called());
                trouble(line, format!("`{name}` holds {own}, it cannot become {other}"))
            }
        }
    }

    pub(super) fn is_waiting(&self, name: &str) -> bool {
        self.waiting.contains(name)
    }
}

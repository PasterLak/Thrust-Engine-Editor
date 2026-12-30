use super::flows::{Step, Woven};
use super::value::{number, words};
use super::{Done, Table};
use crate::blocks::{Flow, Me, TURNS, moment};
use mlua::{Function, IntoLua, Lua, MultiValue, Value, Variadic};
use std::cell::{Cell, RefCell};
use std::hash::{DefaultHasher, Hash, Hasher};

struct Head {
    what: String,
    given: Vec<Value>,
    entry: u32,
    work: Value,
}

pub struct Row<'r> {
    table: &'r Table,
    given: Cell<bool>,
    give: &'r dyn Fn() -> Done<()>,
}

impl<'r> Row<'r> {
    pub fn new(table: &'r Table, give: &'r dyn Fn() -> Done<()>) -> Self {
        Self {
            table,
            given: Cell::new(false),
            give,
        }
    }

    pub fn on(&self) -> Done<&'r Table> {
        if !self.given.replace(true) {
            (self.give)()?;
        }
        Ok(self.table)
    }

    pub fn is_given(&self) -> bool {
        self.given.get()
    }
}

#[derive(Default)]
pub struct Heads {
    list: Vec<Head>,
    woven: Woven,
    works: Vec<Option<Function>>,
    calm: bool,
    pub mark: u32,
}

fn shown(value: Option<&Value>, usual: &str, row: &Row) -> Done<String> {
    Ok(match value {
        None | Some(Value::Nil) => usual.to_owned(),
        Some(Value::Function(work)) => words(&work.call::<Value>(row.on()?)?),
        Some(value) => words(value),
    })
}

fn truth(value: &Value) -> bool {
    !matches!(value, Value::Nil | Value::Boolean(false))
}

impl Heads {
    pub fn of(file: &Table, woven: Woven) -> Done<Self> {
        let mut list = Vec::new();
        for head in file.raw_get::<Vec<Table>>("whens")? {
            list.push(Head {
                what: head.raw_get("what")?,
                given: head.raw_get("given")?,
                entry: head.raw_get("entry")?,
                work: head.raw_get("work")?,
            });
        }
        let works: Table = file.raw_get("works")?;
        let works = (1..=woven.places.len()).map(|place| works.raw_get(place));
        let works = works.collect::<Done<_>>()?;
        let mut mark = DefaultHasher::new();
        woven.states.hash(&mut mark);
        for head in &list {
            (&head.what, head.entry).hash(&mut mark);
        }
        Ok(Self {
            mark: (mark.finish() as u32).max(2),
            list,
            woven,
            works,
            calm: file.raw_get::<Option<bool>>("calm")?.unwrap_or(false),
        })
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    fn starts(head: &Head, flow: &mut Flow, me: &RefCell<Me>, row: &Row) -> Done<bool> {
        let text = |place: usize, usual: &str| shown(head.given.get(place), usual, row);
        Ok(match head.what.as_str() {
            "start" => me.borrow().made,
            "copied" => me.borrow().copied,
            "step" => true,
            "key" => {
                let (key, state) = (text(0, "")?, text(1, "pressed")?);
                flow.eager(me.borrow().key(&key, &state), &state)
            }
            "mouse" => {
                let state = text(0, "clicked")?;
                let now = me.borrow().mouse_on(&state);
                flow.mouse(now, &state)
            }
            "touch" => {
                let name = text(0, "")?;
                let now = me.borrow().touches(&name);
                flow.turned(now)
            }
            "apart" => {
                let name = text(0, "")?;
                let now = !me.borrow().touches(&name);
                flow.turned(now)
            }
            "changes" => {
                let now = match head.given.first() {
                    Some(Value::Function(work)) => kept(&work.call::<Value>(row.on()?)?)?,
                    _ => return Ok(false),
                };
                let now = if now.1.is_empty() {
                    format!("{NUMBER}{}", now.0)
                } else {
                    now.1
                };
                let old = std::mem::replace(&mut flow.seen, now);
                !old.is_empty() && old != flow.seen
            }
            _ => match head.given.first() {
                Some(Value::Function(work)) => {
                    let now = truth(&work.call::<Value>(row.on()?)?);
                    flow.turned(now)
                }
                _ => false,
            },
        })
    }

    pub fn run(&self, flows: &mut [Flow], me: &RefCell<Me>, row: &Row) -> Done<()> {
        for (head, flow) in self.list.iter().zip(flows) {
            if me.borrow().gone {
                return Ok(());
            }
            let done = self.follow(head, flow, me, row);
            if done.is_err() {
                *flow = Flow {
                    was: flow.was,
                    ..Flow::default()
                };
                return done;
            }
        }
        Ok(())
    }

    fn follow(&self, head: &Head, flow: &mut Flow, me: &RefCell<Me>, row: &Row) -> Done<()> {
        if matches!(head.what.as_str(), "meet" | "news" | "hear") {
            return self.greet(head, flow, me, row);
        }
        let begins = Self::starts(head, flow, me, row)? && !(self.calm && flow.at != 0);
        if let Value::Function(work) = &head.work {
            return if begins { work.call(row.on()?) } else { Ok(()) };
        }
        if begins {
            flow.start();
            flow.at = head.entry;
        }
        self.advance(flow, me, row)
    }

    fn greet(&self, head: &Head, flow: &mut Flow, me: &RefCell<Me>, row: &Row) -> Done<()> {
        let guests: Vec<(f32, String)> = if head.what == "news" {
            let heard = me.borrow().all_heard();
            heard.iter().map(|text| (0.0, format!("{TEXT}{text}"))).collect()
        } else if head.what == "hear" {
            let letters = me.borrow().letters(&shown(head.given.first(), "", row)?);
            if !letters.is_empty() && !self.calm {
                flow.at = 0;
            }
            letters.into_iter().map(|data| (0.0, data)).collect()
        } else {
            let name = shown(head.given.first(), "", row)?;
            if matches!(name.as_str(), "mouse" | "edge") {
                let now = me.borrow().touches(&name);
                let begins = flow.turned(now);
                begins.then(|| (0.0, NIL.to_owned())).into_iter().collect()
            } else {
                let met = me.borrow().met(&name, &mut flow.near);
                met.into_iter().map(|other| (0.0, thing(other))).collect()
            }
        };
        let mut begun = false;
        for (number, text) in guests {
            if flow.at != 0 || me.borrow().gone {
                break;
            }
            if let Value::Function(work) = &head.work {
                work.call::<()>((row.on()?, Given(number, text)))?;
                continue;
            }
            flow.start();
            flow.say(0, text);
            flow.at = head.entry;
            begun = true;
            self.advance(flow, me, row)?;
        }
        if flow.at != 0 && !begun {
            return self.advance(flow, me, row);
        }
        Ok(())
    }

    fn advance(&self, flow: &mut Flow, me: &RefCell<Me>, row: &Row) -> Done<()> {
        let delta = me.borrow().delta;
        let mut turns = 0;
        while flow.at != 0 && !me.borrow().gone {
            turns += 1;
            if turns > TURNS {
                return Err(mlua::Error::runtime("this never ends, a wait() is missing"));
            }
            let states = &self.woven.states;
            let Some(state) = states.get(flow.at as usize - 1) else {
                flow.at = 0;
                return Ok(());
            };
            for step in state {
                match self.step(*step, flow, (me, delta), row)? {
                    Then::On => {}
                    Then::Again => break,
                    Then::Rest => return Ok(()),
                }
            }
        }
        Ok(())
    }

    fn call(&self, work: usize, flow: &Flow, row: &Row) -> Done<MultiValue> {
        let places = self.woven.places[work].iter();
        let given: Variadic<_> = places
            .map(|place| {
                let place = *place as usize;
                Given(flow.kept(place), flow.said(place).to_owned())
            })
            .collect();
        match &self.works[work] {
            Some(own) => own.call((row.on()?, given)),
            None => Ok(MultiValue::new()),
        }
    }

    fn numbers<const N: usize>(&self, work: usize, flow: &Flow, row: &Row) -> Done<[f32; N]> {
        let found = self.call(work, flow, row)?;
        let mut all = [0.0; N];
        for (place, own) in all.iter_mut().enumerate() {
            *own = of_number(found.get(place).unwrap_or(&Value::Nil))?;
        }
        Ok(all)
    }

    fn step(&self, step: Step, flow: &mut Flow, own: (&RefCell<Me>, f32), row: &Row) -> Done<Then> {
        let (me, delta) = own;
        match step {
            Step::Clear(from, count) => {
                for place in from..from + count {
                    flow.say(place as usize, NIL.to_owned());
                }
                return Ok(Then::On);
            }
            Step::Run(work) => {
                let found = self.call(work, flow, row)?;
                for (place, value) in self.woven.outs[work].iter().zip(&found) {
                    let (number, text) = kept(value)?;
                    flow.keep(*place as usize, number);
                    flow.say(*place as usize, text);
                }
                if me.borrow().gone {
                    return Ok(Then::Rest);
                }
                return Ok(Then::On);
            }
            Step::Wait(work, next) => {
                let late = if self.calm {
                    flow.wait.clamp(-delta, 0.0) + delta
                } else {
                    0.0
                };
                [flow.wait] = self.numbers(work, flow, row)?;
                if self.calm {
                    let least = if flow.wait > 0.0 { delta * LEAST } else { delta };
                    flow.wait = flow.wait.max(least);
                }
                flow.wait += late;
                flow.at = next;
            }
            Step::Waits => return Ok(rest(flow, delta)),
            Step::Glide(work, kept, next) => {
                let [seconds, x, y] = self.numbers(work, flow, row)?;
                flow.wait = seconds;
                for (more, value) in [x, y, me.borrow().position().z].into_iter().enumerate() {
                    flow.keep(kept as usize + more, value);
                }
                flow.at = next;
            }
            Step::Gliding(kept) => {
                let to = [0, 1, 2].map(|more| flow.kept(kept as usize + more));
                me.borrow_mut().glide(flow.wait, to);
                return Ok(rest(flow, delta));
            }
            Step::Swing(work, kept, next) => {
                let found = self.call(work, flow, row)?;
                let given = |place: usize| found.get(place).unwrap_or(&Value::Nil);
                let axis = me.borrow().axis(&words(given(1)));
                flow.wait = moment(of_number(given(2))?);
                flow.keep(kept as usize, axis as f32);
                flow.keep(kept as usize + 1, of_number(given(0))? / flow.wait);
                flow.at = next;
            }
            Step::Swinging(kept) => {
                let [axis, speed] = [0, 1].map(|more| flow.kept(kept as usize + more));
                me.borrow_mut().swing(flow.wait, axis as usize, speed);
                return Ok(rest(flow, delta));
            }
            Step::Go(next) => flow.at = next,
            Step::Rest(next) => {
                flow.at = next;
                return Ok(Then::Rest);
            }
            Step::Branch(work, yes, no) => {
                let found = self.call(work, flow, row)?;
                flow.at = if found.front().is_some_and(truth) { yes } else { no };
            }
            Step::Call(work, entry, after) => {
                let found = self.call(work, flow, row)?;
                let given: Vec<_> = found.iter().map(kept).collect::<Done<_>>()?;
                let numbers: Vec<_> = given.iter().map(|(number, _)| *number).collect();
                let deep = flow.calls.len();
                flow.call(entry, after, &numbers);
                if flow.calls.len() > deep {
                    for (place, (_, text)) in given.into_iter().enumerate() {
                        if !text.is_empty() {
                            flow.say(place, text);
                        }
                    }
                }
            }
            Step::Begin(work, kept, next) => {
                let found = self.call(work, flow, row)?;
                for place in 0..3 {
                    let value = match found.get(place) {
                        None if place == 2 => 1.0,
                        value => of_number(value.unwrap_or(&Value::Nil))?,
                    };
                    flow.keep(kept as usize + place, value);
                }
                flow.at = next;
            }
            Step::Left(kept, after) => {
                let [now, end, more] = [0, 1, 2].map(|place| flow.kept(kept as usize + place));
                if (more >= 0.0 && now > end) || (more < 0.0 && now < end) {
                    flow.at = after;
                } else {
                    return Ok(Then::On);
                }
            }
            Step::More(kept, head) => {
                let kept = kept as usize;
                let value = flow.kept(kept) + flow.kept(kept + 2);
                flow.keep(kept, value);
                flow.at = head;
            }
            Step::Stop => {
                flow.at = 0;
                return Ok(Then::Rest);
            }
            Step::Back => flow.back(),
        }
        Ok(Then::Again)
    }
}

enum Then {
    On,
    Again,
    Rest,
}

fn rest(flow: &mut Flow, delta: f32) -> Then {
    if flow.waits(delta) { Then::Rest } else { Then::On }
}

fn of_number(value: &Value) -> Done<f32> {
    super::value::float(value)
        .ok_or_else(|| mlua::Error::runtime(format!("a number was expected, not {}", value.type_name())))
}

struct Given(f32, String);

impl IntoLua for Given {
    fn into_lua(self, lua: &Lua) -> Done<Value> {
        Ok(match self.1.as_str() {
            "" => number(self.0),
            YES => Value::Boolean(true),
            NO => Value::Boolean(false),
            NIL => Value::Nil,
            text => return opened(lua, text),
        })
    }
}

const YES: &str = "yes";
const NO: &str = "no";
const NIL: &str = "nil";
const LEAST: f32 = 0.05;
const TEXT: &str = "=";
const NUMBER: &str = "#";
const THING: &str = "@";
const VECTOR: &str = "<";
const LIST: &str = "[";
const RECORD: &str = "{";
const COMMA: char = '\u{1f}';

fn thing(entity: thrust_ecs::Entity) -> String {
    format!("{THING}{}", entity.to_bits())
}

fn opened(lua: &Lua, text: &str) -> Done<Value> {
    if let Some(id) = text.strip_prefix(THING) {
        let id = id.parse::<u64>().unwrap_or_default() as i64;
        return lua.globals().raw_get::<Function>("__thing")?.call(id);
    }
    if text.starts_with(RECORD) {
        return lua.globals().raw_get::<Function>("__record")?.call(text);
    }
    if let Some(axes) = text.strip_prefix(VECTOR) {
        let axes = axes.split(COMMA).map(|axis| number(axis.parse().unwrap_or(0.0)));
        let axes: MultiValue = axes.collect();
        return lua.globals().raw_get::<Function>("vec")?.call(axes);
    }
    if let Some(items) = text.strip_prefix(LIST) {
        let table = lua.create_table()?;
        for item in items.split(COMMA).filter(|item| !item.is_empty()) {
            table.raw_push(match item {
                YES => Value::Boolean(true),
                NO => Value::Boolean(false),
                item => opened(lua, item)?,
            })?;
        }
        return Ok(Value::Table(table));
    }
    if let Some(own) = text.strip_prefix(NUMBER) {
        return Ok(number(own.parse().unwrap_or(0.0)));
    }
    Ok(Value::String(
        lua.create_string(text.strip_prefix(TEXT).unwrap_or(text))?,
    ))
}

fn table(own: &Table) -> Done<Option<String>> {
    if let Some(id) = own.raw_get::<Option<i64>>("id")? {
        return Ok(Some(format!("{THING}{}", id as u64)));
    }
    if let Some(text) = own.raw_get::<Option<String>>("=text")? {
        return Ok(Some(text));
    }
    if let Some(axes) = super::value::axes(&Value::Table(own.clone())) {
        let axes: Vec<_> = axes.iter().map(f32::to_string).collect();
        return Ok(Some(format!("{VECTOR}{}", axes.join(&COMMA.to_string()))));
    }
    if own.metatable().is_some() {
        return Ok(None);
    }
    let mut items = Vec::new();
    for item in own.sequence_values::<Value>() {
        let (number, text) = kept(&item?)?;
        if text.starts_with([LIST, VECTOR].map(|sign| sign.chars().next().unwrap_or('['))) {
            return Ok(None);
        }
        items.push(if text.is_empty() {
            format!("{NUMBER}{number}")
        } else {
            text
        });
    }
    Ok(Some(format!("{LIST}{}", items.join(&COMMA.to_string()))))
}

fn kept(value: &Value) -> Done<(f32, String)> {
    let text = match value {
        Value::Boolean(flag) => (if *flag { YES } else { NO }).to_owned(),
        Value::Nil => NIL.to_owned(),
        Value::String(text) => format!("{TEXT}{}", text.to_str()?),
        Value::Table(own) if let Some(text) = table(own)? => text,
        _ => {
            let number = super::value::float(value).ok_or_else(|| {
                mlua::Error::runtime(format!(
                    "a function that waits takes numbers, texts, true and false, not {}",
                    value.type_name()
                ))
            })?;
            return Ok((number, String::new()));
        }
    };
    Ok((0.0, text))
}

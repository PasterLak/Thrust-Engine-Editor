use super::cache::Cache;
use super::{BUSY, DONE, FAILED, Mind};
use crate::blocks::Me;
use crate::goal::Goal;
use crate::rules::{plain, word};
use crate::{Name, Walker};
use thrust_core::{Error, Result};
use thrust_ecs::Entity;
use thrust_minds::{Ask, Host, Status};
use thrust_reflect::{Registry, Value};

pub struct Actor<'a, 'w> {
    pub me: Me<'w>,
    pub registry: &'a Registry,
    pub cache: &'a mut Cache,
    pub mind: &'a mut Mind,
}

fn fact(ask: &Ask) -> String {
    let words = ask.args.iter().map(|arg| {
        let text = arg.text.as_str();
        let simple = |letter: char| letter.is_alphanumeric() || "_.-".contains(letter);
        if text.chars().all(simple) {
            text.to_owned()
        } else {
            word(&plain(text))
        }
    });
    format!("{}({})", ask.name, words.collect::<Vec<_>>().join(", "))
}

fn flag(yes: bool) -> Result<f32> {
    Ok(f32::from(u8::from(yes)))
}

impl<'a> Actor<'a, '_> {
    fn goal<'p>(&mut self, path: &'p str) -> Option<(Goal<'a>, &'p str)> {
        self.cache.goal(self.registry, &self.me, path)
    }

    fn at(&mut self, path: &str) -> Result<f32> {
        let found = self.goal(path);
        let found = found.and_then(|(goal, rest)| goal.number(self.me.world, rest));
        found.ok_or_else(|| Error::new("minds.value", format!("nobody here has a value `{path}`")))
    }

    pub fn give(&mut self, path: &str, value: f32) -> Result<()> {
        let missing = || Error::new("minds.value", format!("`{path}` cannot be set to a number"));
        let (goal, rest) = self.goal(path).ok_or_else(missing)?;
        let old = goal.number(self.me.world, rest).ok_or_else(missing)?;
        if (old - value).abs() <= f32::EPSILON * old.abs() {
            return Ok(());
        }
        let parts: Vec<_> = rest.split('.').collect();
        let whole = value.fract() == 0.0 && value.abs() < 1e9;
        let flags = matches!(goal.pick(self.me.world, &parts), Some(Value::Bool(_)));
        let value = match (flags, whole) {
            (true, _) => Value::from(value != 0.0),
            (_, true) => Value::from(value as i64),
            _ => Value::from(value),
        };
        goal.set(self.me.world, &parts, value).ok_or_else(missing)?
    }

    fn other(&mut self, ask: &Ask) -> Option<(Entity, f32)> {
        self.cache.nearest(&self.me, ask.text_of(0))
    }

    fn name_of(&mut self, ask: &Ask) -> Option<String> {
        let (entity, _) = self.other(ask)?;
        Some(self.me.world.get::<Name>(entity)?.text.clone())
    }

    fn said(&mut self, ask: &Ask, place: usize) -> String {
        let Some(arg) = ask.args.get(place) else {
            return String::new();
        };
        if arg.formula.asks().is_empty() {
            return arg.text.clone();
        }
        match arg.formula.value(self) {
            Ok(value) => crate::blocks::text(value),
            Err(_) => arg.text.clone(),
        }
    }
}

impl Host for Actor<'_, '_> {
    fn value(&mut self, ask: &Ask) -> Result<f32> {
        if ask.args.is_empty() && !ask.text.ends_with(')') {
            return match ask.name.as_str() {
                "time" => Ok(self.me.time),
                name => self.at(name),
            };
        }
        match (ask.name.as_str(), ask.args.len()) {
            ("distance", 1) => Ok(self.other(ask).map_or(1e6, |(_, away)| away)),
            ("near", 1 | 2) => {
                let reach = ask.number(1, self)?.unwrap_or(3.0);
                flag(self.other(ask).is_some_and(|(_, away)| away <= reach))
            }
            ("sees", 1..=3) => {
                let reach = ask.number(1, self)?.unwrap_or(f32::MAX);
                let angle = ask.number(2, self)?.unwrap_or(360.0);
                let others = self.cache.all(&self.me, ask.text_of(0));
                flag(others.iter().any(|other| self.me.sees_at(*other, reach, angle)))
            }
            ("touches", 1) => {
                let name = self.name_of(ask);
                flag(name.is_some_and(|name| self.me.touches(&name)))
            }
            ("count", 1) => Ok(self.cache.count(&self.me, ask.text_of(0)) as f32),
            ("heard", 1) => flag(self.me.heard(ask.text_of(0))),
            ("grounded", 0) => flag(self.me.grounded()),
            ("random", 2) => {
                let low = ask.number(0, self)?.unwrap_or_default();
                let high = ask.number(1, self)?.unwrap_or_default();
                Ok(self.me.random(low, high))
            }
            ("way_cost", 3) => {
                let [graph, from, to] = [0, 1, 2].map(|place| ask.text_of(place));
                self.me.try_way_cost(graph, from, to)
            }
            _ => {
                let question = self.cache.fact(&ask.text, || fact(ask));
                flag(self.me.book(|book, me| book.is_true_as(me, question))?)
            }
        }
    }

    fn act(&mut self, deed: &Ask, fresh: bool) -> Result<Status> {
        let done = Ok(Status::Done);
        match (deed.name.as_str(), deed.args.len()) {
            ("walk_to", 1) => {
                let Some(name) = self.name_of(deed) else {
                    return Ok(Status::Failed);
                };
                if fresh {
                    self.me.stop_walking();
                    self.me.walk_to(&name);
                    self.me.change::<Walker>(|walker| walker.arrived = false);
                    return Ok(Status::Busy);
                }
                let lost = self.me.world.get::<Walker>(self.me.own);
                if lost.is_some_and(|walker| walker.lost) {
                    self.me.stop_walking();
                    return Ok(Status::Failed);
                }
                if !self.me.has_arrived() {
                    return Ok(Status::Busy);
                }
                self.me.stop_walking();
            }
            ("follow", 1 | 2) => {
                let Some(name) = self.name_of(deed) else {
                    return Ok(Status::Failed);
                };
                match deed.number(1, self)? {
                    Some(speed) => self.me.follow(&name, speed),
                    None => self.me.walk_to(&name),
                }
                return Ok(Status::Busy);
            }
            ("say", 1 | 2) => {
                let words = self.said(deed, 0);
                let seconds = deed.number(1, self)?;
                self.me.say(&words, Some(seconds.unwrap_or(2.0)));
            }
            ("send", 1) => self.me.send(deed.text_of(0)),
            ("play_sound", 1) => self.me.sound(deed.text_of(0)),
            ("act", 1) => self.me.act(deed.text_of(0)),
            ("act_once", 1) => {
                if fresh {
                    self.me.act_once(deed.text_of(0));
                    return Ok(Status::Busy);
                }
                return Ok(if self.me.has_acted() {
                    Status::Done
                } else {
                    Status::Busy
                });
            }
            ("set", 2) => {
                let value = deed.number(1, self)?.unwrap_or_default();
                self.give(deed.text_of(0), value)?;
            }
            ("know" | "forget" | "change_fact", 1) => {
                let known = deed.args[0].formula.asks().first();
                let known = known.ok_or_else(|| {
                    let text = format!("write know(has_key(me, red_key)), not {}", deed.text);
                    Error::new("minds.deed", text)
                })?;
                let fact = self.cache.fact(&known.text, || fact(known));
                self.me.book(|book, me| match deed.name.as_str() {
                    "know" => book.know_as(me, fact),
                    "forget" => book.forget_as(me, fact),
                    _ => book.change_as(me, fact),
                })?;
            }
            ("remove", 0) => self.me.gone = true,
            _ => {
                if fresh {
                    self.mind.given.clear();
                    for place in 0..deed.args.len() {
                        let word = self.said(deed, place);
                        self.mind.given.push(word);
                    }
                    deed.name.clone_into(&mut self.mind.doing);
                    self.mind.answer = BUSY;
                    return Ok(Status::Busy);
                }
                let answer = std::mem::replace(&mut self.mind.answer, BUSY);
                if answer != BUSY {
                    self.mind.doing.clear();
                }
                return Ok(match answer {
                    DONE => Status::Done,
                    FAILED => Status::Failed,
                    _ => Status::Busy,
                });
            }
        }
        done
    }

    fn leave(&mut self, deed: &Ask) -> Result<()> {
        if matches!(deed.name.as_str(), "walk_to" | "follow") {
            self.me.stop_walking();
        }
        self.mind.doing.clear();
        self.mind.answer = BUSY;
        Ok(())
    }
}

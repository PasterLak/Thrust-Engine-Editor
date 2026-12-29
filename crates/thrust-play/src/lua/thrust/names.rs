use super::super::print::quoted;
use super::super::tree::Read;
use super::common::is_only_common;
use super::known::{self, Kind, PAUSES, TAKEN};
use super::near::maybe;
use super::speak::{Speaker, each, joined, local};
use super::syntax::{Body, Do, Expr, Page, Said, Value, What};
use super::words::trouble;
use std::collections::BTreeSet;
use std::fmt::Write;

impl<'p> Speaker<'p> {
    pub(super) fn names(&mut self, page: &'p Page) -> Read<()> {
        for own in &page.values {
            let (name, line) = (own.name.as_str(), own.line);
            if self.fields.contains_key(name) || self.shared.contains_key(name) {
                return trouble(line, format!("`{name}` is written twice at the top"));
            }
            free(name, line, "value")?;
            if known::property(name).is_some() {
                let text = format!("every thing has `{name}` already, change it inside when start {{ }}");
                return trouble(line, text);
            }
            if known::OF_THINGS.contains_key(name) && known::is_reserved(name) {
                return trouble(line, format!("`{name}` is a command, choose another name"));
            }
            if let Some((part, _)) = self.base_kind(name) {
                let text = format!(
                    "{part} has `{name}` already, set it in the properties or inside when start {{ }}"
                );
                return trouble(line, text);
            }
            if own.shared && name.chars().any(char::is_uppercase) {
                return trouble(line, format!("write the shared `{name}` in small letters"));
            }
            if let Some(range) = super::guards::range(own)? {
                self.ranges.insert(name, range);
            }
            let kind = own.start.as_ref().map_or(Kind::Any, |start| self.kind(start));
            if own.shared {
                self.shared.insert(name, kind);
            } else {
                self.fields.insert(name, kind);
            }
        }
        for own in &page.functions {
            let (name, line) = (own.name.as_str(), own.line);
            free(name, line, "function")?;
            if known::is_reserved(name) || PAUSES.contains(&name) {
                return trouble(
                    line,
                    format!("there is a command `{name}` already, choose another name"),
                );
            }
            if self.fields.contains_key(name) || self.shared.contains_key(name) {
                return trouble(line, format!("`{name}` is a value already, choose another name"));
            }
            if self.functions.insert(name, own).is_some() {
                return trouble(line, format!("two functions are called `{name}`"));
            }
        }
        Ok(())
    }

    pub(super) fn values(&mut self, page: &Page) -> Read<()> {
        let (mut fields, mut shared) = (Vec::new(), Vec::new());
        for own in &page.values {
            let Some(start) = &own.start else { continue };
            let text = self.first(own, start)?;
            let list = if own.shared { &mut shared } else { &mut fields };
            list.push(format!("[{}] = {text}", quoted(&own.name)));
        }
        let mut text = if is_only_common(page) {
            "__calm()".to_owned()
        } else {
            format!("local Own = part {{ {} }} __calm()", fields.join(", "))
        };
        if let Some((part, _)) = self.base {
            let _ = write!(
                text,
                " Own:when(\"start\", (function(self) kit.extend(\"{part}\") end))"
            );
        }
        if !shared.is_empty() {
            let _ = write!(text, " shared {{ {} }}", shared.join(", "));
        }
        text.push_str(&self.bounds());
        let given = page.values.iter().filter(|own| own.given);
        let given: Vec<_> = given.map(|own| quoted(&own.name)).collect();
        if !given.is_empty() {
            let _ = write!(
                text,
                " Own:when(\"start\", (function(self) kit.given(self, {}) end))",
                given.join(", ")
            );
        }
        self.put(1, &text);
        Ok(())
    }

    fn first(&self, own: &Value, start: &Expr) -> Read<String> {
        let (name, line) = (&own.name, start.line);
        if !constant(start) {
            let text = format!("`{name}` needs a plain value here, work it out inside when start {{ }}");
            return trouble(line, text);
        }
        let kind = self.kind(start);
        if own.shared && kind == Kind::Vector {
            let text = format!("the shared `{name}` can be a number, a text, true, false or a list");
            return trouble(line, text);
        }
        if let What::List(items) = &start.what {
            let texts = items.iter().map(|item| match &item.what {
                What::Text(_) => self.expr(item).map(|(text, _)| text),
                _ if matches!(self.kind(item), Kind::Number | Kind::Record) => {
                    Ok(format!("kit.held({})", self.expr(item)?.0))
                }
                _ => trouble(item.line, "a list at the top holds texts, numbers and records"),
            });
            let texts: Vec<_> = texts.collect::<Read<_>>()?;
            return Ok(format!("{{ {} }}", texts.join(", ")));
        }
        if kind == Kind::Nothing {
            let text = format!("`{name}` needs a value to begin with, for example 0, \"\" or false");
            return trouble(line, text);
        }
        let text = self.expr(start)?.0;
        Ok(if kind == Kind::Record {
            format!("kit.held({text})")
        } else {
            text
        })
    }

    pub(super) fn base_kind(&self, name: &str) -> Option<(&'p str, Kind)> {
        let (part, fields) = self.base.filter(|_| !self.in_common)?;
        let is_older = known::property(name).is_some();
        let kind = fields.get(name).filter(|_| !is_older)?;
        Some((part, *kind))
    }

    fn is_own(&self, name: &str) -> bool {
        self.fields.contains_key(name) || self.shared.contains_key(name) || self.base_kind(name).is_some()
    }

    pub(super) fn is_known(&self, name: &str) -> bool {
        self.is_own(name) || known::property(name).is_some()
    }

    pub(super) fn guess(&self, name: &str) -> String {
        let properties = known::PROPERTIES.iter().map(|(name, ..)| *name);
        let all = self.fields.keys().chain(self.shared.keys()).copied();
        let locals = self.scope.locals.keys().map(String::as_str);
        let long = name.chars().count() > 2;
        let base = self
            .base
            .iter()
            .flat_map(|(_, fields)| fields.keys().map(String::as_str));
        maybe(
            name,
            all.chain(base).chain(locals).chain(properties.filter(|_| long)),
        )
    }

    pub(super) fn input(&mut self, name: &str, kind: Kind, line: usize) -> Read<()> {
        free(name, line, "value")?;
        if self.is_own(name) {
            return trouble(
                line,
                format!("`{name}` is known already, choose another name here"),
            );
        }
        self.scope.locals.insert(name.to_owned(), (kind, line));
        self.scope.read.get_mut().insert(name.to_owned());
        Ok(())
    }

    fn meet(&mut self, name: &str, kind: Kind, line: usize) {
        let kind = match self.scope.locals.get(name) {
            Some((known, _)) => joined(*known, kind),
            None => kind,
        };
        let line = self.scope.locals.get(name).map_or(line, |(_, line)| *line);
        self.scope.locals.insert(name.to_owned(), (kind, line));
    }

    pub(super) fn gather(&mut self, body: &Body) -> Read<Vec<String>> {
        let given: BTreeSet<String> = self.scope.locals.keys().cloned().collect();
        let (mut stats, mut set) = (Vec::new(), BTreeSet::new());
        each(body, &mut |own| stats.push(own));
        for own in &stats {
            match &own.what {
                Do::Set(target, math, value) => {
                    let What::Name(name) = &target.what else { continue };
                    self.is_free(name, own.line)?;
                    if self.is_known(name) {
                        continue;
                    }
                    free(name, own.line, "value")?;
                    if math.is_none() {
                        set.insert(name.clone());
                    }
                    let kind = if math.is_some() {
                        Kind::Number
                    } else {
                        self.kind(value)
                    };
                    self.meet(name, kind, own.line);
                }
                Do::Count(name, ..) => {
                    self.taken(name, own.line)?;
                    set.insert(name.clone());
                    self.meet(name, Kind::Number, own.line);
                    self.scope.read.get_mut().insert(name.clone());
                }
                Do::Each(name, list, _) => {
                    self.taken(name, own.line)?;
                    set.insert(name.clone());
                    if self.scope.has_pauses() {
                        self.scope.guests.push(name.clone());
                    }
                    let kind = if self.kind(list) == Kind::Things {
                        Kind::Thing
                    } else {
                        Kind::Any
                    };
                    self.meet(name, kind, own.line);
                    self.scope.read.get_mut().insert(name.clone());
                }
                _ => {}
            }
        }
        for (name, (_, line)) in &self.scope.locals {
            if !set.contains(name) && !given.contains(name) {
                let hint = self.guess(name);
                let text = if hint.is_empty() {
                    format!("`{name}` has no value yet, write {name} = 0 at the top of the file")
                } else {
                    format!("there is no value `{name}`{hint}")
                };
                return trouble(*line, text);
            }
        }
        let names = self.scope.locals.keys().filter(|name| !given.contains(*name));
        Ok(names.map(|name| local(name)).collect())
    }

    fn taken(&self, name: &str, line: usize) -> Read<()> {
        free(name, line, "value")?;
        if self.is_known(name) {
            return trouble(
                line,
                format!("`{name}` is known already, choose another name here"),
            );
        }
        Ok(())
    }
}

pub(super) fn one_of(own: &Expr, known: &[&str]) -> Read<()> {
    let What::Text(said) = &own.what else {
        return Ok(());
    };
    let [Said::Plain(text)] = said.as_slice() else {
        return Ok(());
    };
    if known.contains(&text.as_str()) {
        return Ok(());
    }
    let words = format!("\"{}\"", known.join("\", \""));
    trouble(own.line, format!("\"{text}\" is not one of {words}"))
}

pub(super) fn constant(own: &Expr) -> bool {
    match &own.what {
        What::Number(_) | What::Flag(_) | What::Nothing => true,
        What::Text(said) => said.iter().all(|said| matches!(said, Said::Plain(_))),
        What::List(items) => items.iter().all(constant),
        What::Record(fields) => fields.iter().all(|(_, own)| constant(own)),
        What::Minus(inner) | What::Group(inner) => constant(inner),
        What::Math(_, one, other) => constant(one) && constant(other),
        What::Call(name, given) => name == "vec" && given.iter().all(|given| constant(&given.value)),
        _ => false,
    }
}

fn free(name: &str, line: usize, what: &str) -> Read<()> {
    if TAKEN.contains(&name) || (what == "value" && matches!(name, "other" | "message")) {
        return trouble(line, format!("the name `{name}` is taken, choose another one"));
    }
    Ok(())
}

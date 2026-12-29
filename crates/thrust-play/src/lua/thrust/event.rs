use super::super::tree::Read;
use super::known::EVENTS;
use super::near::maybe;
use super::parse::Reader;
use super::syntax::{Event, Expr, When};
use super::words::{Sort, trouble};

impl Reader {
    pub(super) fn event(&mut self) -> Read<Event> {
        let line = self.line();
        let when = if self.eat("every") {
            if self.says("step") {
                self.at += 1;
                When::Step
            } else {
                When::Every(self.condition()?)
            }
        } else {
            self.at += 1;
            self.reason()?
        };
        let body = self.body()?;
        Ok(Event { when, body, line })
    }

    fn reason(&mut self) -> Read<When> {
        let line = self.line();
        if self.ends() {
            return self.wrong("what to wait for");
        }
        if self.now().sort != Sort::Name || !EVENTS.contains(&self.now().text.as_str()) {
            let first = self.now().clone();
            let start = self.at;
            let found = self.condition()?;
            let bare = self.at == start + 1 && first.sort == Sort::Name;
            let hint = maybe(&first.text, EVENTS.into_iter());
            if bare && !hint.is_empty() {
                return trouble(line, format!("there is no event `{}`{hint}", first.text));
            }
            return Ok(When::True(found));
        }
        let name = self.now().text.clone();
        self.at += 1;
        let given = if self.is("(") { self.given()? } else { Vec::new() };
        let mut given = given.into_iter().map(|own| own.value);
        let mut next = || given.next();
        let needs = |found: Option<Expr>, example: &str| match found {
            Some(found) => Ok(found),
            None => trouble(line, format!("write {example}")),
        };
        let when = match name.as_str() {
            "start" => When::Start,
            "copied" => When::Copied,
            "click" => When::Click,
            "step" => return trouble(line, "write every step { }"),
            "touch" => When::Touch(next()),
            "apart" => When::Apart(needs(next(), "when apart(\"Player\") { }")?),
            "mouse" => When::Mouse(needs(next(), "when mouse(\"pointed at\") { }")?),
            "hear" => When::Hear(next()),
            "changes" => When::Changes(needs(next(), "when changes(health) { }")?),
            _ => When::Key(needs(next(), "when key(\"space\") { }")?, next()),
        };
        if given.next().is_some() {
            return trouble(line, format!("`when {name}` has too many values in its brackets"));
        }
        Ok(when)
    }
}

use super::super::print::quoted;
use super::super::tree::Read;
use super::guards::{Need, broken, sure_all};
use super::known::{self, Command, Input, Kind, PAUSES, Wants};
use super::names::one_of;
use super::near::maybe;
use super::speak::{Speaker, function};
use super::syntax::{Expr, Given, What};
use super::words::trouble;

fn arranged<'g>(command: &Command, given: &'g [Given], line: usize) -> Read<Vec<Option<&'g Expr>>> {
    let mut all: Vec<Option<&Expr>> = vec![None; command.inputs.len()];
    for (index, own) in given.iter().enumerate() {
        let place = match &own.label {
            None => index,
            Some(label) => {
                let names = || command.inputs.iter().map(|input| input.name);
                let Some(place) = names().position(|name| name == label) else {
                    let hint = maybe(label, names());
                    let hint = if hint.is_empty() {
                        format!(", write {}", command.shown())
                    } else {
                        hint
                    };
                    return trouble(line, format!("`{}` has no `{label}`{hint}", command.name));
                };
                place
            }
        };
        match all.get_mut(place) {
            None => return trouble(line, format!("too many values, write {}", command.shown())),
            Some(Some(_)) => {
                let name = command.inputs[place].name;
                return trouble(line, format!("`{name}` is given twice"));
            }
            Some(empty) => *empty = Some(&own.value),
        }
    }
    let missing = command
        .inputs
        .iter()
        .zip(&all)
        .find(|(input, own)| input.needed && own.is_none());
    if let Some((input, _)) = missing {
        let text = format!("`{}` is missing, write {}", input.name, command.shown());
        return trouble(line, text);
    }
    while all.last().is_some_and(Option::is_none) {
        all.pop();
    }
    Ok(all)
}

impl Speaker<'_> {
    fn given(&self, input: Input, own: &Expr, command: &Command) -> Read<String> {
        let (text, kind) = self.expr(own)?;
        if command.name == "nearest" && kind == Kind::Things {
            return Ok(text);
        }
        let odd = || {
            let (name, kind) = (input.name, kind.called());
            let wanted = match input.wants {
                Wants::Number => "a number",
                Wants::Flag => "true or false",
                Wants::Who => "a name or a thing",
                _ => "a text",
            };
            let text = format!("`{name}` has to be {wanted}, not {kind}: {}", command.shown());
            trouble(own.line, text)
        };
        match (input.wants, kind) {
            (Wants::Any, _)
            | (_, Kind::Any)
            | (Wants::Number, Kind::Number)
            | (Wants::Flag, Kind::Flag)
            | (Wants::Text | Wants::Who, Kind::Text)
            | (Wants::Who, Kind::Thing) => {}
            (Wants::Text, Kind::Number | Kind::Flag | Kind::Thing | Kind::Vector) => {}
            _ => return odd(),
        }
        Ok(match (input.wants, kind) {
            (Wants::Text, Kind::Text) | (Wants::Who, Kind::Text) => text,
            (Wants::Text, _) => format!("kit.text({text})"),
            (Wants::Who, _) => format!("kit.who({text})"),
            _ => text,
        })
    }

    fn inputs(&self, command: &Command, given: &[Given], line: usize) -> Read<String> {
        let all = arranged(command, given, line)?;
        let texts = all
            .into_iter()
            .zip(&command.inputs)
            .map(|(own, input)| match own {
                Some(own) => self.given(*input, own, command),
                None => Ok("nil".into()),
            });
        Ok(texts.collect::<Read<Vec<_>>>()?.join(", "))
    }

    fn fact(&self, given: &[Given], command: &Command, line: usize) -> Read<String> {
        let all = arranged(command, given, line)?;
        let Some(Some(own)) = all.first() else {
            return trouble(line, "a fact is missing");
        };
        let What::Call(name, words) = &own.what else {
            let (text, kind) = self.expr(own)?;
            return match kind {
                Kind::Text | Kind::Any => Ok(text),
                _ => {
                    let text = format!("write a fact: {}(has_key(player, red_key))", command.name);
                    trouble(own.line, text)
                }
            };
        };
        let mut parts = vec![quoted(&format!("{name}("))];
        for (index, word) in words.iter().enumerate() {
            if index > 0 {
                parts.push(quoted(", "));
            }
            parts.push(match &word.value.what {
                What::Me => quoted("me"),
                What::Name(name) if !self.is_value(name) => quoted(name),
                _ => format!("kit.word({})", self.expr(&word.value)?.0),
            });
        }
        parts.push(quoted(")"));
        Ok(parts.join(" .. ").replace("\" .. \"", ""))
    }

    pub(super) fn is_value(&self, name: &str) -> bool {
        self.scope.locals.contains_key(name)
            || self.fields.contains_key(name)
            || self.shared.contains_key(name)
            || self.base_kind(name).is_some()
    }

    fn reachable(&self, command: &Command, line: usize) -> Read<()> {
        let name = command.name;
        let own = known::OF_THINGS.contains_key(name) || known::OF_FACTS.contains_key(name);
        if own && self.fields.contains_key(command.lua) {
            let text = format!(
                "`{}` is a value of this script, give it another name to use the command {name}()",
                command.lua
            );
            return trouble(line, text);
        }
        if own && self.functions.contains_key(command.lua) {
            let text = format!(
                "`{}` is a function of this script, give it another name to use the command {name}()",
                command.lua
            );
            return trouble(line, text);
        }
        Ok(())
    }

    fn unknown<T>(&self, line: usize, name: &str) -> Read<T> {
        let own = self.functions.keys().copied();
        let hint = maybe(name, own.chain(known::commands().map(|command| command.name)));
        let more = if hint.is_empty() {
            format!(". To make it, write function {name}() {{ }}")
        } else {
            hint
        };
        trouble(line, format!("there is no command `{name}`{more}"))
    }

    pub(super) fn question(&self, line: usize, given: &[Given]) -> Read<String> {
        let command = &known::OF_THINGS["ask"];
        self.reachable(command, line)?;
        let list = self.inputs(command, given, line)?;
        match given.first().map_or(Kind::Any, |own| self.kind(&own.value)) {
            Kind::List | Kind::Things | Kind::Any => Ok(format!("kit.ask(self, {list})")),
            _ => trouble(
                line,
                "ask needs a list of answers: answer = ask([\"yes\", \"no\"])",
            ),
        }
    }

    pub(super) fn call(&self, line: usize, name: &str, given: &[Given], alone: bool) -> Read<String> {
        if let Some(own) = self.functions.get(name) {
            if self.is_waiting(name) && !alone {
                let text = format!("`{name}` waits, write it on a line of its own: answer = {name}()");
                return trouble(line, text);
            }
            return self.own_call(line, name, &own.inputs, given);
        }
        let Some(command) = known::find(name) else {
            return self.unknown(line, name);
        };
        self.reachable(command, line)?;
        if PAUSES.contains(&name) && !alone {
            let more = if name == "ask" {
                ": answer = ask([\"yes\", \"no\"])"
            } else {
                ""
            };
            return trouble(
                line,
                format!("`{name}` waits, so it stands on a line of its own{more}"),
            );
        }
        if name == "wait_until" {
            let all = arranged(command, given, line)?;
            let Some(Some(own)) = all.first() else {
                return trouble(line, "write wait_until(grounded())");
            };
            return Ok(format!("while not {} do wait() end", self.condition(own)?));
        }
        if name == "tell" {
            let inputs = self.inputs(command, given, line)?;
            return Ok(format!("while not self:tell({inputs}) do wait() end"));
        }
        if known::OF_FACTS.contains_key(name) {
            return Ok(format!(
                "self:{}({})",
                command.lua,
                self.fact(given, command, line)?
            ));
        }
        let own = known::OF_THINGS.contains_key(name);
        if let ("mouse_on", Some(first)) = (name, given.first()) {
            one_of(&first.value, &known::MOUSE[..5])?;
        }
        let inputs = self.inputs(command, given, line)?;
        if !alone && command.gives == Kind::Nothing {
            let text = format!("`{name}` does something, but gives no value back");
            return trouble(line, text);
        }
        let start = if own { "self:" } else { "" };
        Ok(format!("{start}{}({inputs})", command.lua))
    }

    fn own_call(&self, line: usize, name: &str, names: &[String], given: &[Given]) -> Read<String> {
        let example = || format!("{name}({})", names.join(", "));
        let mut all: Vec<Option<&Expr>> = vec![None; names.len()];
        for (index, own) in given.iter().enumerate() {
            let place = match &own.label {
                None => Some(index),
                Some(label) => names.iter().position(|name| name == label),
            };
            let Some(empty) = place.and_then(|place| all.get_mut(place)) else {
                return trouble(line, format!("these values do not fit, write {}", example()));
            };
            *empty = Some(&own.value);
        }
        if all.iter().any(Option::is_none) {
            return trouble(line, format!("a value is missing, write {}", example()));
        }
        let all: Vec<_> = all.into_iter().flatten().collect();
        if let Some(own) = self.functions.get(name)
            && let Some(promise) = &own.needs
        {
            let need = Need {
                name: name.to_owned(),
                inputs: own.inputs.clone(),
                promise: promise.clone(),
            };
            if let Some(text) = broken(&need, &sure_all(&all)) {
                return trouble(line, text);
            }
        }
        let texts = all.into_iter().map(|own| Ok(self.expr(own)?.0));
        let mut texts: Vec<_> = texts.collect::<Read<_>>()?;
        if self.functions.get(name).is_some_and(|own| own.shared) {
            texts.insert(0, "self".into());
            return Ok(format!("common.{}({})", function(name), texts.join(", ")));
        }
        if self.in_common {
            let text = format!("`{name}` belongs to one thing, a shared function reaches only shared ones");
            return trouble(line, text);
        }
        Ok(format!("self:{}({})", function(name), texts.join(", ")))
    }

    pub(super) fn command(&self, own: &Expr) -> Read<String> {
        match &own.what {
            What::Call(name, given) => {
                let text = self.call(own.line, name, given, true)?;
                match known::find(name) {
                    Some(command)
                        if !self.functions.contains_key(name.as_str())
                            && command.gives != Kind::Nothing
                            && !matches!(name.as_str(), "pull_body" | "throw_body") =>
                    {
                        trouble(
                            own.line,
                            format!("`{name}` answers a question, nobody uses the answer here"),
                        )
                    }
                    _ => Ok(text),
                }
            }
            What::Method(from, name, given) => self.method(from, name, given),
            _ => self.expr(own).map(|(text, _)| text),
        }
    }

    pub(super) fn method(&self, from: &Expr, name: &str, given: &[Given]) -> Read<String> {
        let line = from.line;
        if let What::Name(part) = &from.what
            && part.starts_with(char::is_uppercase)
            && !self.is_value(part)
        {
            return self.foreign(part, name, given, line);
        }
        let (text, kind) = self.expr(from)?;
        let action = known::OF_THINGS.get(name);
        let value = known::OF_VALUES.get(name);
        let list = matches!(name, "add" | "remove" | "remove_at" | "clear");
        match (kind, action, value) {
            (Kind::Thing, Some(_), _) if PAUSES.contains(&name) => {
                trouble(line, format!("only a thing itself can `{name}`"))
            }
            (Kind::Thing | Kind::Any, Some(command), None) | (Kind::Thing, Some(command), Some(_)) => {
                Ok(format!("{text}:{name}({})", self.inputs(command, given, line)?))
            }
            (Kind::List | Kind::Things | Kind::Any, _, Some(command)) if list => {
                let inputs = self.inputs(command, given, line)?;
                let comma = if inputs.is_empty() { "" } else { ", " };
                Ok(format!("kit.{name}({text}{comma}{inputs})"))
            }
            (Kind::Vector | Kind::Any, _, Some(command)) if !list => {
                Ok(format!("{text}:{name}({})", self.inputs(command, given, line)?))
            }
            _ => {
                let names: Vec<_> = match kind {
                    Kind::List | Kind::Things => vec!["add", "remove", "remove_at", "clear"],
                    Kind::Vector => vec!["length", "distance", "unit"],
                    Kind::Thing | Kind::Any => known::OF_THINGS.keys().copied().collect(),
                    _ => Vec::new(),
                };
                let hint = maybe(name, names.into_iter());
                trouble(line, format!("{} has no command `{name}`{hint}", kind.called()))
            }
        }
    }
}

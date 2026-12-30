use super::super::print::quoted;
use super::super::tree::Read;
use super::known::{self, Kind};
use super::speak::{Place, Speaker, local, of};
use super::syntax::{Expr, Said, What};
use super::words::trouble;

type Found = (String, Kind);

const ONE: &str = "one";

fn shown(own: &Expr) -> Option<String> {
    match &own.what {
        What::Name(name) => Some(name.clone()),
        What::Field(from, name) => Some(format!("{}.{name}", shown(from)?)),
        What::Text(said) => match said.as_slice() {
            [Said::Plain(text)] => Some(format!("\"{text}\"")),
            _ => None,
        },
        _ => None,
    }
}

fn is_same(own: &Expr) -> Option<[&Expr; 2]> {
    match &own.what {
        What::Compare(list, signs) if signs.as_slice() == ["="] => Some([&list[0], &list[1]]),
        _ => None,
    }
}

impl Speaker<'_> {
    pub(super) fn kind(&self, own: &Expr) -> Kind {
        match &own.what {
            What::Nothing => Kind::Nothing,
            What::Me => Kind::Thing,
            What::Number(_) => Kind::Number,
            What::Text(_) => Kind::Text,
            What::Flag(_) | What::Compare(..) | What::In(..) | What::Joined(..) | What::Not(_) => Kind::Flag,
            What::Name(name) => self.kind_of(name),
            What::List(items) if !items.is_empty() => {
                let things = items.iter().all(|item| self.kind(item) == Kind::Thing);
                if things { Kind::Things } else { Kind::List }
            }
            What::List(_) => Kind::List,
            What::Where(list, _) => self.kind(list),
            What::Record(_) => Kind::Record,
            What::Item(list, _) if self.kind(list) == Kind::Things => Kind::Thing,
            What::Item(..) => Kind::Any,
            What::Field(..) if self.beside(own).is_some() => {
                self.beside(own).map_or(Kind::Any, |own| self.kind(&own))
            }
            What::Field(from, name) => match (self.kind(from), name.as_str()) {
                (Kind::List | Kind::Things, "count") | (Kind::Vector, "x" | "y" | "z") => Kind::Number,
                (Kind::Thing, name) => known::property(name).map_or(Kind::Any, |(kind, _)| kind),
                _ => Kind::Any,
            },
            What::Call(name, _) => match known::find(name) {
                Some(command) if !self.functions.contains_key(name.as_str()) => command.gives,
                _ => Kind::Any,
            },
            What::Method(from, name, _) => {
                let list = if self.kind(from) == Kind::Vector {
                    &known::OF_VALUES
                } else {
                    &known::OF_THINGS
                };
                list.get(name.as_str()).map_or(Kind::Any, |command| command.gives)
            }
            What::Math(_, one, other) => match (self.kind(one), self.kind(other)) {
                (Kind::Vector, _) | (_, Kind::Vector) => Kind::Vector,
                (Kind::Any, _) | (_, Kind::Any) => Kind::Any,
                _ => Kind::Number,
            },
            What::Minus(inner) | What::PerSecond(inner) | What::Group(inner) => self.kind(inner),
        }
    }

    fn chosen(&self, list: &Expr, test: &Expr) -> Read<String> {
        let (text, kind) = self.expr(list)?;
        let own = match kind {
            Kind::Things => Kind::Thing,
            Kind::List | Kind::Any => Kind::Any,
            _ => {
                let text = format!("where picks from a list, not from {}", kind.called());
                return trouble(list.line, text);
            }
        };
        self.scope.ones.borrow_mut().push(own);
        let test = self.condition(test);
        self.scope.ones.borrow_mut().pop();
        Ok(format!(
            "kit.where({text}, function({}) return {} end)",
            local(ONE),
            test?
        ))
    }

    fn one(&self, name: &str) -> Option<Kind> {
        self.scope.ones.borrow().last().copied().filter(|_| name == ONE)
    }

    fn kind_of(&self, name: &str) -> Kind {
        if let Some(kind) = self.one(name) {
            return kind;
        }
        if let Some((kind, _)) = self.scope.locals.get(name) {
            return *kind;
        }
        let own = self.fields.get(name).or_else(|| self.shared.get(name));
        own.copied()
            .or_else(|| known::property(name).map(|(kind, _)| kind))
            .or_else(|| self.base_kind(name).map(|(_, kind)| kind))
            .unwrap_or(Kind::Any)
    }

    pub(super) fn name_of(&self, own: &Expr) -> Read<Found> {
        let What::Name(name) = &own.what else {
            return self.expr(own);
        };
        let kind = self.kind_of(name);
        if self.one(name).is_some() {
            return Ok((local(name), kind));
        }
        if self.scope.locals.contains_key(name) {
            self.scope.read.borrow_mut().insert(name.clone());
            return Ok((local(name), kind));
        }
        if self.shared.contains_key(name.as_str()) {
            if kind == Kind::Record {
                return Ok((format!("kit.own(shared, {})", quoted(name)), kind));
            }
            return Ok((of("shared", name), kind));
        }
        if self.fields.contains_key(name.as_str()) || known::property(name).is_some() {
            if kind == Kind::Record {
                return Ok((format!("kit.own(self, {})", quoted(name)), kind));
            }
            return Ok((of("self", name), kind));
        }
        if let Some((part, kind)) = self.base_kind(name) {
            return Ok((format!("kit.beside[\"{part}.{name}\"]"), kind));
        }
        if self.functions.contains_key(name.as_str()) || known::find(name).is_some() {
            return trouble(own.line, format!("a command needs brackets: {name}()"));
        }
        self.is_free(name, own.line)?;
        if matches!(name.as_str(), "this" | "self") {
            let text = format!("`{name}` is called `me` here. Values of this thing need nothing before them");
            return trouble(own.line, text);
        }
        if matches!(name.as_str(), "other" | "message") {
            let event = if name == "other" { "touch" } else { "hear" };
            let text = format!("`{name}` is known only inside when {event} {{ }}");
            return trouble(own.line, text);
        }
        trouble(
            own.line,
            format!("there is no value `{name}`{}", self.guess(name)),
        )
    }

    pub(super) fn number(&self, own: &Expr) -> Read<String> {
        let (text, kind) = self.expr(own)?;
        match kind {
            Kind::Number | Kind::Any => Ok(text),
            _ => trouble(
                own.line,
                format!("a number is expected here, not {}", kind.called()),
            ),
        }
    }

    pub(super) fn condition(&self, own: &Expr) -> Read<String> {
        let (text, kind) = self.expr(own)?;
        match kind {
            Kind::Flag | Kind::Any | Kind::Thing => Ok(text),
            Kind::Number => trouble(
                own.line,
                "this is a number, not a question. Compare it: coins > 0",
            ),
            _ => {
                let text = format!("this is {}, not a question that is true or false", kind.called());
                trouble(own.line, text)
            }
        }
    }

    fn told(&self, said: &[Said]) -> Read<String> {
        let mut parts = Vec::new();
        for said in said {
            parts.push(match said {
                Said::Plain(text) => quoted(text),
                Said::Value(own) => {
                    let (text, kind) = self.expr(own)?;
                    if kind == Kind::Text {
                        text
                    } else {
                        format!("kit.text({text})")
                    }
                }
            });
        }
        Ok(match parts.as_slice() {
            [only] => only.clone(),
            parts => format!("({})", parts.join(" .. ")),
        })
    }

    fn joined(&self, word: &str, list: &[Expr]) -> Read<String> {
        let mut parts = Vec::new();
        for (index, own) in list.iter().enumerate() {
            let before = index.checked_sub(1).map(|_| &list[0]).and_then(is_same);
            let bare = !matches!(self.kind(own), Kind::Flag | Kind::Any | Kind::Thing);
            if let Some([what, first]) = before.filter(|_| bare)
                && let (Some(what), Some(first), Some(own_text)) = (shown(what), shown(first), shown(own))
            {
                let text = format!("{own_text} is not a question. Write: {what} in [{first}, {own_text}]");
                return trouble(own.line, text);
            }
            parts.push(self.condition(own)?);
        }
        Ok(format!("({})", parts.join(&format!(" {word} "))))
    }

    fn compared(&self, list: &[Expr], signs: &[&str]) -> Read<String> {
        let found: Vec<_> = list.iter().map(|own| self.expr(own)).collect::<Read<_>>()?;
        if signs.len() > 1 && list[1..list.len() - 1].iter().any(asks) {
            let text = "put the value in the middle into a name of its own first";
            return trouble(list[0].line, text);
        }
        let pairs = found.windows(2).zip(signs).zip(list);
        let mut parts = Vec::new();
        for ((pair, sign), own) in pairs {
            let [(one, first), (other, second)] = pair else {
                continue;
            };
            let plain = |kind: Kind| matches!(kind, Kind::Number | Kind::Text | Kind::Flag);
            let odd = plain(*first) && plain(*second) && first != second;
            let numbers = |kind: Kind| matches!(kind, Kind::Number | Kind::Any);
            parts.push(match *sign {
                "=" | "!=" if odd => {
                    let (one, other) = (first.called(), second.called());
                    return trouble(own.line, format!("{one} is never equal to {other}"));
                }
                "=" | "!=" => {
                    let quick = |kind: Kind| matches!(kind, Kind::Number | Kind::Flag | Kind::Nothing);
                    let direct = quick(*first) || quick(*second) || (plain(*first) && plain(*second));
                    let any_number = *first == Kind::Any || *second == Kind::Any;
                    match (direct && !any_number, *sign) {
                        (true, "=") => format!("{one} == {other}"),
                        (true, _) => format!("{one} ~= {other}"),
                        (false, "=") => format!("kit.same({one}, {other})"),
                        (false, _) => format!("not kit.same({one}, {other})"),
                    }
                }
                sign => {
                    if let Some(kind) = [*first, *second].into_iter().find(|kind| !numbers(*kind)) {
                        let text = format!("{sign} compares numbers, not {}", kind.called());
                        return trouble(own.line, text);
                    }
                    format!("{one} {sign} {other}")
                }
            });
        }
        Ok(format!("({})", parts.join(" and ")))
    }

    fn math(&self, sign: &str, one: &Expr, other: &Expr) -> Read<String> {
        let ((left, first), (right, second)) = (self.expr(one)?, self.expr(other)?);
        for kind in [first, second] {
            if matches!(kind, Kind::Number | Kind::Any | Kind::Vector) {
                continue;
            }
            let text = if sign == "+" && [first, second].contains(&Kind::Text) {
                "+ adds numbers. To join texts write \"coins: {coins}\"".to_owned()
            } else if matches!(kind, Kind::Thing) {
                format!("{sign} works with numbers, name a value of the thing: other.health")
            } else {
                format!("{sign} works with numbers, not {}", kind.called())
            };
            return trouble(one.line, text);
        }
        Ok(format!("({left} {sign} {right})"))
    }

    pub(super) fn beside(&self, own: &Expr) -> Option<Expr> {
        let What::Field(from, name) = &own.what else {
            return None;
        };
        let known = self.is_value(name) || known::property(name).is_some();
        (from.what == What::Me && known).then(|| Expr {
            what: What::Name(name.clone()),
            line: own.line,
        })
    }

    pub(super) fn of_neighbour(&self, from: &Expr, name: &str) -> Option<String> {
        match &from.what {
            What::Me => Some(of("kit.beside", name)),
            What::Name(part) if part.starts_with(char::is_uppercase) && !self.is_value(part) => {
                Some(format!("kit.beside[\"{part}.{name}\"]"))
            }
            _ => None,
        }
    }

    fn field(&self, from: &Expr, name: &str) -> Read<String> {
        if let Some(old) = self.of_neighbour(from, name) {
            return Ok(old);
        }
        let (text, kind) = self.expr(from)?;
        match kind {
            Kind::List | Kind::Things if name == "count" => Ok(format!("#{text}")),
            Kind::Any if name == "count" => Ok(format!("kit.count({text})")),
            Kind::Any | Kind::Thing | Kind::Record => Ok(of(&text, name)),
            Kind::Vector if matches!(name, "x" | "y" | "z" | "w") => Ok(of(&text, name)),
            Kind::List | Kind::Things => trouble(
                from.line,
                format!("a list has no `{name}`, it has count, add, remove"),
            ),
            _ => trouble(from.line, format!("{} has no `{name}`", kind.called())),
        }
    }

    pub(super) fn expr(&self, own: &Expr) -> Read<Found> {
        if let Some(own) = self.beside(own) {
            return self.name_of(&own);
        }
        let kind = self.kind(own);
        let text = match &own.what {
            What::Nothing => "nil".into(),
            What::Me => "kit.me()".into(),
            What::Flag(flag) => flag.to_string(),
            What::Number(number) => number.clone(),
            What::Text(said) => self.told(said)?,
            What::Name(_) => return self.name_of(own),
            What::List(items) => {
                let items: Vec<_> = items.iter().map(|item| self.expr(item)).collect::<Read<_>>()?;
                let items = items.into_iter().map(|(text, kind)| match kind {
                    Kind::Record | Kind::Any => format!("kit.held({text})"),
                    _ => text,
                });
                let items: Vec<_> = items.collect();
                format!("{{ {} }}", items.join(", "))
            }
            What::Record(fields) => {
                let mut all = Vec::new();
                for (name, own) in fields {
                    let (text, _) = self.expr(own)?;
                    all.push(format!("[{}] = {text}", quoted(name)));
                }
                format!("kit.record({{ {} }})", all.join(", "))
            }
            What::Item(list, place) => {
                let (from, kind) = self.expr(list)?;
                if !matches!(kind, Kind::List | Kind::Things | Kind::Any) {
                    return trouble(
                        own.line,
                        format!("[ ] takes an item of a list, not of {}", kind.called()),
                    );
                }
                format!("kit.item({from}, {})", self.number(place)?)
            }
            What::Field(from, name) => self.field(from, name)?,
            What::Call(name, given) => self.call(own.line, name, given, false)?,
            What::Method(from, name, given) => self.method(from, name, given)?,
            What::Math(sign, one, other) => self.math(sign, one, other)?,
            What::Compare(list, signs) => self.compared(list, signs)?,
            What::In(item, list) => {
                let ((item, _), (list, kind)) = (self.expr(item)?, self.expr(list)?);
                if !matches!(kind, Kind::List | Kind::Things | Kind::Any) {
                    return trouble(
                        own.line,
                        format!("in looks into a list, not into {}", kind.called()),
                    );
                }
                format!("kit.has({list}, {item})")
            }
            What::Where(list, test) => self.chosen(list, test)?,
            What::Joined(word, list) => self.joined(word, list)?,
            What::Not(inner) => format!("(not {})", self.condition(inner)?),
            What::Minus(inner) => {
                let (text, kind) = self.expr(inner)?;
                if !matches!(kind, Kind::Number | Kind::Any | Kind::Vector) {
                    return trouble(own.line, format!("- works with numbers, not {}", kind.called()));
                }
                format!("(-{text})")
            }
            What::PerSecond(inner) => self.per_second(own.line, inner)?,
            What::Group(inner) => return self.expr(inner),
        };
        Ok((text, kind))
    }

    fn per_second(&self, line: usize, inner: &Expr) -> Read<String> {
        if self.scope.place == Place::Event && self.scope.turns == 0 {
            let text = "this happens only once here, so `per second` adds almost nothing. \
                        Use it inside every step { } or a loop that waits";
            return trouble(line, text);
        }
        let (text, kind) = self.expr(inner)?;
        if !matches!(kind, Kind::Number | Kind::Any | Kind::Vector) {
            return trouble(line, format!("per second needs a number, not {}", kind.called()));
        }
        Ok(format!("({text} * self.delta)"))
    }
}

fn asks(own: &Expr) -> bool {
    match &own.what {
        What::Call(..) | What::Method(..) => true,
        What::Math(_, one, other) => asks(one) || asks(other),
        What::Minus(inner) | What::Group(inner) | What::PerSecond(inner) => asks(inner),
        _ => false,
    }
}

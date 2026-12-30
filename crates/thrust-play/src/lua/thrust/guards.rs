use super::super::print::quoted;
use super::super::tree::Read;
use super::known::Kind;
use super::speak::{Speaker, local};
use super::syntax::{Expr, Own, Page, Said, Value, What};
use super::words::trouble;
use std::collections::{BTreeMap, BTreeSet};

const ANSWER: &str = "result";

#[derive(Clone, Debug, PartialEq)]
pub struct Promise {
    pub test: Expr,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sure {
    Number(f64),
    Text(String),
    Flag(bool),
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    pub name: String,
    pub inputs: Vec<String>,
    pub promise: Promise,
}

pub type Range = [f64; 2];
type Known<'k> = BTreeMap<&'k str, Sure>;

pub fn sure(own: &Expr, known: &Known) -> Option<Sure> {
    let number = |own: &Expr| match sure(own, known)? {
        Sure::Number(number) => Some(number),
        _ => None,
    };
    let flag = |own: &Expr| match sure(own, known) {
        Some(Sure::Flag(flag)) => Some(flag),
        _ => None,
    };
    Some(match &own.what {
        What::Number(text) => Sure::Number(text.parse().ok()?),
        What::Flag(flag) => Sure::Flag(*flag),
        What::Nothing => Sure::Nothing,
        What::Text(said) => match said.as_slice() {
            [] => Sure::Text(String::new()),
            [Said::Plain(text)] => Sure::Text(text.clone()),
            _ => return None,
        },
        What::Name(name) => known.get(name.as_str())?.clone(),
        What::Minus(inner) => Sure::Number(-number(inner)?),
        What::Group(inner) => sure(inner, known)?,
        What::Not(inner) => Sure::Flag(!flag(inner)?),
        What::Math(sign, one, other) => {
            let (one, other) = (number(one)?, number(other)?);
            Sure::Number(match *sign {
                "+" => one + other,
                "-" => one - other,
                "*" => one * other,
                "/" if other != 0.0 => one / other,
                _ => return None,
            })
        }
        What::Compare(list, signs) => {
            let mut open = false;
            for (pair, sign) in list.windows(2).zip(signs) {
                match compared(&pair[0], &pair[1], sign, known) {
                    Some(false) => return Some(Sure::Flag(false)),
                    Some(true) => {}
                    None => open = true,
                }
            }
            return (!open).then_some(Sure::Flag(true));
        }
        What::In(one, list) => {
            let (one, What::List(items)) = (sure(one, known)?, &list.what) else {
                return None;
            };
            let items: Vec<_> = items
                .iter()
                .map(|item| sure(item, known))
                .collect::<Option<_>>()?;
            Sure::Flag(items.contains(&one))
        }
        What::Joined(word, list) => {
            let stops = *word == "or";
            let all: Vec<_> = list.iter().map(flag).collect();
            if all.contains(&Some(stops)) {
                return Some(Sure::Flag(stops));
            }
            return all.iter().all(Option::is_some).then_some(Sure::Flag(!stops));
        }
        _ => return None,
    })
}

fn compared(one: &Expr, other: &Expr, sign: &str, known: &Known) -> Option<bool> {
    let (one, other) = (sure(one, known)?, sure(other, known)?);
    let both = match (&one, &other) {
        (Sure::Number(one), Sure::Number(other)) => Some((*one, *other)),
        _ => None,
    };
    Some(match sign {
        "=" => one == other,
        "!=" => one != other,
        "<" => both?.0 < both?.1,
        ">" => both?.0 > both?.1,
        "<=" => both?.0 <= both?.1,
        ">=" => both?.0 >= both?.1,
        _ => return None,
    })
}

pub(super) fn sure_all(given: &[&Expr]) -> Vec<Option<Sure>> {
    given.iter().map(|own| sure(own, &Known::new())).collect()
}

pub fn broken(need: &Need, given: &[Option<Sure>]) -> Option<String> {
    let names = need.inputs.iter().map(String::as_str);
    let known = names
        .zip(given)
        .filter_map(|(name, own)| Some((name, own.clone()?)));
    let is_broken = sure(&need.promise.test, &known.collect()) == Some(Sure::Flag(false));
    is_broken.then(|| format!("`{}` needs {}", need.name, need.promise.words))
}

fn names(own: &Expr, out: &mut BTreeSet<String>) {
    match &own.what {
        What::Name(name) => {
            out.insert(name.clone());
        }
        What::List(list) | What::Compare(list, _) | What::Joined(_, list) => {
            list.iter().for_each(|own| names(own, out));
        }
        What::Item(one, other)
        | What::Math(_, one, other)
        | What::In(one, other)
        | What::Where(one, other) => {
            names(one, out);
            names(other, out);
        }
        What::Field(inner, _)
        | What::Not(inner)
        | What::Minus(inner)
        | What::PerSecond(inner)
        | What::Group(inner) => names(inner, out),
        What::Call(name, _) if super::known::OF_FACTS.contains_key(name.as_str()) => {}
        What::Call(_, given) => given.iter().for_each(|own| names(&own.value, out)),
        What::Method(from, _, given) => {
            names(from, out);
            given.iter().for_each(|own| names(&own.value, out));
        }
        _ => {}
    }
}

pub(super) fn needs(page: &Page) -> Vec<Need> {
    let own = |own: &Own| {
        Some(Need {
            name: own.name.clone(),
            inputs: own.inputs.clone(),
            promise: own.needs.clone()?,
        })
    };
    page.functions
        .iter()
        .filter(|own| own.shared)
        .filter_map(own)
        .collect()
}

pub(super) fn range(own: &Value) -> Read<Option<Range>> {
    let Some(limits) = &own.range else {
        return Ok(None);
    };
    let number = |own: &Expr| match sure(own, &Known::new()) {
        Some(Sure::Number(number)) => Ok(number),
        _ => trouble(own.line, "the limits are numbers: health = 10 in 0 to 100"),
    };
    let (low, high) = (number(&limits[0])?, number(&limits[1])?);
    if low >= high {
        return trouble(own.line, "the first limit has to be the smaller one: in 0 to 100");
    }
    let start = own.start.as_ref();
    if let Some(start) = start {
        fits(&own.name, [low, high], number(start)?, own.line)?;
    }
    Ok(Some([low, high]))
}

fn fits(name: &str, [low, high]: Range, value: f64, line: usize) -> Read<()> {
    if (low..=high).contains(&value) {
        return Ok(());
    }
    trouble(
        line,
        format!("`{name}` goes from {low} to {high}, not to {value}"),
    )
}

impl Speaker<'_> {
    fn guard(&mut self, promise: &Promise, head: &str, from: u8) -> Read<String> {
        let test = self.condition(&promise.test)?;
        let mut seen = BTreeSet::new();
        names(&promise.test, &mut seen);
        let mut text = format!(
            "kit.guard({}, {from}, function() return {test} end",
            quoted(&format!("{head} {}", promise.words))
        );
        for name in seen.iter().filter(|name| !name.starts_with(char::is_uppercase)) {
            let line = promise.test.line;
            let own = Expr {
                what: What::Name(name.clone()),
                line,
            };
            text.push_str(&format!(", {}, {}", quoted(name), self.expr(&own)?.0));
        }
        text.push(')');
        Ok(text)
    }

    pub(super) fn needed(&mut self, own: &Own) -> Read<String> {
        let Some(promise) = &own.needs else {
            return Ok(String::new());
        };
        let text = self.guard(promise, &format!("`{}` needs", own.name), 1)?;
        Ok(if self.guards { text } else { String::new() })
    }

    pub(super) fn promised(&mut self, own: &Own) -> Read<Option<String>> {
        let Some(promise) = &own.gives else {
            return Ok(None);
        };
        let line = promise.test.line;
        let old = self.scope.locals.insert(ANSWER.to_owned(), (Kind::Any, line));
        let text = self.guard(promise, &format!("`{}` promised", own.name), 0);
        match old {
            Some(old) => self.scope.locals.insert(ANSWER.to_owned(), old),
            None => self.scope.locals.remove(ANSWER),
        };
        let text = text?;
        Ok(self.guards.then_some(text))
    }

    pub(super) fn answered(&self, value: &str, waits: bool) -> Option<String> {
        let promise = self.scope.promise.as_ref()?;
        let answer = local(ANSWER);
        let end = if waits {
            format!("kit.give({answer}) do return end")
        } else {
            format!("do return {answer} end")
        };
        Some(format!("do local {answer} = {value} {promise} {end} end"))
    }

    pub(super) fn bounded(&self, target: &Expr, value: Option<&Expr>, text: String) -> Read<String> {
        let What::Name(name) = &target.what else {
            return Ok(text);
        };
        let Some(range) = self
            .ranges
            .get(name.as_str())
            .filter(|_| !self.scope.locals.contains_key(name))
        else {
            return Ok(text);
        };
        if let Some(Sure::Number(number)) = value.and_then(|own| sure(own, &Known::new())) {
            fits(name, *range, number, target.line)?;
        }
        if !self.guards {
            return Ok(text);
        }
        let now = self.name_of(target)?.0;
        let [low, high] = range;
        Ok(format!(
            "{text} kit.within({}, {now}, {low}, {high})",
            quoted(name)
        ))
    }

    pub(super) fn bounds(&self) -> String {
        if !self.guards {
            return String::new();
        }
        let own = self.ranges.iter();
        own.map(|(name, [low, high])| format!(" kit.bound({}, {low}, {high})", quoted(name)))
            .collect()
    }
}

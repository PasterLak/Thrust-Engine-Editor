use super::machine::Machine;
use std::collections::BTreeSet;
use std::ops::Range;
use thrust_rules::{Relation, Value};

const PATIENCE: u32 = 3;
const MOST: usize = 8;
const OWN: &str = "law_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Law {
    pub line: usize,
    pub words: String,
    name: String,
}

pub struct Watch {
    law: Law,
    relation: Relation,
    seen: Vec<(Vec<Value>, u32)>,
}

struct Found {
    at: Range<usize>,
    never: bool,
    clean: String,
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn turned(quoted: Option<char>, sign: char) -> Option<char> {
    match quoted {
        None => Some(sign),
        Some(open) if open == sign => None,
        open => open,
    }
}

fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut quoted, mut note) = (None, false);
    for letter in text.chars() {
        match letter {
            '\n' => (quoted, note) = (None, false),
            '\'' | '"' if !note => quoted = turned(quoted, letter),
            '%' if quoted.is_none() => note = true,
            _ => {}
        }
        let bare = !note || letter == '\n';
        if bare {
            out.push(letter);
        } else {
            out.extend(std::iter::repeat_n(' ', letter.len_utf8()));
        }
    }
    out
}

fn ends(text: &str) -> impl Iterator<Item = usize> {
    let mut quoted = None;
    text.char_indices().filter_map(move |(at, letter)| {
        if matches!(letter, '\'' | '"') {
            quoted = turned(quoted, letter);
        }
        let next = text[at + letter.len_utf8()..].chars().next();
        let stops = letter == '.' && quoted.is_none() && next.is_none_or(|next| !next.is_ascii_digit());
        stops.then_some(at + 1)
    })
}

fn found(bare: &str) -> Vec<Found> {
    let mut from = 0;
    let mut all = Vec::new();
    for end in ends(bare) {
        let own = &bare[from..end];
        let start = from + own.len() - own.trim_start().len();
        from = end;
        let word = bare[start..end].split(|letter| !is_word(letter)).next();
        let Some(word) = word.filter(|word| matches!(*word, "never" | "always")) else {
            continue;
        };
        let rest = start + word.len()..end - 1;
        let next = bare[rest.clone()].trim_start();
        if !next.starts_with(|letter: char| is_word(letter) || letter == '\'') {
            continue;
        }
        all.push(Found {
            at: start..end,
            never: word == "never",
            clean: bare[rest].to_owned(),
        });
    }
    all
}

fn open_places(text: &str) -> Vec<&str> {
    let mut seen = BTreeSet::new();
    let words = text
        .split('\'')
        .step_by(2)
        .flat_map(|part| part.split(|letter| !is_word(letter)));
    words
        .filter(|word| word.starts_with(char::is_uppercase) && seen.insert(*word))
        .collect()
}

fn arrow(text: &str) -> Option<usize> {
    let mut quoted = false;
    let mut signs = text.char_indices();
    signs.find_map(|(at, letter)| {
        quoted ^= letter == '\'';
        (!quoted && text[at..].starts_with(":-")).then_some(at)
    })
}

fn written(own: &Found, name: &str) -> String {
    let head = |text: &str| match open_places(text).as_slice() {
        [] => format!("{name}(broken)"),
        open => format!("{name}({})", open.join(", ")),
    };
    let body = own.clean.trim_end();
    if own.never {
        return format!("{} :-{body}.", head(body));
    }
    match arrow(body) {
        Some(at) => {
            let (then, given) = (&body[..at], &body[at + 2..]);
            format!("{} :-{given}, not {}.", head(given), then.trim())
        }
        None => format!("{name}(broken) :- not {name}_kept(yes). {name}_kept(yes) :-{body}."),
    }
}

fn rewritten(text: &str, mut write: impl FnMut(&Found, usize) -> String) -> String {
    let bare = clean(text);
    let (mut out, mut from) = (String::with_capacity(text.len()), 0);
    for own in found(&bare) {
        out.push_str(&text[from..own.at.start]);
        let line = text[..own.at.start].matches('\n').count() + 1;
        let new = write(&own, line);
        let missing = text[own.at.clone()].matches('\n').count() - new.matches('\n').count();
        out.push_str(&new);
        out.extend(std::iter::repeat_n('\n', missing));
        from = own.at.end;
    }
    out.push_str(&text[from..]);
    out
}

pub fn without(text: &str) -> String {
    rewritten(text, |_, _| String::new())
}

pub fn with(text: &str) -> (String, Vec<Law>) {
    let mut laws = Vec::new();
    let text = rewritten(text, |own, line| {
        let name = format!("{OWN}{line}_{}", laws.len());
        let word = if own.never { "never" } else { "always" };
        let told: Vec<_> = own.clean.split_whitespace().collect();
        let new = written(own, &name);
        let words = format!("{word} {}", told.join(" "));
        laws.push(Law { line, words, name });
        new
    });
    (text, laws)
}

impl Machine {
    pub(super) fn swear(&mut self, laws: Vec<Law>) {
        for law in laws {
            let width =
                (1..=super::machine::WIDEST).find_map(|width| self.rules.relation(&law.name, width).ok());
            if let Some(relation) = width {
                self.laws.push(Watch {
                    law,
                    relation,
                    seen: Vec::new(),
                });
            }
        }
    }

    pub(super) fn broken(&mut self) -> Vec<(usize, String)> {
        let mut told = Vec::new();
        for own in &mut self.laws {
            let mut rows = self.rules.rows(own.relation).take(MOST).peekable();
            if rows.peek().is_none() {
                own.seen.clear();
                continue;
            }
            let rows: Vec<_> = rows.map(<[Value]>::to_vec).collect();
            own.seen.retain(|(row, _)| rows.contains(row));
            for row in rows {
                let known = own.seen.iter().position(|(known, _)| *known == row);
                let place = known.unwrap_or_else(|| {
                    own.seen.push((row, 0));
                    own.seen.len() - 1
                });
                let (row, steps) = &mut own.seen[place];
                *steps = steps.saturating_add(1);
                if *steps != PATIENCE {
                    continue;
                }
                let reason = self.rules.explain(own.relation, row);
                let facts = reason.map(|reason| reason.because).unwrap_or_default();
                let facts: Vec<_> = facts.iter().map(|own| own.fact.as_str()).collect();
                let facts: Vec<_> = facts.into_iter().filter(|fact| !fact.contains(OWN)).collect();
                let mut text = format!("this law is broken: {}", own.law.words);
                if !facts.is_empty() {
                    text.push_str(&format!(", because {}", facts.join(", ")));
                }
                told.push((own.law.line, text));
            }
        }
        told
    }
}

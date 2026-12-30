use crate::desk::ink::{Ink, Piece, paint_bare};
use crate::tongue::Tongue;
use std::collections::{BTreeSet, HashMap};
use thrust_play::minds::{DEEDS, QUESTIONS, own_deeds};
use thrust_play_build::script::thrust::known::{self, Wants};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash, Default)]
pub enum Kind {
    Shared,
    Value,
    #[default]
    Path,
    Field,
    Fact,
    Message,
    Thing,
    Scene,
    Mind,
    Deed,
    Built,
    Engine,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Met {
    pub from: usize,
    pub to: usize,
    pub kind: Kind,
    pub name: String,
    pub of: String,
    pub makes: bool,
    pub gives: Option<String>,
    pub sure: bool,
}

pub type Mets = Vec<(u32, Met)>;

pub(super) struct Token<'l> {
    pub from: usize,
    pub to: usize,
    pub text: &'l str,
    pub quoted: bool,
}

fn begins_word(text: &str) -> bool {
    text.starts_with(|letter: char| letter.is_alphabetic() || letter == '_')
}

impl<'l> Token<'l> {
    pub fn is_word(&self) -> bool {
        !self.quoted && begins_word(self.text)
    }

    pub fn literal(&self) -> Option<&'l str> {
        let sign = self.text.chars().next().filter(|_| self.quoted)?;
        let inner = self.text.strip_prefix(sign)?.strip_suffix(sign)?;
        matches!(sign, '"' | '\'').then_some(inner)
    }

    pub fn met(&self, kind: Kind, name: &str) -> Met {
        let edge = usize::from(self.quoted);
        Met {
            from: self.from + edge,
            to: self.to - edge,
            kind,
            name: name.to_owned(),
            ..Met::default()
        }
    }
}

pub(super) fn tokens<'l>(line: &'l str, pieces: &[Piece], dotted: bool) -> Vec<Token<'l>> {
    let mut found: Vec<Token> = Vec::new();
    for (from, to, ink) in pieces.iter().copied().filter(|(.., ink)| *ink != Ink::Note) {
        let text = &line[from..to];
        let quoted = ink == Ink::Words;
        if dotted && !quoted && begins_word(text) && found.len() > 1 {
            let [.., word, dot] = &found[..] else { continue };
            if dot.text == "." && dot.to == from && word.is_word() && word.to == dot.from {
                found.pop();
                if let Some(word) = found.last_mut() {
                    (word.to, word.text) = (to, &line[word.from..to]);
                }
                continue;
            }
        }
        found.push(Token {
            from,
            to,
            text,
            quoted,
        });
    }
    found
}

#[derive(Default)]
pub(super) struct Calls(Vec<(String, usize)>);

impl Calls {
    pub fn step(&mut self, all: &[Token], at: usize, keys: &[&str]) {
        match all[at].text {
            _ if all[at].quoted => {}
            "(" => {
                let before = at.checked_sub(1).and_then(|at| all.get(at));
                let name = before.filter(|own| own.is_word() && !keys.contains(&own.text));
                self.0.push((name.map_or("", |own| own.text).to_owned(), 0));
            }
            "[" => self.0.push((String::new(), 0)),
            ")" | "]" => drop(self.0.pop()),
            "," => {
                if let Some((_, place)) = self.0.last_mut() {
                    *place += 1;
                }
            }
            _ => {}
        }
    }

    pub fn top(&self) -> Option<(&str, usize)> {
        self.0.last().map(|(name, place)| (name.as_str(), *place))
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

fn after<'l>(all: &[Token<'l>], at: usize) -> &'l str {
    all.get(at + 1)
        .filter(|own| !own.quoted)
        .map_or("", |own| own.text)
}

fn before<'l>(all: &[Token<'l>], at: usize) -> &'l str {
    let own = at.checked_sub(1).and_then(|at| all.get(at));
    own.filter(|own| !own.quoted).map_or("", |own| own.text)
}

fn role(call: Option<(&str, usize)>, deeds: &BTreeSet<String>) -> Option<(Kind, bool, bool)> {
    let Some((name, place)) = call else {
        return Some((Kind::Path, false, true));
    };
    Some(match (name, place) {
        ("near" | "distance" | "touches" | "sees" | "count" | "walk_to" | "follow", 0) => {
            (Kind::Thing, false, false)
        }
        ("heard" | "send", 0) => (Kind::Message, name == "send", false),
        ("act" | "act_once" | "play_sound" | "know" | "forget" | "change_fact", _) => return None,
        ("say", 0) => (Kind::Path, false, false),
        _ if deeds.contains(name) => (Kind::Path, false, false),
        _ if name.is_empty() || is_built(name) => (Kind::Path, false, true),
        _ => (Kind::Thing, false, false),
    })
}

fn is_built(name: &str) -> bool {
    QUESTIONS.contains(&name) || DEEDS.iter().any(|(own, _)| *own == name)
}

fn mind(text: &str, lines: &[&str], inks: &[Vec<Piece>]) -> Mets {
    let keys = Tongue::Minds.keys();
    let wanted = own_deeds(&[text]).pop().flatten();
    let whole = wanted.is_some();
    let deeds: BTreeSet<_> = wanted.into_iter().flatten().map(|own| own.deed).collect();
    let (mut found, mut calls) = (Mets::new(), Calls::default());
    for (index, (line, pieces)) in lines.iter().zip(inks).enumerate() {
        let all = tokens(line, pieces, true);
        for (at, own) in all.iter().enumerate() {
            calls.step(&all, at, keys);
            let made = if before(&all, at) == "use" && own.is_word() && after(&all, at) != "(" {
                calls.clear();
                own.met(Kind::Mind, own.text)
            } else if own.text == "use" && after(&all, at) != "(" {
                continue;
            } else if before(&all, at) == "mind" && own.is_word() {
                calls.clear();
                let mut made = own.met(Kind::Mind, own.text);
                made.makes = true;
                made
            } else if let Some(text) = own.literal() {
                match role(calls.top(), &deeds) {
                    Some((kind @ (Kind::Thing | Kind::Message), makes, _)) => Met {
                        makes,
                        ..own.met(kind, text)
                    },
                    _ => continue,
                }
            } else if !own.is_word() || keys.contains(&own.text) || own.text == "me" {
                continue;
            } else if deeds.contains(own.text) && calls.top().is_none() {
                own.met(Kind::Deed, own.text)
            } else if own.text == "time" || after(&all, at) == "(" && is_built(own.text) {
                own.met(Kind::Built, own.text)
            } else if after(&all, at) == "(" {
                let makes = matches!(calls.top(), Some(("know" | "change_fact", _)));
                Met {
                    makes,
                    ..own.met(Kind::Fact, own.text)
                }
            } else if let Some((kind, makes, sure)) = role(calls.top(), &deeds) {
                Met {
                    makes,
                    sure: sure && whole,
                    ..own.met(kind, own.text)
                }
            } else {
                continue;
            };
            found.push((index as u32 + 1, made));
        }
    }
    found
}

pub fn formula(text: &str) -> Vec<Met> {
    let found = mind("", &[text], &paint_bare([text].into_iter(), Tongue::Minds));
    found.into_iter().map(|(_, met)| met).collect()
}

const FACTS: [&str; 10] = [
    "known",
    "know",
    "forget",
    "change_fact",
    "is_true",
    "find_fact",
    "find_facts",
    "nearest_fact",
    "count_facts",
    "why",
];

pub(super) fn is_fact(name: &str) -> bool {
    FACTS.contains(&name)
}

pub(super) fn tells(name: &str) -> bool {
    matches!(name, "know" | "change_fact")
}

pub(super) fn in_text(own: &Token, text: &str, call: &str, place: usize) -> Option<Met> {
    let (kind, makes) = match (call, place) {
        ("send", 0) => (Kind::Message, true),
        ("hear" | "heard", 0) => (Kind::Message, false),
        ("get" | "set" | "is_on", 0) => (Kind::Path, false),
        ("go_to_scene" | "load_scene", 0) => (Kind::Scene, false),
        ("think", 0) => (Kind::Mind, false),
        ("is_doing", 0) => (Kind::Deed, false),
        ("touch" | "apart", 0) => (Kind::Thing, false),
        _ => {
            let command = known::find(call)?;
            let wants = command.inputs.get(place)?.wants;
            (wants == Wants::Who).then_some((Kind::Thing, false))?
        }
    };
    let text = if kind == Kind::Scene {
        thrust_play::name_of_scene(text)
    } else {
        text
    };
    (!text.is_empty()).then(|| Met {
        makes,
        ..own.met(kind, text)
    })
}

pub(super) fn opens(all: &[Token], at: usize) -> Option<Met> {
    let call = before(all, at);
    let sends = call == "send";
    if all[at].text != "(" || !(sends || matches!(call, "hear" | "heard")) {
        return None;
    }
    let next = all.get(at + 1)?;
    let whole = next.literal().is_some() && matches!(after(all, at + 1), ")" | "," | "");
    (!whole).then(|| Met {
        makes: sends,
        ..next.met(Kind::Message, "")
    })
}

fn held<'l>(all: &[Token<'l>], at: usize) -> Option<&'l str> {
    let [thing, open, name, close] = all.get(at..at + 4)? else {
        return None;
    };
    let calls = matches!(thing.text, "thing" | "nearest" | "all") && open.text == "(" && close.text == ")";
    name.literal().filter(|_| calls)
}

fn thrust(part: &str, lines: &[&str], inks: &[Vec<Piece>]) -> Mets {
    let keys = Tongue::Thrust.keys();
    let all: Vec<_> = lines
        .iter()
        .zip(inks)
        .map(|(line, pieces)| tokens(line, pieces, false))
        .collect();
    let mut shared = BTreeSet::new();
    let mut hands: HashMap<&str, &str> = HashMap::new();
    for own in &all {
        if let [first, name, rest @ ..] = &own[..]
            && first.text == "shared"
        {
            let open = rest.first().filter(|next| name.text == "open" && next.is_word());
            shared.insert(open.unwrap_or(name).text);
        }
        for at in 1..own.len() {
            if matches!(own[at].text, "=" | "in")
                && let Some(name) = held(own, at + 1)
            {
                hands.insert(own[at - 1].text, name);
            }
        }
    }
    let (mut found, mut depth) = (Mets::new(), 0_i32);
    for (index, own) in all.iter().enumerate() {
        let mut calls = Calls::default();
        let rest = |at: usize| {
            let from = own.get(at + 1)?.to;
            let to = own.last()?.to;
            Some(lines[index][from..to].trim().to_owned())
        };
        for (at, token) in own.iter().enumerate() {
            calls.step(own, at, keys);
            depth += match token.text {
                "{" | "[" if !token.quoted => 1,
                "}" | "]" if !token.quoted => -1,
                _ => 0,
            };
            let (next, last) = (after(own, at), before(own, at));
            let made = if let Some(open) = opens(own, at) {
                open
            } else if let Some((text, (call, place))) = token.literal().zip(calls.top()) {
                let Some(met) = in_text(token, text, call, place) else {
                    continue;
                };
                met
            } else if !token.is_word() {
                continue;
            } else if last == "when" && token.text == "hear" && next != "(" {
                token.met(Kind::Message, "")
            } else if at == 1
                && last == "shared"
                && token.text == "open"
                && own.get(2).is_some_and(Token::is_word)
            {
                continue;
            } else if at == 1 && last == "shared" || at == 2 && last == "open" && own[0].text == "shared" {
                Met {
                    makes: next == "=",
                    gives: (next == "=").then(|| rest(at)).flatten(),
                    sure: true,
                    ..token.met(Kind::Shared, token.text)
                }
            } else if at == 1 && last == "function" {
                Met {
                    makes: true,
                    ..token.met(Kind::Deed, token.text)
                }
            } else if keys.contains(&token.text) && last != "." {
                continue;
            } else if next == "(" {
                let Some((call, _)) = calls.top().filter(|(call, _)| is_fact(call)) else {
                    continue;
                };
                Met {
                    makes: tells(call),
                    ..token.met(Kind::Fact, token.text)
                }
            } else if last == "." {
                if known::property(token.text).is_some() || token.text == "count" {
                    continue;
                }
                let direct = at.checked_sub(5).and_then(|at| held(own, at));
                let holder = at.checked_sub(2).map_or("", |at| own[at].text);
                let of = direct.or_else(|| hands.get(holder).copied());
                Met {
                    of: of.unwrap_or_default().to_owned(),
                    ..token.met(Kind::Field, token.text)
                }
            } else if shared.contains(token.text) && next != ":" {
                token.met(Kind::Shared, token.text)
            } else if depth == 0 && next == "=" && (at == 0 || at == 1 && matches!(last, "given" | "private"))
            {
                Met {
                    of: part.to_owned(),
                    makes: true,
                    ..token.met(Kind::Value, token.text)
                }
            } else {
                continue;
            };
            found.push((index as u32 + 1, made));
        }
    }
    found
}

pub fn read(file: &str, text: &str) -> Mets {
    let tongue = Tongue::of(std::path::Path::new(file));
    let name = file.rsplit('/').next().unwrap_or_default();
    let stem = name.split('.').next().unwrap_or_default();
    let part = thrust_play_build::blocks::part_name(stem);
    let lines: Vec<_> = text.lines().collect();
    let inks = || paint_bare(lines.iter().copied(), tongue);
    match tongue {
        Tongue::Minds => mind(text, &lines, &inks()),
        Tongue::Thrust => thrust(&part, &lines, &inks()),
        Tongue::Lua => super::tables::lua(&part, &lines, &inks()),
        Tongue::Rules => super::tables::rules(&lines, &inks()),
        Tongue::Blocks => super::tables::blocks(&part, text),
        _ => Mets::new(),
    }
}

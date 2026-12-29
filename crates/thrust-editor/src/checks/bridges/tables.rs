use super::read::{Calls, Kind, Met, Mets, Token, in_text, is_fact, opens, tells, tokens};
use crate::checks::deeds::made;
use crate::desk::ink::{Ink, Piece, rules as ink};
use crate::tongue::Tongue;
use serde_json::Value;
use thrust_play_build::blocks::field;

fn value_after(line: &str, all: &[Token], at: usize) -> Option<String> {
    let from = all.get(at + 1)?.to;
    let mut depth = 0;
    let mut to = line.len();
    for own in all.iter().skip(at + 2).filter(|own| !own.quoted) {
        match own.text {
            "{" | "(" => depth += 1,
            "}" | ")" if depth > 0 => depth -= 1,
            "," | "}" if depth == 0 => {
                to = own.from;
                break;
            }
            _ => {}
        }
    }
    Some(line[from..to].trim().to_owned())
}

fn in_fact(own: &Token, text: &str, call: &str) -> Option<Met> {
    let makes = tells(call);
    if !text.contains('(') {
        let made = own.met(Kind::Fact, text);
        return (!text.is_empty()).then_some(Met { makes, ..made });
    }
    let (from, to, _) = ink::paint(text).into_iter().find(|(.., ink)| *ink == Ink::Rule)?;
    let start = own.from + 1;
    Some(Met {
        from: start + from,
        to: start + to,
        kind: Kind::Fact,
        name: text[from..to].to_owned(),
        makes,
        ..Met::default()
    })
}

pub fn lua(part: &str, lines: &[&str], inks: &[Vec<Piece>]) -> Mets {
    let keys = Tongue::Lua.keys();
    let mut found = Mets::new();
    let mut table: Option<(Kind, u32)> = None;
    for (index, (line, pieces)) in lines.iter().zip(inks).enumerate() {
        let all = tokens(line, pieces, false);
        let mut calls = Calls::default();
        let mut event = "";
        let text = |at: Option<usize>| at.and_then(|at| all.get(at)).map_or("", |own| own.text);
        let own_name = made(line);
        for (at, own) in all.iter().enumerate() {
            calls.step(&all, at, keys);
            let (last, next) = (text(at.checked_sub(1)), text(Some(at + 1)));
            let mut put = |met: Met| found.push((index as u32 + 1, met));
            if let Some((kind, depth)) = &mut table {
                match own.text {
                    "{" => *depth += 1,
                    "}" => *depth = depth.saturating_sub(1),
                    _ if *depth == 1 && own.is_word() && next == "=" => {
                        let gives = (*kind == Kind::Shared).then(|| value_after(line, &all, at));
                        put(Met {
                            of: if *kind == Kind::Value { part } else { "" }.to_owned(),
                            makes: true,
                            gives: gives.flatten(),
                            ..own.met(*kind, own.text)
                        });
                    }
                    _ => {}
                }
                if own.text == "}" && *depth == 0 {
                    table = None;
                }
                continue;
            }
            if let Some(open) = opens(&all, at) {
                put(open);
            } else if let Some((text, (call, place))) = own.literal().zip(calls.top()) {
                if call == "when" {
                    if place == 0 {
                        event = text;
                    } else if let Some(met) = in_text(own, text, event, place - 1) {
                        put(met);
                    }
                } else if is_fact(call) && place == 0 {
                    in_fact(own, text, call).into_iter().for_each(put);
                } else {
                    in_text(own, text, call, place).into_iter().for_each(put);
                }
            } else if !own.is_word() {
            } else if matches!(own.text, "shared" | "part") && matches!(next, "{" | "(") {
                let kind = if own.text == "part" {
                    Kind::Value
                } else {
                    Kind::Shared
                };
                table = Some((kind, 0));
            } else if last == "." && text(at.checked_sub(2)) == "shared" {
                put(own.met(Kind::Shared, own.text));
            } else if own_name == Some(own.text) {
                put(Met {
                    makes: true,
                    ..own.met(Kind::Deed, own.text)
                });
                if own.text == "message" {
                    put(own.met(Kind::Message, ""));
                }
            }
        }
    }
    found
}

pub fn rules(lines: &[&str], inks: &[Vec<Piece>]) -> Mets {
    let (mut found, mut calls, mut head) = (Mets::new(), Calls::default(), true);
    for (index, (line, pieces)) in lines.iter().zip(inks).enumerate() {
        let all = tokens(line, pieces, false);
        for (at, own) in all.iter().enumerate() {
            calls.step(&all, at, &["not"]);
            let small = own.text.starts_with(char::is_lowercase);
            let called = all.get(at + 1).is_some_and(|next| next.text == "(");
            let heard = matches!(calls.top(), Some(("heard", 0)));
            let made = match own.text {
                _ if own.quoted => {
                    let kind = if heard { Kind::Message } else { Kind::Thing };
                    own.met(kind, own.literal().unwrap_or_default())
                }
                ":-" => {
                    head = false;
                    continue;
                }
                "." => {
                    (head, calls) = (true, Calls::default());
                    continue;
                }
                "not" => continue,
                "never" | "always" if head && !called => {
                    head = false;
                    continue;
                }
                _ if called && small => Met {
                    makes: head,
                    ..own.met(Kind::Fact, own.text)
                },
                _ if !own.is_word() => continue,
                _ if heard => own.met(Kind::Message, if small { own.text } else { "" }),
                _ if small => own.met(Kind::Thing, own.text),
                _ => continue,
            };
            found.push((index as u32 + 1, made));
        }
    }
    found
}

fn walk(value: &Value, found: &mut Vec<Met>) {
    match value {
        Value::Array(list) => list.iter().for_each(|own| walk(own, found)),
        Value::Object(all) => {
            let kind = match all.get("is").and_then(Value::as_str) {
                Some("send") => Some((Kind::Message, true)),
                Some("when_hear" | "heard") => Some((Kind::Message, false)),
                Some("scene" | "load_scene_with") => Some((Kind::Scene, false)),
                _ => None,
            };
            if let Some((kind, makes)) = kind {
                let first = all.get("slots").and_then(|slots| slots.get(0));
                let name = first.and_then(Value::as_str).unwrap_or_default();
                found.push(Met {
                    kind,
                    makes,
                    name: name.to_owned(),
                    ..Met::default()
                });
            }
            all.values().for_each(|own| walk(own, found));
        }
        _ => {}
    }
}

fn begun(variable: &Value) -> String {
    let start = variable.get("start").and_then(Value::as_str).unwrap_or_default();
    match variable.get("kind").and_then(Value::as_str) {
        Some("number") => start.to_owned(),
        Some("yes or no") => (matches!(start, "yes" | "true")).to_string(),
        Some("text") => format!("{start:?}"),
        _ => "list".to_owned(),
    }
}

pub fn blocks(part: &str, text: &str) -> Mets {
    let Ok(whole) = serde_json::from_str::<Value>(text) else {
        return Mets::new();
    };
    let mut found = Vec::new();
    for variable in whole
        .get("variables")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = variable.get("name").and_then(Value::as_str).unwrap_or_default();
        let shared = variable.get("shared").and_then(Value::as_bool) == Some(true);
        found.push(Met {
            kind: if shared { Kind::Shared } else { Kind::Value },
            of: if shared { "" } else { part }.to_owned(),
            name: field(name),
            makes: true,
            gives: shared.then(|| begun(variable)),
            ..Met::default()
        });
    }
    walk(&whole, &mut found);
    let place = |met: &Met| {
        let word = format!("\"{}\"", met.name);
        let line = text.lines().position(|line| line.contains(&word));
        line.map_or(1, |line| line as u32 + 1)
    };
    found.into_iter().map(|met| (place(&met), met)).collect()
}

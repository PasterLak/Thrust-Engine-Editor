use super::{Ink, Piece, is_word, rules};
use crate::checks::deeds::made;
use crate::tongue::Tongue;
use std::collections::BTreeSet;
use thrust_play::minds::{DEEDS, QUESTIONS};

pub type Names = BTreeSet<String>;

const FACTS: [&str; 20] = [
    "known",
    "know",
    "forget",
    "change_fact",
    "is_true",
    "find_fact",
    "nearest_fact",
    "find_facts",
    "count_facts",
    "why",
    "Know",
    "Forget",
    "ChangeFact",
    "CountFacts",
    "IsTrue",
    "FindFacts",
    "FindFact",
    "NearestFact",
    "Known",
    "Why",
];
const THOUGHTS: [&str; 14] = [
    "think",
    "doing",
    "is_doing",
    "deed_word",
    "deed_done",
    "deed_failed",
    "Think",
    "Doing",
    "IsDoing",
    "DeedWords",
    "DeedWord",
    "end_deed",
    "DeedDone",
    "DeedFailed",
];

pub fn recolor(pieces: &mut Vec<Piece>, from: usize, to: usize, ink: Ink) {
    let mut out = Vec::with_capacity(pieces.len() + 2);
    for (start, end, old) in pieces.drain(..) {
        let (left, right) = (start.max(from), end.min(to));
        if left >= right {
            out.push((start, end, old));
            continue;
        }
        let parts = [(start, left, old), (left, right, ink), (right, end, old)];
        out.extend(parts.into_iter().filter(|(start, end, _)| start < end));
    }
    *pieces = out;
}

fn closed(line: &str, pieces: &[Piece], from: usize) -> usize {
    let mut depth = 0;
    for (index, (start, end, ink)) in pieces.iter().enumerate().skip(from) {
        match &line[*start..*end] {
            "(" if *ink == Ink::Plain => depth += 1,
            ")" if *ink == Ink::Plain => depth -= 1,
            _ => continue,
        }
        if depth == 0 {
            return index;
        }
    }
    pieces.len()
}

fn fact(line: &str, [from, to]: [usize; 2], out: &mut Vec<Piece>) {
    let text = &line[from..to];
    let sign = text.chars().next().unwrap_or(' ');
    if text.len() < 2 || !text.ends_with(sign) || !matches!(sign, '"' | '\'') {
        out.push((from, to, Ink::Words));
        return;
    }
    out.push((from, from + 1, Ink::Words));
    let inner = rules::paint(&text[1..text.len() - 1]).into_iter();
    out.extend(inner.map(|(start, end, ink)| {
        let ink = if ink == Ink::Plain { Ink::Words } else { ink };
        (from + 1 + start, from + 1 + end, ink)
    }));
    out.push((to - 1, to, Ink::Words));
}

fn is_asked(tongue: Tongue, line: &str, at: usize) -> bool {
    let before = line[..at].chars().next_back();
    match tongue {
        Tongue::Thrust => !before.is_some_and(is_word),
        Tongue::Lua => before == Some(':'),
        _ => before == Some('.'),
    }
}

fn script(line: &str, pieces: Vec<Piece>, tongue: Tongue, deeds: &Names) -> Vec<Piece> {
    let own = made(line).filter(|name| deeds.contains(*name));
    let mut out = Vec::with_capacity(pieces.len());
    let mut at = 0;
    while let Some((from, to, ink)) = pieces.get(at).copied() {
        let word = &line[from..to];
        let calls = ink != Ink::Words && ink != Ink::Note && line[to..].trim_start().starts_with('(');
        let asked = calls && is_asked(tongue, line, from);
        if own == Some(word) && ink != Ink::Note {
            out.push((from, to, Ink::Mind));
        } else if asked && THOUGHTS.contains(&word) {
            out.push((from, to, Ink::Mind));
            let end = closed(line, &pieces, at + 1);
            for (from, to, ink) in &pieces[at + 1..end] {
                let ink = if *ink == Ink::Words { Ink::Mind } else { *ink };
                out.push((*from, *to, ink));
            }
            at = end;
            continue;
        } else if asked && FACTS.contains(&word) {
            out.push((from, to, Ink::Rule));
            let end = closed(line, &pieces, at + 1);
            for (from, to, ink) in &pieces[at + 1..end] {
                match ink {
                    Ink::Words => fact(line, [*from, *to], &mut out),
                    Ink::Call if tongue == Tongue::Thrust => out.push((*from, *to, Ink::Rule)),
                    ink => out.push((*from, *to, *ink)),
                }
            }
            at = end;
            continue;
        } else {
            out.push((from, to, ink));
        }
        at += 1;
    }
    out
}

fn mind(line: &str, pieces: Vec<Piece>, deeds: &Names) -> Vec<Piece> {
    let known = |word: &str| QUESTIONS.contains(&word) || DEEDS.iter().any(|(name, _)| *name == word);
    let ink_of = |from: usize, to: usize, ink: Ink| {
        let word = &line[from..to];
        match ink {
            Ink::Plain | Ink::Call if deeds.contains(word) => Ink::Mind,
            Ink::Call if matches!(word, "know" | "forget" | "change_fact") => Ink::Rule,
            Ink::Call if !known(word) && !deeds.is_empty() => Ink::Rule,
            ink => ink,
        }
    };
    pieces
        .into_iter()
        .map(|(from, to, ink)| (from, to, ink_of(from, to, ink)))
        .collect()
}

pub fn tint(line: &str, pieces: Vec<Piece>, tongue: Tongue, deeds: &Names) -> Vec<Piece> {
    match tongue {
        Tongue::Minds => mind(line, pieces, deeds),
        Tongue::Thrust | Tongue::Lua | Tongue::Rust | Tongue::Sharp => script(line, pieces, tongue, deeds),
        _ => pieces,
    }
}

#[cfg(test)]
mod tests {
    use super::super::paint_known;
    use super::*;

    fn inks(line: &str, tongue: Tongue) -> Vec<(&str, Ink)> {
        let deeds = ["chase".to_owned(), "eat".to_owned()].into();
        let painted = paint_known(std::iter::once(line), tongue, &deeds).remove(0);
        let mut last = 0;
        for (from, to, _) in &painted {
            assert!(
                *from >= last && line[last..*from].trim().is_empty(),
                "{line} {painted:?}"
            );
            last = *to;
        }
        painted
            .into_iter()
            .map(|(from, to, ink)| (&line[from..to], ink))
            .collect()
    }

    fn has(line: &str, tongue: Tongue, wanted: &[(&str, Ink)]) {
        let found = inks(line, tongue);
        for own in wanted {
            assert!(found.contains(own), "{own:?} {found:?}");
        }
    }

    #[test]
    fn what_comes_from_rules_and_minds_has_its_own_ink() {
        let (rule, mind) = (Ink::Rule, Ink::Mind);
        has(
            "if known(can_open(me, red_door)) { say(\"known\") }",
            Tongue::Thrust,
            &[
                ("known", rule),
                ("can_open", rule),
                ("say", Ink::Call),
                ("\"known\"", Ink::Words),
            ],
        );
        has(
            "if self:is_true(\"can_open(me, Door)\") then self:say('why') end",
            Tongue::Lua,
            &[
                ("is_true", rule),
                ("can_open", rule),
                ("Door", Ink::Kind),
                ("'why'", Ink::Words),
            ],
        );
        has(
            "if (game.IsTrue(\"near(é, X)\") && game.IsDoing(self, \"flee\")) Know(1);",
            Tongue::Sharp,
            &[
                ("IsTrue", rule),
                ("near", rule),
                ("IsDoing", mind),
                ("\"flee\"", mind),
                ("Know", Ink::Kind),
            ],
        );
        has("function chase() {", Tongue::Thrust, &[("chase", mind)]);
        has(
            "function Guard:chase(delta)",
            Tongue::Lua,
            &[("chase", mind), ("Guard", Ink::Kind)],
        );
        has("function rest() {", Tongue::Thrust, &[("rest", Ink::Call)]);
        has(
            "when attacks(me, _) and near(player, 6) { chase eat(tea) say(\"é\") know(angry(me)) }",
            Tongue::Minds,
            &[
                ("attacks", rule),
                ("near", Ink::Call),
                ("chase", mind),
                ("eat", mind),
                ("say", Ink::Call),
                ("angry", rule),
            ],
        );
        has("know(\"open", Tongue::Thrust, &[("know", rule)]);
    }
}

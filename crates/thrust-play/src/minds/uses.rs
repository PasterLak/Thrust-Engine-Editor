use crate::rules::Wrong;
use std::borrow::Cow;
use thrust_core::QuickMap;

const MOST: usize = 100_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Piece {
    from: usize,
    to: usize,
    line: usize,
}

struct Body {
    file: usize,
    from: usize,
    to: usize,
}

type Bodies<'t> = QuickMap<&'t str, Body>;

fn pieces(text: &str) -> Vec<Piece> {
    let (mut at, mut line, mut all) = (0, 1, Vec::new());
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        let word = |sign: char| sign.is_alphanumeric() || sign == '_' || sign == '.';
        let end = |found: Option<usize>| found.unwrap_or(rest.len());
        let length = if first == '#' || rest.starts_with("//") {
            at += end(rest.find('\n'));
            continue;
        } else if first == '"' {
            end(rest[1..].find(['"', '\n']).map(|found| found + 2)).min(rest.len())
        } else if word(first) {
            end(rest.find(|sign| !word(sign)))
        } else {
            first.len_utf8()
        };
        if !first.is_whitespace() {
            let to = at + length;
            all.push(Piece { from: at, to, line });
        }
        line += usize::from(first == '\n');
        at += length;
    }
    all
}

fn said<'t>(text: &'t str, all: &[Piece], at: usize) -> &'t str {
    all.get(at).map_or("", |own| &text[own.from..own.to])
}

fn uses<'t>(text: &'t str, all: &[Piece]) -> Vec<(Piece, &'t str)> {
    let is_name = |word: &str| word.starts_with(|sign: char| sign.is_alphabetic() || sign == '_');
    let marked = |at: &usize| said(text, all, *at) == "use" && is_name(said(text, all, at + 1));
    let found = (0..all.len()).filter(marked);
    found
        .map(|at| {
            let (from, line) = (all[at].from, all[at].line);
            let to = all[at + 1].to;
            (Piece { from, to, line }, said(text, all, at + 1))
        })
        .collect()
}

fn bodies<'t>(texts: &[&'t str]) -> Bodies<'t> {
    let mut found = Bodies::default();
    for (file, text) in texts.iter().enumerate() {
        let all = pieces(text);
        let (mut at, mut depth) = (0, 0_usize);
        while at < all.len() {
            match said(text, &all, at) {
                "{" => depth += 1,
                "}" => depth = depth.saturating_sub(1),
                "mind" if depth == 0 && said(text, &all, at + 2) == "{" => {
                    let (name, open) = (said(text, &all, at + 1), all[at + 2]);
                    let (mut last, mut deep) = (at + 3, 1);
                    while last < all.len() {
                        match said(text, &all, last) {
                            "{" => deep += 1,
                            "}" => deep -= 1,
                            _ => {}
                        }
                        if deep == 0 {
                            break;
                        }
                        last += 1;
                    }
                    let to = all.get(last).map_or(text.len(), |own| own.from);
                    let from = open.to;
                    if !found.contains_key(name) {
                        found.insert(name, Body { file, from, to });
                    }
                    at = last;
                }
                _ => {}
            }
            at += 1;
        }
    }
    found
}

fn on_one_line(text: &str, whole: &mut String) {
    for own in pieces(text) {
        whole.push(' ');
        whole.push_str(&text[own.from..own.to]);
    }
}

struct Weaver<'t> {
    texts: &'t [&'t str],
    known: Bodies<'t>,
}

impl<'t> Weaver<'t> {
    fn body(&self, name: &str, above: &mut Vec<&'t str>, room: &mut usize) -> Result<String, String> {
        let Some((name, own)) = self.known.get_key_value(name) else {
            return Err(format!("there is no mind {name} to use"));
        };
        if above.contains(name) {
            return Err(format!("the mind {name} uses itself"));
        }
        above.push(name);
        let text = &self.texts[own.file][own.from..own.to];
        let mut whole = String::new();
        let mut last = 0;
        for (place, other) in uses(text, &pieces(text)) {
            on_one_line(&text[last..place.from], &mut whole);
            whole.push_str(&self.body(other, above, room)?);
            last = place.to;
        }
        on_one_line(&text[last..], &mut whole);
        above.pop();
        *room = room
            .checked_sub(whole.len())
            .ok_or("too many minds use each other")?;
        Ok(whole)
    }
}

pub fn woven<'t>(texts: &'t [&'t str]) -> Result<Vec<Cow<'t, str>>, Wrong> {
    if !texts.iter().any(|text| text.contains("use")) {
        return Ok(texts.iter().map(|text| Cow::Borrowed(*text)).collect());
    }
    let weaver = Weaver {
        texts,
        known: bodies(texts),
    };
    let one = |(file, text): (usize, &&'t str)| {
        let (mut whole, mut last) = (String::new(), 0);
        let around = |place: &Piece| {
            let mut all = weaver.known.iter();
            let own = all.find(|(_, own)| own.file == file && own.from <= place.from && place.to <= own.to);
            own.map(|(name, _)| *name)
        };
        for (place, name) in uses(text, &pieces(text)) {
            let mut above: Vec<_> = around(&place).into_iter().collect();
            let body = weaver.body(name, &mut above, &mut { MOST });
            let line = place.line as u32;
            let body = body.map_err(|text| Wrong { file, line, text })?;
            whole.push_str(&text[last..place.from]);
            whole.push_str(&body);
            last = place.to;
        }
        if last == 0 {
            return Ok(Cow::Borrowed(*text));
        }
        whole.push_str(&text[last..]);
        Ok(Cow::Owned(whole))
    };
    texts.iter().enumerate().map(one).collect()
}

pub fn used(text: &str) -> Vec<(&str, usize)> {
    let found = uses(text, &pieces(text)).into_iter();
    found.map(|(place, name)| (name, place.line)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANIMAL: &str = "mind animal { // all\n when hungry(me) { eat(\"a use b\") }\n sleep }";

    #[test]
    fn a_used_mind_stands_in_the_place_of_the_word_and_lines_stay() {
        let own = "mind fox {\n  # use nothing\n  when danger(me, _) { flee }\n  use animal\n}\nmind b { }";
        let texts = [own, ANIMAL];
        let all = woven(&texts).unwrap();
        assert_eq!(all[0].lines().count(), own.lines().count());
        assert!(
            all[0].contains("when hungry ( me ) { eat ( \"a use b\" ) } sleep"),
            "{}",
            all[0]
        );
        assert_eq!(all[1], ANIMAL);
        assert!(thrust_minds::read(&all[0]).unwrap().len() == 2);
        assert_eq!(used(own), [("animal", 4)]);
    }

    #[test]
    fn circles_and_unknown_minds_are_told() {
        let told = |texts: &[&str]| {
            let wrong = woven(texts).unwrap_err();
            (wrong.file, wrong.line, wrong.text)
        };
        let circle = told(&["mind a {\n use b }", "mind b { use c }", "mind c { use a }"]);
        assert_eq!(circle, (0, 2, "the mind a uses itself".into()));
        let lost = told(&["mind a { }", "mind b {\n\n use wolf }"]);
        assert_eq!(lost, (1, 3, "there is no mind wolf to use".into()));
    }

    #[test]
    fn minds_that_double_themselves_stop_at_a_limit() {
        let mut texts = vec!["mind m0 { walk_to(\"a far place\") }".to_owned()];
        for at in 1..40 {
            texts.push(format!("mind m{at} {{ use m{} use m{} }}", at - 1, at - 1));
        }
        let texts: Vec<_> = texts.iter().map(String::as_str).collect();
        assert!(woven(&texts).is_err());
    }
}

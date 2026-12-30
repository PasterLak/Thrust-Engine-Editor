use super::{Ink, Piece, is_word};
use std::collections::BTreeSet;
use thrust_play_build::script::thrust::known;

struct Painter<'a> {
    keys: &'a [&'a str],
    kept: BTreeSet<&'a str>,
}

pub fn kept<'a>(lines: impl Iterator<Item = &'a str>) -> BTreeSet<&'a str> {
    let mut depth = 0_i32;
    let mut found = BTreeSet::new();
    for line in lines {
        if depth == 0 {
            let own = line.trim_start();
            let own = own
                .strip_prefix("shared ")
                .or(own.strip_prefix("given "))
                .or(own.strip_prefix("private "))
                .map_or(own, str::trim_start);
            let own = own
                .strip_prefix("open ")
                .filter(|rest| rest.trim_start().starts_with(is_word))
                .map_or(own, str::trim_start);
            let end = own.find(|letter| !is_word(letter)).unwrap_or(own.len());
            let rest = own[end..].trim_start();
            let is_shared = line.trim_start().starts_with("shared ");
            if end > 0 && (is_shared || rest.starts_with('=')) {
                found.insert(&own[..end]);
            }
        }
        let code = line.split("//").next().unwrap_or_default();
        depth += code.matches(['{', '[']).count() as i32 - code.matches(['}', ']']).count() as i32;
    }
    found
}

fn number(rest: &str) -> usize {
    let mut before = ' ';
    for (index, letter) in rest.char_indices() {
        let next = rest[index + letter.len_utf8()..].chars().next();
        let point = letter == '.' && before != '.' && next.is_some_and(|next| next.is_ascii_digit());
        if !(is_word(letter) || point) {
            return index;
        }
        before = letter;
    }
    rest.len()
}

fn text_end(line: &str, from: usize) -> usize {
    let (mut skip, mut depth) = (false, 0_u32);
    for (index, letter) in line[from..].char_indices() {
        match letter {
            _ if skip => skip = false,
            '\\' => skip = true,
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '"' if depth == 0 => return from + index + 1,
            _ => {}
        }
    }
    line.len()
}

impl Painter<'_> {
    fn words(&self, line: &str, at: usize, end: usize, out: &mut Vec<Piece>) {
        let (mut start, mut code, mut depth, mut skip) = (at, at, 0_u32, false);
        for (index, letter) in line[at..end].char_indices() {
            let place = at + index;
            match letter {
                _ if skip => skip = false,
                '\\' => skip = true,
                '{' => {
                    if depth == 0 {
                        out.push((start, place + 1, Ink::Words));
                        (code, start) = (place + 1, place + 1);
                    }
                    depth += 1;
                }
                '}' if depth > 0 => {
                    depth -= 1;
                    if depth == 0 {
                        self.code(line, code, place, out);
                        start = place;
                    }
                }
                _ => {}
            }
        }
        out.push((start, end, Ink::Words));
    }

    fn word(&self, word: &str, before: &str, after: &str) -> Ink {
        let field = before.ends_with('.');
        let promise = !matches!(word, "needs" | "gives") || before.contains("function ");
        let event = before.trim_end().ends_with("when") && known::EVENTS.contains(&word);
        if event || self.keys.contains(&word) && promise && !field && !after.starts_with(':') {
            Ink::Key
        } else if after.starts_with('(') {
            Ink::Call
        } else if !field && (self.kept.contains(word) || known::property(word).is_some())
            || field && known::property(word).is_some()
        {
            Ink::Kind
        } else {
            Ink::Plain
        }
    }

    fn code(&self, line: &str, from: usize, to: usize, out: &mut Vec<Piece>) {
        let mut at = from;
        while let Some(first) = line[at..to].chars().next() {
            let rest = &line[at..to];
            let (end, ink) = if rest.starts_with("//") {
                (to, Ink::Note)
            } else if first == '"' {
                let end = text_end(&line[..to], at + 1);
                self.words(line, at, end, out);
                at = end;
                continue;
            } else if first.is_ascii_digit() {
                (at + number(rest), Ink::Number)
            } else if is_word(first) {
                let end = rest.find(|letter| !is_word(letter)).unwrap_or(rest.len());
                let ink = self.word(&rest[..end], &line[from..at], rest[end..].trim_start());
                (at + end, ink)
            } else {
                (at + first.len_utf8(), Ink::Plain)
            };
            if ink != Ink::Plain || !first.is_whitespace() {
                out.push((at, end, ink));
            }
            at = end;
        }
    }
}

pub fn paint_all<'a>(lines: impl Iterator<Item = &'a str>, keys: &'a [&'a str]) -> Vec<Vec<Piece>> {
    let lines: Vec<_> = lines.collect();
    let kept = kept(lines.iter().copied());
    let painter = Painter { keys, kept };
    let paint = |line: &&str| {
        let mut out = Vec::new();
        painter.code(line, 0, line.len(), &mut out);
        out
    };
    lines.iter().map(paint).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_that_stay_look_different_from_those_of_an_event() {
        let text = "speed = 5\nshared coins\nwhen touch(\"Robot\") {\n    word = speed + 1.5 // \u{e9}\n    say(\"a {coins} b\")\n    other.x = every\n}";
        let painted = paint_all(text.lines(), crate::tongue::Tongue::Thrust.keys());
        let inks = |line: usize| -> Vec<(&str, Ink)> {
            let own = text.lines().nth(line).unwrap();
            let pieces = painted[line].iter().filter(|piece| piece.2 != Ink::Plain);
            pieces.map(|(from, to, ink)| (&own[*from..*to], *ink)).collect()
        };
        assert_eq!(inks(0), [("speed", Ink::Kind), ("5", Ink::Number)]);
        assert_eq!(inks(1), [("shared", Ink::Key), ("coins", Ink::Kind)]);
        assert_eq!(
            inks(2),
            [("when", Ink::Key), ("touch", Ink::Key), ("\"Robot\"", Ink::Words)]
        );
        assert_eq!(
            inks(3),
            [
                ("speed", Ink::Kind),
                ("1.5", Ink::Number),
                ("// \u{e9}", Ink::Note)
            ]
        );
        let said = [
            ("say", Ink::Call),
            ("\"a {", Ink::Words),
            ("coins", Ink::Kind),
            ("} b\"", Ink::Words),
        ];
        assert_eq!(inks(4), said);
        assert_eq!(
            inks(5),
            [("other", Ink::Key), ("x", Ink::Kind), ("every", Ink::Key)]
        );
    }
}

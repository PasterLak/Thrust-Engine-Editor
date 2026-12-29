pub mod links;
mod lua;
pub mod rules;
mod told;

use super::text::is_word;
use crate::tongue::Tongue;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    Plain,
    Key,
    Kind,
    Call,
    Number,
    Words,
    Note,
    Mark,
    Rule,
    Mind,
    Shared,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Inside {
    #[default]
    Code,
    Words,
    Note(u32),
}

pub type Piece = (usize, usize, Ink);

fn words_end(line: &str, from: usize) -> Option<usize> {
    let mut skip = false;
    for (index, letter) in line[from..].char_indices() {
        if skip {
            skip = false;
        } else if letter == '\\' {
            skip = true;
        } else if letter == '"' {
            return Some(from + index + 1);
        }
    }
    None
}

fn note_end(line: &str, from: usize, mut depth: u32) -> (usize, u32) {
    let bytes = line.as_bytes();
    let mut index = from;
    while index + 1 < bytes.len() {
        match &bytes[index..index + 2] {
            b"/*" => (depth, index) = (depth + 1, index + 2),
            b"*/" => (depth, index) = (depth - 1, index + 2),
            _ => index += 1,
        }
        if depth == 0 {
            return (index, 0);
        }
    }
    (line.len(), depth)
}

fn quoted(rest: &str) -> Option<usize> {
    let mut letters = rest.char_indices().skip(1);
    let (_, first) = letters.next()?;
    if first == '\\' {
        return rest[2..].find('\'').map(|end| end + 3);
    }
    let (index, last) = letters.next()?;
    (last == '\'').then_some(index + 1)
}

fn paint(line: &str, inside: &mut Inside, keys: &[&str]) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut at = 0;
    match *inside {
        Inside::Code => {}
        Inside::Words => match words_end(line, 0) {
            Some(end) => {
                pieces.push((0, end, Ink::Words));
                (at, *inside) = (end, Inside::Code);
            }
            None => return vec![(0, line.len(), Ink::Words)],
        },
        Inside::Note(depth) => {
            let (end, depth) = note_end(line, 0, depth);
            pieces.push((0, end, Ink::Note));
            at = end;
            *inside = if depth == 0 {
                Inside::Code
            } else {
                Inside::Note(depth)
            };
        }
    }
    while let Some(first) = line[at..].chars().next() {
        let rest = &line[at..];
        let (end, ink) = if rest.starts_with("//") {
            (line.len(), Ink::Note)
        } else if rest.starts_with("/*") {
            let (end, depth) = note_end(line, at + 2, 1);
            if depth > 0 {
                *inside = Inside::Note(depth);
            }
            (end, Ink::Note)
        } else if first == '"' {
            match words_end(line, at + 1) {
                Some(end) => (end, Ink::Words),
                None => {
                    *inside = Inside::Words;
                    (line.len(), Ink::Words)
                }
            }
        } else if first == '\'' {
            match quoted(rest) {
                Some(end) => (at + end, Ink::Words),
                None => {
                    let name = rest[1..]
                        .find(|letter| !is_word(letter))
                        .unwrap_or(rest.len() - 1);
                    (at + 1 + name, Ink::Mark)
                }
            }
        } else if first.is_ascii_digit() {
            let mut end = rest.len();
            let mut before = ' ';
            for (index, letter) in rest.char_indices() {
                let next = rest[index + 1..].chars().next();
                let point = letter == '.' && before != '.' && next.is_some_and(|next| next.is_ascii_digit());
                if !(is_word(letter) || point) {
                    end = index;
                    break;
                }
                before = letter;
            }
            (at + end, Ink::Number)
        } else if is_word(first) {
            let end = rest.find(|letter| !is_word(letter)).unwrap_or(rest.len());
            let word = &rest[..end];
            let after = &rest[end..];
            let ink = if keys.contains(&word) {
                Ink::Key
            } else if after.starts_with('!') && !after.starts_with("!=") {
                Ink::Mark
            } else if after.starts_with('(') && !first.is_uppercase() {
                Ink::Call
            } else if first.is_uppercase()
                || matches!(word, "f32" | "f64" | "bool" | "str" | "usize" | "u32" | "i32")
            {
                Ink::Kind
            } else {
                Ink::Plain
            };
            (at + end, ink)
        } else {
            (at + first.len_utf8(), Ink::Plain)
        };
        if ink != Ink::Plain || !first.is_whitespace() {
            pieces.push((at, end, ink));
        }
        at = end;
    }
    pieces
}

pub fn paint_known<'a>(
    lines: impl Iterator<Item = &'a str> + Clone,
    tongue: Tongue,
    deeds: &links::Names,
) -> Vec<Vec<Piece>> {
    let painted = paint_bare(lines.clone(), tongue).into_iter();
    let painted = lines.zip(painted);
    painted
        .map(|(line, pieces)| links::tint(line, pieces, tongue, deeds))
        .collect()
}

pub fn paint_all<'a>(lines: impl Iterator<Item = &'a str> + Clone, tongue: Tongue) -> Vec<Vec<Piece>> {
    paint_known(lines, tongue, &links::Names::new())
}

pub fn paint_bare<'a>(lines: impl Iterator<Item = &'a str>, tongue: Tongue) -> Vec<Vec<Piece>> {
    let keys = tongue.keys();
    if tongue == Tongue::Lua {
        let mut open = None;
        return lines.map(|line| lua::paint(line, &mut open, keys)).collect();
    }
    if tongue == Tongue::Thrust {
        return told::paint_all(lines, keys);
    }
    if tongue == Tongue::Minds {
        return lines.map(rules::paint_mind).collect();
    }
    if tongue == Tongue::Rules {
        return lines.map(rules::paint).collect();
    }
    let mut inside = Inside::Code;
    lines.map(|line| paint(line, &mut inside, keys)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inks(text: &str) -> Vec<(String, Ink)> {
        let painted = paint_all(text.lines(), Tongue::Rust);
        let lines = text.lines().zip(painted);
        lines
            .flat_map(|(line, pieces)| {
                let own = pieces.into_iter().filter(|piece| piece.2 != Ink::Plain);
                own.map(|(from, to, ink)| (line[from..to].to_owned(), ink))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn rust_words_get_their_ink() {
        let found = inks("pub fn run(a: Res<Clock>) { x.y(1.5, 0..3, 'a', \"b\\\"c\"); part!(A) } // é");
        let has = |text: &str, ink| assert!(found.contains(&(text.to_owned(), ink)), "{text} {found:?}");
        has("fn", Ink::Key);
        has("run", Ink::Call);
        has("Clock", Ink::Kind);
        has("1.5", Ink::Number);
        has("0", Ink::Number);
        has("'a'", Ink::Words);
        has("\"b\\\"c\"", Ink::Words);
        has("part", Ink::Mark);
        has("// é", Ink::Note);
    }

    #[test]
    fn long_strings_and_notes_go_over_lines() {
        let found = inks("a /* one\ntwo /* in */ \nout */ fn \"x\ny\" let 'static é");
        let texts: Vec<_> = found.iter().map(|(text, _)| text.as_str()).collect();
        let wanted = [
            "/* one",
            "two /* in */ ",
            "out */",
            "fn",
            "\"x",
            "y\"",
            "let",
            "'static",
        ];
        assert_eq!(texts, wanted);
    }
}

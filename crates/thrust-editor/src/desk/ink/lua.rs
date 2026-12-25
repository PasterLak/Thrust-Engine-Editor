use super::{Ink, Piece, is_word};

#[derive(Clone, Copy)]
pub struct Long {
    signs: usize,
    ink: Ink,
}

fn opens(rest: &str) -> Option<usize> {
    let inner = rest.strip_prefix('[')?;
    let signs = inner.len() - inner.trim_start_matches('=').len();
    inner[signs..].starts_with('[').then_some(signs)
}

fn closes(line: &str, from: usize, signs: usize) -> Option<usize> {
    let end = format!("]{}]", "=".repeat(signs));
    line[from..].find(&end).map(|found| from + found + end.len())
}

fn quoted(rest: &str, sign: char) -> usize {
    let mut skip = false;
    for (index, letter) in rest.char_indices().skip(1) {
        if skip {
            skip = false;
        } else if letter == '\\' {
            skip = true;
        } else if letter == sign {
            return index + 1;
        }
    }
    rest.len()
}

fn number(rest: &str) -> usize {
    let mut before = ' ';
    for (index, letter) in rest.char_indices() {
        let point = letter == '.' && before != '.' && !rest[index + 1..].starts_with('.');
        if !(is_word(letter) || point) {
            return index;
        }
        before = letter;
    }
    rest.len()
}

fn word_ink(word: &str, after: &str, keys: &[&str]) -> Ink {
    if keys.contains(&word) {
        Ink::Key
    } else if after.starts_with(['(', '{', '"']) {
        Ink::Call
    } else if word.starts_with(char::is_uppercase) || word == "math" || word == "string" || word == "table" {
        Ink::Kind
    } else {
        Ink::Plain
    }
}

pub fn paint(line: &str, open: &mut Option<Long>, keys: &[&str]) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut at = 0;
    if let Some(long) = *open {
        let end = closes(line, 0, long.signs);
        if end.is_some() {
            *open = None;
        }
        at = end.unwrap_or(line.len());
        pieces.push((0, at, long.ink));
    }
    while let Some(first) = line[at..].chars().next() {
        let rest = &line[at..];
        let note = rest.starts_with("--");
        let long = opens(if note { &rest[2..] } else { rest });
        let (end, ink) = if let Some(signs) = long {
            let ink = if note { Ink::Note } else { Ink::Words };
            let end = closes(line, at + usize::from(note) * 2 + signs + 2, signs);
            if end.is_none() {
                *open = Some(Long { signs, ink });
            }
            (end.unwrap_or(line.len()), ink)
        } else if note {
            (line.len(), Ink::Note)
        } else if first == '"' || first == '\'' {
            (at + quoted(rest, first), Ink::Words)
        } else if first.is_ascii_digit() {
            (at + number(rest), Ink::Number)
        } else if is_word(first) {
            let end = rest.find(|letter| !is_word(letter)).unwrap_or(rest.len());
            (at + end, word_ink(&rest[..end], rest[end..].trim_start(), keys))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lua_words_notes_and_long_texts_get_their_ink() {
        let keys = crate::tongue::Tongue::Lua.keys();
        let mut open = None;
        let mut inks = |line: &str| -> Vec<(String, Ink)> {
            let pieces = paint(line, &mut open, keys);
            let pieces = pieces.into_iter().filter(|piece| piece.2 != Ink::Plain);
            pieces
                .map(|(from, to, ink)| (line[from..to].to_owned(), ink))
                .collect()
        };
        let has = |found: &[(String, Ink)], text: &str, ink| {
            assert!(found.contains(&(text.to_owned(), ink)), "{text} {found:?}");
        };
        let found = inks("function Door:say(a) local b = 1.5 .. 'x\\'y' -- é");
        has(&found, "function", Ink::Key);
        has(&found, "Door", Ink::Kind);
        has(&found, "say", Ink::Call);
        has(&found, "1.5", Ink::Number);
        has(&found, "'x\\'y'", Ink::Words);
        has(&found, "-- é", Ink::Note);
        assert_eq!(inks("--[=[ one ]] "), [("--[=[ one ]] ".to_owned(), Ink::Note)]);
        let found = inks("two ]=] end [[a]] a[1]");
        has(&found, "two ]=]", Ink::Note);
        has(&found, "end", Ink::Key);
        has(&found, "[[a]]", Ink::Words);
        has(&found, "1", Ink::Number);
    }
}

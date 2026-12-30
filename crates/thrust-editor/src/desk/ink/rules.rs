use super::{Ink, Piece, is_word};

pub fn paint(line: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut at = 0;
    while let Some(first) = line[at..].chars().next() {
        let rest = &line[at..];
        let (end, ink) = if first == '%' {
            (line.len(), Ink::Note)
        } else if matches!(first, '\'' | '"') {
            (
                rest[1..].find(first).map_or(line.len(), |end| at + end + 2),
                Ink::Words,
            )
        } else if rest.starts_with(":-") {
            (at + 2, Ink::Key)
        } else if is_word(first) {
            let end = rest.find(|letter| !is_word(letter)).unwrap_or(rest.len());
            let law = matches!(&rest[..end], "never" | "always") && !rest[end..].starts_with(['(', ',', ')']);
            let ink = if law || &rest[..end] == "not" {
                Ink::Key
            } else if first.is_ascii_digit() {
                Ink::Number
            } else if first == '_' || first.is_uppercase() {
                Ink::Kind
            } else if rest[end..].trim_start().starts_with('(') {
                Ink::Rule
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

const MIND: [&str; 15] = [
    "mind", "use", "when", "until", "choose", "want", "repeat", "wait", "if", "else", "and", "or", "not",
    "true", "false",
];

pub fn paint_mind(line: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut at = 0;
    while let Some(first) = line[at..].chars().next() {
        let rest = &line[at..];
        let (end, ink) = if first == '#' || rest.starts_with("//") {
            (line.len(), Ink::Note)
        } else if first == '"' {
            (
                rest[1..].find('"').map_or(line.len(), |end| at + end + 2),
                Ink::Words,
            )
        } else if is_word(first) {
            let end = rest.find(|letter| !is_word(letter)).unwrap_or(rest.len());
            let ink = if MIND.contains(&&rest[..end]) {
                Ink::Key
            } else if first.is_ascii_digit() {
                Ink::Number
            } else if rest[end..].trim_start().starts_with('(') {
                Ink::Call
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_get_their_ink() {
        let line = "far(X) :- not near(X, 'Old é', 12). % a note";
        let found: Vec<_> = paint(line)
            .into_iter()
            .map(|(from, to, ink)| (&line[from..to], ink))
            .collect();
        for own in [
            ("far", Ink::Rule),
            ("X", Ink::Kind),
            (":-", Ink::Key),
            ("not", Ink::Key),
            ("'Old é'", Ink::Words),
            ("12", Ink::Number),
            ("% a note", Ink::Note),
        ] {
            assert!(found.contains(&own), "{own:?} {found:?}");
        }
        let line = "when near(player, 6) { say(\"é!\") } // so";
        let found: Vec<_> = paint_mind(line)
            .into_iter()
            .map(|(from, to, ink)| (&line[from..to], ink))
            .collect();
        for own in [
            ("when", Ink::Key),
            ("near", Ink::Call),
            ("6", Ink::Number),
            ("\"é!\"", Ink::Words),
            ("// so", Ink::Note),
        ] {
            assert!(found.contains(&own), "{own:?} {found:?}");
        }
        assert_eq!(paint("a('b").last(), Some(&(2, 4, Ink::Words)));
    }
}

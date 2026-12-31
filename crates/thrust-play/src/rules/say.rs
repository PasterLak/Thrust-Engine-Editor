use thrust_core::{Error, Result};

#[derive(Clone, PartialEq, Debug)]
pub enum Term {
    Me,
    Name(String),
    Number(i64),
    Any(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Saying {
    pub relation: String,
    pub terms: Vec<Term>,
}

fn wrong(text: impl std::fmt::Display) -> Error {
    Error::new("rules.saying", text)
}

pub fn plain(name: &str) -> String {
    let mut out = String::new();
    plain_into(name, &mut out);
    out
}

pub fn plain_into(name: &str, out: &mut String) {
    out.clear();
    for letter in name.trim().chars() {
        if letter.is_alphanumeric() {
            out.extend(letter.to_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
}

pub fn is_plain(name: &str, plain: &str) -> bool {
    let (mut rest, mut line) = (plain, false);
    for letter in name.trim().chars() {
        if letter.is_alphanumeric() {
            line = false;
            for small in letter.to_lowercase() {
                match rest.strip_prefix(small) {
                    Some(after) => rest = after,
                    None => return false,
                }
            }
        } else if !std::mem::replace(&mut line, true) {
            match rest.strip_prefix('_') {
                Some(after) => rest = after,
                None => return false,
            }
        }
    }
    rest.is_empty()
}

pub fn snake(name: &str) -> String {
    let mut out = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.extend(letter.to_lowercase());
    }
    out
}

pub fn word(name: &str) -> String {
    let simple = name.starts_with(char::is_lowercase)
        && name
            .chars()
            .all(|letter| letter.is_alphanumeric() || letter == '_');
    if simple {
        name.to_owned()
    } else {
        format!("'{name}'")
    }
}

fn pieces(text: &str) -> Vec<&str> {
    let (mut found, mut start, mut inside) = (Vec::new(), 0, false);
    for (at, letter) in text.char_indices() {
        match letter {
            '\'' | '"' => inside = !inside,
            ',' if !inside => {
                found.push(&text[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    found.push(&text[start..]);
    found
}

fn term(text: &str) -> Result<Term> {
    let text = text.trim();
    if text == "me" {
        return Ok(Term::Me);
    }
    if let Some(sign) = text.chars().next().filter(|sign| matches!(sign, '\'' | '"')) {
        let name = text[1..].strip_suffix(sign).filter(|name| !name.contains(sign));
        let name = name.ok_or_else(|| wrong(format!("{text} does not end")))?;
        return Ok(Term::Name(if sign == '"' {
            super::plain(name)
        } else {
            name.to_owned()
        }));
    }
    if text.starts_with(|first: char| first.is_ascii_digit() || first == '-')
        && let Ok(number) = text.parse::<f64>()
        && number.is_finite()
    {
        return Ok(Term::Number(number.round() as i64));
    }
    if text.is_empty() {
        return Err(wrong("a name is missing between the commas"));
    }
    if text.starts_with('_') || text.starts_with(char::is_uppercase) {
        return Ok(Term::Any(text.to_owned()));
    }
    Ok(Term::Name(plain(text)))
}

impl Saying {
    pub fn read(text: &str) -> Result<Self> {
        let text = text.trim().trim_end_matches('.').trim_end();
        let shape = || wrong(format!("write it like has_key(me, red_key), not `{text}`"));
        let (relation, rest) = text.split_once('(').ok_or_else(shape)?;
        let inner = rest.strip_suffix(')').ok_or_else(shape)?;
        let relation = relation.trim();
        let good = relation.starts_with(char::is_lowercase)
            && relation
                .chars()
                .all(|letter| letter.is_alphanumeric() || letter == '_');
        if !good {
            return Err(shape());
        }
        let terms = pieces(inner).into_iter().map(term);
        Ok(Self {
            relation: relation.to_owned(),
            terms: terms.collect::<Result<_>>()?,
        })
    }

    pub fn show(&self) -> String {
        let terms = self.terms.iter().map(|term| match term {
            Term::Me => "me".to_owned(),
            Term::Name(name) => word(name),
            Term::Number(number) => number.to_string(),
            Term::Any(name) => name.clone(),
        });
        format!("{}({})", self.relation, terms.collect::<Vec<_>>().join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saying_is_read_and_shown_the_same() {
        let own = Saying::read(" can_open( me , Door, 'Old Key', 2.6 ).").unwrap();
        assert_eq!(own.show(), "can_open(me, Door, 'Old Key', 3)");
        for text in [
            "open", "open()", "open(", "Open(a)", "open(a,)", "open('a)", "(a)",
        ] {
            assert!(Saying::read(text).is_err(), "{text}");
        }
    }

    #[test]
    fn names_of_things_become_plain_words() {
        assert_eq!(
            (plain("Red  Door!"), snake("CameraArm")),
            ("red_door_".into(), "camera_arm".into())
        );
        assert_eq!(
            (word("red_door"), word("3_coins")),
            ("red_door".into(), "'3_coins'".into())
        );
    }
}

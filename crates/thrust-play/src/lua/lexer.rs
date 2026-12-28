use super::tree::{Read, Trouble};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Word,
    Number,
    Text,
    Sign,
    End,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub sort: Sort,
    pub from: usize,
    pub to: usize,
    pub line: usize,
    pub given: String,
}

const WORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in", "local",
    "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];
const SIGNS: [&str; 33] = [
    "...", "<<", ">>", "//", "==", "~=", "<=", ">=", "::", "..", "+", "-", "*", "/", "%", "^", "#", "&", "~",
    "|", "<", ">", "=", "(", ")", "{", "}", "[", "]", ";", ":", ",", ".",
];

pub fn is_word(text: &str) -> bool {
    WORDS.contains(&text)
}

pub fn is_name(text: &str) -> bool {
    let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    !text.is_empty() && text.chars().all(plain) && !text.starts_with(|letter: char| letter.is_ascii_digit())
}

fn long(rest: &str) -> Option<(usize, usize)> {
    let level = rest
        .strip_prefix('[')?
        .bytes()
        .take_while(|own| *own == b'=')
        .count();
    let start = level + 2;
    if rest.as_bytes().get(level + 1) != Some(&b'[') {
        return None;
    }
    let close = format!("]{}]", "=".repeat(level));
    let end = rest[start..].find(&close).map(|end| start + end);
    Some((start, end.unwrap_or(usize::MAX)))
}

fn number(rest: &str) -> usize {
    let hex = rest.starts_with("0x") || rest.starts_with("0X");
    let powers = if hex { ['p', 'P'] } else { ['e', 'E'] };
    let mut last = ' ';
    let own = rest.char_indices().find(|(_, letter)| {
        let fits = letter.is_ascii_alphanumeric()
            || *letter == '.'
            || (matches!(letter, '+' | '-') && powers.contains(&last));
        last = *letter;
        !fits
    });
    own.map_or(rest.len(), |(end, _)| end)
}

fn escaped(rest: &str, out: &mut Vec<u8>) -> Option<usize> {
    let letter = rest.chars().next()?;
    let plain = match letter {
        'n' | '\n' => "\n",
        't' => "\t",
        'r' => "\r",
        'a' => "\x07",
        'b' => "\x08",
        'f' => "\x0c",
        'v' => "\x0b",
        '\\' => "\\",
        '"' => "\"",
        '\'' => "'",
        'x' => {
            out.push(u8::from_str_radix(rest.get(1..3)?, 16).ok()?);
            return Some(3);
        }
        'z' => {
            let left = rest[1..].trim_start();
            return Some(rest.len() - left.len());
        }
        'u' => {
            let (code, _) = rest.strip_prefix("u{")?.split_once('}')?;
            let letter = char::from_u32(u32::from_str_radix(code, 16).ok()?)?;
            out.extend(letter.to_string().bytes());
            return Some(code.len() + 3);
        }
        '0'..='9' => {
            let end = rest.bytes().take(3).take_while(u8::is_ascii_digit).count();
            out.push(rest[..end].parse().ok()?);
            return Some(end);
        }
        _ => return None,
    };
    out.extend(plain.bytes());
    Some(letter.len_utf8())
}

fn quoted(rest: &str) -> Option<(usize, String)> {
    let end = rest.chars().next()?;
    let (mut at, mut out) = (1, Vec::new());
    loop {
        let letter = rest[at..].chars().next()?;
        at += letter.len_utf8();
        match letter {
            '\n' => return None,
            '\\' => at += escaped(&rest[at..], &mut out)?,
            letter if letter == end => break,
            letter => out.extend(letter.to_string().bytes()),
        }
    }
    Some((at, String::from_utf8_lossy(&out).into_owned()))
}

pub fn tokens(text: &str) -> Read<(Vec<Token>, Vec<Token>)> {
    let (mut all, mut notes) = (Vec::new(), Vec::new());
    let (mut at, mut line) = (0, 1);
    while let Some(letter) = text[at..].chars().next() {
        let rest = &text[at..];
        let trouble = |what: &str| Trouble {
            line,
            text: what.to_owned(),
        };
        if letter.is_whitespace() {
            line += usize::from(letter == '\n');
            at += letter.len_utf8();
            continue;
        }
        let mut given = String::new();
        let note = rest.starts_with("--");
        let body = if note { &rest[2..] } else { rest };
        let (sort, size) = if let Some((start, end)) = long(body) {
            if end == usize::MAX {
                return Err(trouble("unfinished long text"));
            }
            body[start..end].clone_into(&mut given);
            if let Some(short) = given.strip_prefix("\r\n").or(given.strip_prefix('\n')) {
                given = short.to_owned();
            }
            (Sort::Text, end + start + (rest.len() - body.len()))
        } else if note {
            let end = body.find('\n').unwrap_or(body.len());
            body[..end].trim_end().clone_into(&mut given);
            (Sort::Text, end + 2)
        } else if letter.is_alphabetic() || letter == '_' {
            let own = |letter: char| letter.is_alphanumeric() || letter == '_';
            let end = rest.find(|letter| !own(letter)).unwrap_or(rest.len());
            if !is_name(&rest[..end]) {
                return Err(trouble("names are made of English letters, digits and `_`"));
            }
            let sort = if is_word(&rest[..end]) {
                Sort::Word
            } else {
                Sort::Name
            };
            (sort, end)
        } else if letter.is_ascii_digit()
            || (letter == '.' && rest[1..].starts_with(|next: char| next.is_ascii_digit()))
        {
            (Sort::Number, number(rest))
        } else if matches!(letter, '"' | '\'') {
            let (end, own) = quoted(rest).ok_or_else(|| trouble("unfinished text"))?;
            given = own;
            (Sort::Text, end)
        } else {
            let sign = SIGNS.iter().find(|sign| rest.starts_with(**sign));
            let sign = sign.ok_or_else(|| trouble(&format!("unexpected symbol near {letter}")))?;
            (Sort::Sign, sign.len())
        };
        let token = Token {
            sort,
            from: at,
            to: at + size,
            line,
            given,
        };
        line += rest[..size].matches('\n').count();
        at += size;
        if note {
            notes.push(token);
        } else {
            all.push(token);
        }
    }
    all.push(Token {
        sort: Sort::End,
        from: text.len(),
        to: text.len(),
        line,
        given: String::new(),
    });
    Ok((all, notes))
}

use super::super::tree::{Read, Trouble};

#[derive(Clone, Debug, PartialEq)]
pub enum Sort {
    Name,
    Word,
    Number,
    Text(Vec<Piece>),
    Sign,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Plain(String),
    Code(String, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub sort: Sort,
    pub text: String,
    pub line: usize,
    pub first: bool,
}

pub const WORDS: [&str; 23] = [
    "and", "break", "down", "else", "every", "false", "for", "forever", "function", "if", "in", "me", "not",
    "nothing", "or", "per", "repeat", "return", "shared", "stop", "true", "when", "while",
];

const SIGNS: [&str; 28] = [
    "<=", ">=", "!=", "==", "~=", "&&", "||", "+=", "-=", "*=", "/=", "++", "--", "+", "-", "*", "/", "%",
    "<", ">", "=", "(", ")", "{", "}", "[", "]", ",",
];
const MORE: [&str; 6] = [":", ".", "!", ";", "'", "#"];

pub fn is_letter(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

pub fn trouble<T>(line: usize, text: impl Into<String>) -> Read<T> {
    let text = text.into();
    Err(Trouble { line, text })
}

fn code_end(rest: &str) -> Option<usize> {
    let (mut deep, mut quoted, mut skipped) = (0, false, false);
    for (at, letter) in rest.char_indices() {
        if letter == '\n' {
            return None;
        }
        if skipped {
            skipped = false;
            continue;
        }
        match letter {
            '\\' if quoted => skipped = true,
            '"' => quoted = !quoted,
            '{' if !quoted => deep += 1,
            '}' if !quoted => {
                deep -= 1;
                if deep == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

fn quoted(rest: &str, line: usize) -> Read<(usize, Vec<Piece>)> {
    let (mut at, mut plain, mut pieces) = (1, String::new(), Vec::new());
    loop {
        let Some(letter) = rest[at..].chars().next().filter(|letter| *letter != '\n') else {
            return trouble(line, "this text has no closing \"");
        };
        match letter {
            '"' => break,
            '\\' => {
                let next = rest[at + 1..].chars().next().unwrap_or(' ');
                plain.push(match next {
                    'n' => '\n',
                    't' => '\t',
                    '"' | '\\' | '{' | '}' => next,
                    _ => {
                        return trouble(
                            line,
                            format!("\\{next} is not known in a text, for \\ write \\\\"),
                        );
                    }
                });
                at += 1 + next.len_utf8();
            }
            '{' => {
                let Some(end) = code_end(&rest[at..]) else {
                    return trouble(
                        line,
                        "this { in the text has no closing }, for a plain { write \\{",
                    );
                };
                if !plain.is_empty() {
                    pieces.push(Piece::Plain(std::mem::take(&mut plain)));
                }
                pieces.push(Piece::Code(rest[at + 1..at + end].to_owned(), line));
                at += end + 1;
            }
            letter => {
                plain.push(letter);
                at += letter.len_utf8();
            }
        }
    }
    if !plain.is_empty() || pieces.is_empty() {
        pieces.push(Piece::Plain(plain));
    }
    Ok((at + 1, pieces))
}

fn number(rest: &str) -> usize {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let whole = digits(rest);
    match rest[whole..].strip_prefix('.').map(digits) {
        Some(more) if more > 0 => whole + 1 + more,
        _ => whole,
    }
}

pub fn tokens(text: &str, start: usize) -> Read<Vec<Token>> {
    let (mut at, mut line, mut first) = (0, start, true);
    let mut list = Vec::new();
    while let Some(letter) = text[at..].chars().next() {
        let rest = &text[at..];
        if letter == '\n' {
            (line, first) = (line + 1, true);
        }
        if letter.is_whitespace() {
            at += letter.len_utf8();
            continue;
        }
        if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
            continue;
        }
        let (length, sort) = if letter == '"' {
            let (length, pieces) = quoted(rest, line)?;
            (length, Sort::Text(pieces))
        } else if letter.is_ascii_digit() {
            (number(rest), Sort::Number)
        } else if is_letter(letter) {
            let length = rest.find(|letter| !is_letter(letter)).unwrap_or(rest.len());
            let sort = if WORDS.contains(&&rest[..length]) {
                Sort::Word
            } else {
                Sort::Name
            };
            (length, sort)
        } else if let Some(sign) = SIGNS.iter().chain(&MORE).find(|sign| rest.starts_with(**sign)) {
            (sign.len(), Sort::Sign)
        } else {
            return trouble(line, format!("`{letter}` has no meaning here"));
        };
        list.push(Token {
            sort,
            text: rest[..length].to_owned(),
            line,
            first,
        });
        (at, first) = (at + length, false);
    }
    list.push(Token {
        sort: Sort::End,
        text: String::new(),
        line,
        first: true,
    });
    Ok(list)
}

pub type Span = [usize; 2];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Word,
    Number,
    Quoted,
    Sign,
    Odd,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Token {
    pub sort: Sort,
    pub at: Span,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Dialect {
    #[default]
    Minds,
    Rules,
}

const MINDS: [&str; 16] = [
    "==", "!=", "<=", ">=", "=", "<", ">", "+", "-", "*", "/", "(", ")", "{", "}", ",",
];
const RULES: [&str; 11] = [":-", "<=", ">=", "!=", "(", ")", ",", ".", "<", ">", "="];
pub const COMPARES: [&str; 7] = ["==", "!=", "<=", ">=", "=", "<", ">"];

fn starts_note(rest: &str, dialect: Dialect) -> bool {
    match dialect {
        Dialect::Minds => rest.starts_with('#') || rest.starts_with("//"),
        Dialect::Rules => rest.starts_with('%'),
    }
}

pub fn tokens(text: &str, dialect: Dialect) -> (Vec<Token>, Vec<Span>) {
    let (mut at, mut found, mut notes) = (0, Vec::new(), Vec::new());
    let minds = dialect == Dialect::Minds;
    let (quote, signs) = if minds {
        ('"', &MINDS[..])
    } else {
        ('\'', &RULES[..])
    };
    let is_quote = |letter: char| letter == quote || !minds && letter == '"';
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        if first.is_whitespace() || first == '\u{feff}' {
            at += first.len_utf8();
            continue;
        }
        if starts_note(rest, dialect) {
            let end = at + rest.find('\n').unwrap_or(rest.len());
            notes.push([at, end]);
            at = end;
            continue;
        }
        let run = |from: usize, dots: bool| {
            let other = |letter: char| !(letter.is_alphanumeric() || letter == '_' || dots && letter == '.');
            rest[from..].find(other).map_or(rest.len(), |end| end + from)
        };
        let below = !minds && first == '-' && rest[1..].starts_with(|next: char| next.is_ascii_digit());
        let (sort, length) = if is_quote(first) {
            let end = rest[1..].find([first, '\n']);
            let closed = end.filter(|end| rest[1 + end..].starts_with(first));
            let open = end.map_or(rest.len(), |end| end + 1);
            (Sort::Quoted, closed.map_or(open, |end| end + 2))
        } else if first.is_ascii_digit() || below {
            (Sort::Number, run(1, minds))
        } else if first.is_alphabetic() || first == '_' {
            (Sort::Word, run(0, minds))
        } else {
            let sign = signs.iter().find(|sign| rest.starts_with(**sign));
            sign.map_or((Sort::Odd, first.len_utf8()), |sign| (Sort::Sign, sign.len()))
        };
        found.push(Token {
            sort,
            at: [at, at + length],
        });
        at += length;
    }
    (found, notes)
}

pub fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |found| found + 1)
}

pub fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |found| at + found)
}

pub struct Flat {
    pub text: String,
    map: Vec<usize>,
    ends: Vec<usize>,
}

pub fn flat(text: &str, [from, to]: Span, notes: &[Span]) -> Flat {
    let mut own = Flat {
        text: String::new(),
        map: Vec::new(),
        ends: Vec::new(),
    };
    let first = notes.partition_point(|note| note[1] <= from);
    let last = notes.partition_point(|note| note[0] < to).max(first);
    let notes = &notes[first..last];
    let mut at = from;
    let mut gap = None;
    while let Some(first) = text[at..to].chars().next() {
        if let Some(note) = notes.iter().find(|note| note[0] == at) {
            gap = gap.or(Some(at));
            at = note[1].min(to);
            continue;
        }
        let next = at + first.len_utf8();
        if first.is_whitespace() && (gap.is_some() || first != ' ') {
            gap = gap.or(Some(at));
            at = next;
            continue;
        }
        if let Some(start) = gap.take()
            && !own.text.is_empty()
        {
            if own.text.ends_with(' ') {
                own.ends.pop();
                own.ends.push(at);
            } else {
                own.push(' ', [start, at]);
            }
        }
        own.push(first, [at, next]);
        at = next;
    }
    own.map.push(to);
    own
}

impl Flat {
    fn push(&mut self, letter: char, [from, to]: Span) {
        self.text.push(letter);
        for _ in 0..letter.len_utf8() {
            self.map.push(from);
            self.ends.push(to);
        }
    }

    pub fn change(&self, next: &str) -> Option<(Span, String)> {
        let ([from, to], middle) = differ(&self.text, next)?;
        let start = self.map[from];
        let end = if from == to { start } else { self.ends[to - 1] };
        Some(([start, end], middle.to_owned()))
    }
}

pub fn differ<'n>(old: &str, new: &'n str) -> Option<(Span, &'n str)> {
    if old == new {
        return None;
    }
    let same = old.chars().zip(new.chars()).take_while(|(one, two)| one == two);
    let start: usize = same.map(|(letter, _)| letter.len_utf8()).sum();
    let ends = old[start..].chars().rev().zip(new[start..].chars().rev());
    let end = ends.take_while(|(one, two)| one == two);
    let end: usize = end.map(|(letter, _)| letter.len_utf8()).sum();
    Some(([start, old.len() - end], &new[start..new.len() - end]))
}

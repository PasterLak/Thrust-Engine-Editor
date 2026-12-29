use super::tokens::{Dialect, Sort, Span, Token, line_start, tokens};
use super::{clauses, plans};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Is {
    Mind,
    When,
    Fork,
    If,
    ElseIf,
    Else,
    Repeat,
    Choose,
    Want,
    Wait,
    Use,
    Deed,
    Rule,
    Holds,
    Fails,
    Compares,
    Broken,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Wrong {
    Key(&'static str),
    Told(String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Item {
    pub is: Is,
    pub whole: Span,
    pub words: Vec<Span>,
    pub inside: Option<Span>,
    pub kids: Vec<Item>,
    pub wrong: Option<Wrong>,
}

impl Item {
    pub fn new(is: Is, whole: Span) -> Self {
        Self {
            is,
            whole,
            words: Vec::new(),
            inside: None,
            kids: Vec::new(),
            wrong: None,
        }
    }

    pub fn faulty(mut self, key: &'static str) -> Self {
        self.wrong = self.wrong.or(Some(Wrong::Key(key)));
        self
    }

    #[cfg(test)]
    pub fn each(&self, act: &mut impl FnMut(&Self)) {
        act(self);
        self.kids.iter().for_each(|kid| kid.each(act));
    }
}

#[derive(Clone, Default, Debug)]
pub struct Sheet {
    pub text: String,
    pub dialect: Dialect,
    pub items: Vec<Item>,
    pub tokens: Vec<Token>,
    pub notes: Vec<Span>,
    lines: Vec<usize>,
}

pub type Trail = Vec<usize>;

impl Sheet {
    pub fn read(text: &str, dialect: Dialect) -> Self {
        let (tokens, notes) = tokens(text, dialect);
        let items = match dialect {
            Dialect::Minds => plans::read(text, &tokens),
            Dialect::Rules => clauses::read(text, &tokens),
        };
        Self {
            text: text.to_owned(),
            dialect,
            items,
            tokens,
            notes,
            lines: text.match_indices('\n').map(|(at, _)| at).collect(),
        }
    }

    pub fn line_of(&self, at: usize) -> usize {
        self.lines.partition_point(|end| *end < at)
    }

    pub fn at(&self, trail: &[usize]) -> Option<&Item> {
        let (first, rest) = trail.split_first()?;
        rest.iter()
            .try_fold(self.items.get(*first)?, |own, index| own.kids.get(*index))
    }

    pub fn siblings(&self, trail: &[usize]) -> &[Item] {
        match trail.split_last() {
            Some((_, [])) | None => &self.items,
            Some((_, above)) => self.at(above).map_or(&[], |own| &own.kids),
        }
    }

    pub fn said(&self, [from, to]: Span) -> &str {
        &self.text[from..to]
    }

    pub fn token_before(&self, at: usize) -> Option<&Token> {
        let count = self.tokens.partition_point(|token| token.at[1] <= at);
        self.tokens[..count].last()
    }

    pub fn note_after(&self, at: usize) -> Option<Span> {
        let next = self.notes.get(self.notes.partition_point(|note| note[0] < at))?;
        let gap = &self.text[at..next[0]];
        (!gap.contains('\n') && gap.trim().is_empty()).then_some(*next)
    }

    pub fn notes_above(&self, at: usize) -> Vec<Span> {
        let mut start = line_start(&self.text, at);
        let mut found = Vec::new();
        if !self.text[start..at].trim().is_empty() {
            return found;
        }
        let mut left = self.notes.partition_point(|note| note[1] < start);
        while start > 0 && left > 0 {
            left -= 1;
            let note = self.notes[left];
            let begun = line_start(&self.text, note[0]);
            if note[1] + 1 != start || !self.text[begun..note[0]].trim().is_empty() {
                break;
            }
            found.push(note);
            start = begun;
        }
        found.reverse();
        found
    }

    pub fn relation(&self, item: &Item) -> Option<&str> {
        let head = match item.is {
            Is::Rule | Is::Holds | Is::Fails => *item.words.first()?,
            _ => return None,
        };
        let mut own = self.tokens.iter().skip(self.first_token(head[0]));
        let first = own.next().filter(|token| token.at[1] <= head[1])?;
        let named = if item.is == Is::Fails {
            own.next().filter(|token| token.at[1] <= head[1])?
        } else {
            first
        };
        (named.sort == Sort::Word).then(|| self.said(named.at))
    }

    pub fn first_token(&self, at: usize) -> usize {
        self.tokens.partition_point(|token| token.at[0] < at)
    }

    pub fn trail_at_line(&self, line: usize) -> Option<Trail> {
        let start = |item: &Item| self.line_of(item.whole[0]);
        let mut trail = Vec::new();
        let mut items = &self.items;
        let first = |items: &[Item]| items.iter().position(|item| start(item) == line);
        let last = |items: &[Item]| items.iter().rposition(|item| start(item) < line);
        while let Some(index) = first(items).or_else(|| last(items)) {
            let own = &items[index];
            if self.line_of(own.whole[1]) < line {
                break;
            }
            trail.push(index);
            if own.is != Is::Fork && start(own) == line {
                break;
            }
            items = &own.kids;
        }
        while self.at(&trail).is_some_and(|own| own.is == Is::Fork) {
            trail.push(0);
        }
        (!trail.is_empty()).then_some(trail)
    }
}

use super::read::{Is, Item, Wrong};
use super::tokens::{COMPARES, Sort, Span, Token, line_end, line_start};

const DEEPEST: usize = 40;

struct Reader<'t> {
    text: &'t str,
    tokens: &'t [Token],
    at: usize,
}

pub fn bare(message: &str) -> &str {
    let rest = message
        .strip_prefix("line ")
        .and_then(|rest| rest.split_once(": "));
    rest.map_or(message, |(_, text)| text)
}

fn engine(text: &str) -> Option<Wrong> {
    let read = thrust_minds::read(text);
    read.err()
        .map(|error| Wrong::Told(bare(&error.message).to_owned()))
}

pub fn fault(is: Is, slot: usize, words: &str) -> Option<Wrong> {
    match is {
        Is::Mind => engine(&format!("mind {words} {{ }}")),
        Is::Broken => Some(Wrong::Key("visual.wrong.unknown")),
        Is::Deed | Is::Wait => engine(&format!("mind m {{ {words}\n }}")),
        Is::Use => engine(&format!("mind m {{ {words}\n }}")),
        Is::When if slot == 1 => engine(&format!("mind m {{ when 1 until {words}\n {{ }} }}")),
        _ => engine(&format!("mind m {{ when {words}\n {{ }} }}")),
    }
}

fn blame(text: &str, items: &mut [Item]) {
    for item in items {
        for (slot, [from, to]) in item.words.iter().enumerate() {
            if item.wrong.is_none() {
                item.wrong = fault(item.is, slot, &text[*from..*to]);
            }
        }
        blame(text, &mut item.kids);
    }
}

pub fn read(text: &str, tokens: &[Token]) -> Vec<Item> {
    let mut reader = Reader { text, tokens, at: 0 };
    let mut items = Vec::new();
    while reader.at < tokens.len() {
        items.push(reader.top());
    }
    if thrust_minds::read(text).is_err() {
        blame(text, &mut items);
    }
    items
}

impl<'t> Reader<'t> {
    fn said(&self, ahead: usize) -> &'t str {
        let token = self.tokens.get(self.at + ahead);
        token.map_or("", |token| &self.text[token.at[0]..token.at[1]])
    }

    fn is_word(&self, ahead: usize) -> bool {
        let token = self.tokens.get(self.at + ahead);
        token.is_some_and(|token| token.sort == Sort::Word)
    }

    fn begins(&self) -> bool {
        self.said(0) == "mind" && self.is_word(1) && self.said(2) == "{"
    }

    fn start(&self) -> usize {
        self.tokens
            .get(self.at)
            .map_or(self.text.len(), |token| token.at[0])
    }

    fn end(&self) -> usize {
        self.at.checked_sub(1).map_or(0, |last| self.tokens[last].at[1])
    }

    fn top(&mut self) -> Item {
        let start = self.start();
        if self.begins() {
            let name = self.tokens[self.at + 1].at;
            self.at += 2;
            let mut own = Item::new(Is::Mind, [start; 2]);
            own.words.push(name);
            self.body(&mut own, 0);
            return own;
        }
        self.at += 1;
        while self.at < self.tokens.len() && !self.begins() {
            self.at += 1;
        }
        self.broken(start)
    }

    fn broken(&self, start: usize) -> Item {
        let whole = [start, self.end()];
        let mut own = Item::new(Is::Broken, whole).faulty("visual.wrong.unknown");
        own.words.push(whole);
        own
    }

    fn body(&mut self, own: &mut Item, depth: usize) {
        if self.said(0) != "{" {
            own.whole[1] = self.end();
            own.wrong = Some(Wrong::Key("visual.wrong.brace"));
            return;
        }
        let from = self.tokens[self.at].at[1];
        self.at += 1;
        while self.at < self.tokens.len() && self.said(0) != "}" && !self.begins() {
            let item = self.item(depth + 1);
            own.kids.push(item);
        }
        if self.said(0) == "}" {
            own.inside = Some([from, self.start()]);
            self.at += 1;
        } else {
            own.inside = Some([from, self.end()]);
            own.wrong = Some(Wrong::Key("visual.wrong.open"));
        }
        own.whole[1] = self.end();
        if own.is == Is::Choose && own.kids.iter().any(|kid| kid.is != Is::Want) {
            own.wrong = own.wrong.take().or(Some(Wrong::Key("visual.wrong.want")));
        }
    }

    fn condition(&mut self, until: bool) -> Span {
        let (start, first) = (self.start(), self.at);
        while !matches!(self.said(0), "{" | "}" | "") && !(until && self.said(0) == "until") && !self.begins()
        {
            self.at += 1;
        }
        if self.at == first {
            [self.end(); 2]
        } else {
            [start, self.end()]
        }
    }

    fn skip(&mut self) -> Item {
        let start = self.start();
        let mut depth = 0;
        while self.at < self.tokens.len() {
            match self.said(0) {
                "{" => depth += 1,
                "}" if depth == 0 => break,
                "}" => depth -= 1,
                _ => {}
            }
            self.at += 1;
            if depth == 0 && line_start(self.text, self.start()) >= self.end() {
                break;
            }
        }
        self.broken(start)
    }

    fn item(&mut self, depth: usize) -> Item {
        let start = self.start();
        if depth > DEEPEST || !self.is_word(0) {
            return self.skip();
        }
        let is = match self.said(0) {
            _ if self.said(1) == "=" => Is::Deed,
            "when" => Is::When,
            "if" => Is::Fork,
            "repeat" => Is::Repeat,
            "choose" => Is::Choose,
            "want" => Is::Want,
            "wait" => Is::Wait,
            "use" if self.is_word(1) => Is::Use,
            "until" | "else" | "and" | "or" | "not" => return self.skip(),
            _ => Is::Deed,
        };
        let mut own = Item::new(is, [start; 2]);
        match is {
            Is::Fork => {
                own.kids.push(self.arm(Is::If, 1, depth));
                while self.said(0) == "else" {
                    let last = self.said(1) != "if";
                    let (is, skipped) = if last { (Is::Else, 1) } else { (Is::ElseIf, 2) };
                    own.kids.push(self.arm(is, skipped, depth));
                    if last {
                        break;
                    }
                }
                own.whole[1] = self.end();
            }
            Is::Deed => {
                self.deed();
                own.whole[1] = self.end();
                own.words.push(own.whole);
            }
            Is::Wait => {
                self.at += 1;
                self.sum();
                own.whole[1] = self.end();
                own.words.push(own.whole);
            }
            Is::Use => {
                self.at += 2;
                own.whole[1] = self.end();
                own.words.push(self.tokens[self.at - 1].at);
            }
            _ => {
                self.at += 1;
                if is != Is::Choose {
                    let words = self.condition(is == Is::When);
                    own.words.push(words);
                }
                if is == Is::When && self.said(0) == "until" {
                    self.at += 1;
                    let words = self.condition(true);
                    own.words.push(words);
                }
                self.body(&mut own, depth);
            }
        }
        own
    }

    fn arm(&mut self, is: Is, skipped: usize, depth: usize) -> Item {
        let mut own = Item::new(is, [self.start(); 2]);
        self.at += skipped;
        if is != Is::Else {
            let words = self.condition(false);
            own.words.push(words);
        }
        self.body(&mut own, depth);
        own
    }

    fn deed(&mut self) {
        let sets = self.said(1) == "=";
        self.at += 1;
        if sets {
            self.at += 1;
            return self.sum();
        }
        self.brackets();
    }

    fn brackets(&mut self) {
        if self.said(0) != "(" {
            return;
        }
        let (first, line) = (self.at, line_end(self.text, self.start()));
        let mut depth = 0;
        while !matches!(self.said(0), "{" | "}" | "") {
            depth += match self.said(0) {
                "(" => 1,
                ")" => -1,
                _ => 0,
            };
            self.at += 1;
            if depth == 0 {
                return;
            }
        }
        self.at = first;
        while !matches!(self.said(0), "{" | "}" | "") && self.start() < line {
            self.at += 1;
        }
    }

    fn sum(&mut self) {
        loop {
            while matches!(self.said(0), "not" | "-") {
                self.at += 1;
            }
            match self.tokens.get(self.at).map(|token| token.sort) {
                Some(Sort::Number | Sort::Quoted) => self.at += 1,
                Some(Sort::Word) => {
                    self.at += 1;
                    self.brackets();
                }
                Some(Sort::Sign) if self.said(0) == "(" => self.brackets(),
                _ => return,
            }
            let next = self.said(0);
            let joins = COMPARES.contains(&next) || matches!(next, "+" | "-" | "*" | "/" | "and" | "or");
            if !joins {
                return;
            }
            self.at += 1;
        }
    }
}

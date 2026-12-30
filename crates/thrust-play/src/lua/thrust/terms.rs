use super::super::tree::Read;
use super::parse::{COMPARES, DEEPEST, Reader};
use super::syntax::{Expr, Given, Said, What};
use super::words::{Piece, Sort, trouble};

impl Reader {
    pub(super) fn condition(&mut self) -> Read<Expr> {
        if self.is("{") {
            return trouble(self.line(), "a question is missing before {");
        }
        self.value()
    }

    pub(super) fn value(&mut self) -> Read<Expr> {
        if self.ends() {
            return self.wrong("a value");
        }
        self.depth += 1;
        if self.depth > DEEPEST {
            return trouble(self.line(), "this value is too long, cut it into parts");
        }
        let found = self.any()?;
        self.depth -= 1;
        Ok(found)
    }

    fn goes(&self, word: &str) -> bool {
        self.is(word) && !self.ends()
    }

    fn joined(&mut self, word: &'static str, sign: &str, next: fn(&mut Self) -> Read<Expr>) -> Read<Expr> {
        let first = next(self)?;
        let line = first.line;
        let mut list = vec![first];
        loop {
            if self.goes(sign) {
                return trouble(self.line(), format!("write `{word}`, not `{sign}`"));
            }
            if !self.goes(word) {
                break;
            }
            self.at += 1;
            list.push(next(self)?);
        }
        if list.len() == 1 {
            return Ok(list.remove(0));
        }
        let mixed = |own: &Expr| matches!(&own.what, What::Joined(other, _) if *other != word);
        if list.iter().any(mixed) {
            let text = "it is not clear what belongs together, add brackets: (a and b) or c";
            return trouble(line, text);
        }
        let what = What::Joined(word, list);
        Ok(Expr { what, line })
    }

    fn any(&mut self) -> Read<Expr> {
        let found = self.truth()?;
        if !self.says("where") || self.ends() {
            return Ok(found);
        }
        self.at += 1;
        if ["{", "}", ")", "]", ","].iter().any(|sign| self.is(sign)) || self.ends() {
            return self.wrong("a question after where");
        }
        let line = found.line;
        let what = What::Where(Box::new(found), Box::new(self.truth()?));
        Ok(Expr { what, line })
    }

    fn truth(&mut self) -> Read<Expr> {
        self.joined("or", "||", |own| own.joined("and", "&&", Self::turned))
    }

    fn turned(&mut self) -> Read<Expr> {
        let line = self.line();
        if self.is("!") {
            return trouble(line, "write `not`, not `!`");
        }
        if self.eat("not") {
            let inner = Box::new(self.turned()?);
            let what = What::Not(inner);
            return Ok(Expr { what, line });
        }
        self.compared()
    }

    fn compared(&mut self) -> Read<Expr> {
        let first = self.sum()?;
        let line = first.line;
        if self.goes("in") {
            self.at += 1;
            let what = What::In(Box::new(first), Box::new(self.sum()?));
            return Ok(Expr { what, line });
        }
        let (mut list, mut signs) = (vec![first], Vec::new());
        while !self.ends()
            && let Some((_, sign)) = COMPARES.iter().find(|(sign, _)| self.is(sign))
        {
            self.at += 1;
            signs.push(*sign);
            list.push(self.sum()?);
        }
        if signs.is_empty() {
            return Ok(list.remove(0));
        }
        let what = What::Compare(list, signs);
        Ok(Expr { what, line })
    }

    fn sum(&mut self) -> Read<Expr> {
        let found = self.math(&["+", "-"], |own| own.math(&["*", "/", "%"], Self::signed))?;
        if !self.goes("per") {
            return Ok(found);
        }
        self.at += 1;
        if !self.says("second") {
            return self.wrong("second");
        }
        self.at += 1;
        let line = found.line;
        let what = What::PerSecond(Box::new(found));
        Ok(Expr { what, line })
    }

    fn math(&mut self, signs: &[&'static str], next: fn(&mut Self) -> Read<Expr>) -> Read<Expr> {
        let mut left = next(self)?;
        while let Some(sign) = signs.iter().find(|sign| self.goes(sign)) {
            self.at += 1;
            let (line, right) = (left.line, next(self)?);
            let what = What::Math(sign, Box::new(left), Box::new(right));
            left = Expr { what, line };
        }
        Ok(left)
    }

    fn signed(&mut self) -> Read<Expr> {
        let line = self.line();
        if self.eat("-") {
            let what = What::Minus(Box::new(self.signed()?));
            return Ok(Expr { what, line });
        }
        self.suffixed()
    }

    fn list(&mut self) -> Read<Vec<Expr>> {
        let line = self.line();
        let mut list = Vec::new();
        while !self.is("]") {
            if self.now().sort == Sort::End {
                return trouble(line, "this [ has no closing ]");
            }
            list.push(self.any()?);
            if !self.eat(",") {
                break;
            }
        }
        if !self.eat("]") {
            return trouble(
                line,
                "this list needs commas between its items and a ] at its end",
            );
        }
        Ok(list)
    }

    fn record(&mut self) -> Read<Vec<(String, Expr)>> {
        let line = self.line();
        let mut fields: Vec<(String, Expr)> = Vec::new();
        while !self.is("}") {
            let now = self.now().clone();
            if now.sort == Sort::End {
                return trouble(line, "this { has no closing }");
            }
            if !matches!(now.sort, Sort::Name | Sort::Word) || self.after(1).text != ":" {
                return trouble(
                    now.line,
                    "a record is written like this: { name: \"Sword\", price: 10 }",
                );
            }
            if fields.iter().any(|(name, _)| *name == now.text) {
                return trouble(now.line, format!("`{}` stands twice in this record", now.text));
            }
            self.at += 2;
            fields.push((now.text, self.any()?));
            if !self.eat(",") && !self.now().first {
                break;
            }
        }
        if !self.eat("}") {
            return trouble(
                self.line(),
                "a record needs commas between its values and a } at its end",
            );
        }
        Ok(fields)
    }

    fn said(&self, pieces: &[Piece]) -> Read<Vec<Said>> {
        let mut all = Vec::new();
        for piece in pieces {
            all.push(match piece {
                Piece::Plain(text) => Said::Plain(text.clone()),
                Piece::Code(text, line) => {
                    if text.trim().is_empty() {
                        return trouble(*line, "a value is missing in { }, for a plain { write \\{");
                    }
                    let mut inner = Self::new(text, *line)?;
                    inner.depth = self.depth + 1;
                    inner.list[0].first = false;
                    let value = inner.value()?;
                    if inner.now().sort != Sort::End {
                        return trouble(*line, format!("{{{text}}} in the text is not a value"));
                    }
                    Said::Value(value)
                }
            });
        }
        Ok(all)
    }

    pub(super) fn single(&mut self) -> Read<Expr> {
        let now = self.now().clone();
        let line = now.line;
        let what = match &now.sort {
            Sort::Number => What::Number(now.text),
            Sort::Text(pieces) => What::Text(self.said(pieces)?),
            Sort::Name => What::Name(now.text),
            Sort::Word if now.text == "true" => What::Flag(true),
            Sort::Word if now.text == "false" => What::Flag(false),
            Sort::Word if now.text == "nothing" => What::Nothing,
            Sort::Word if now.text == "me" => What::Me,
            Sort::Sign if now.text == "[" => {
                self.at += 1;
                let what = What::List(self.list()?);
                return Ok(Expr { what, line });
            }
            Sort::Sign if now.text == "{" => {
                self.at += 1;
                let what = What::Record(self.record()?);
                return Ok(Expr { what, line });
            }
            Sort::Sign if now.text == "(" => {
                self.at += 1;
                let inner = self.any()?;
                if !self.eat(")") {
                    return trouble(line, "this ( has no closing )");
                }
                let what = What::Group(Box::new(inner));
                return Ok(Expr { what, line });
            }
            Sort::Sign if now.text == "'" => return trouble(line, "a text stands in \"double quotes\""),
            _ => return self.wrong("a value"),
        };
        self.at += 1;
        Ok(Expr { what, line })
    }

    pub(super) fn given(&mut self) -> Read<Vec<Given>> {
        let line = self.line();
        self.need("(")?;
        let mut all: Vec<Given> = Vec::new();
        while !self.is(")") {
            let named = self.now().sort == Sort::Name && self.after(1).text == ":";
            let label = named.then(|| self.now().text.clone());
            self.at += usize::from(named) * 2;
            if self.now().sort == Sort::End {
                break;
            }
            let value = self.any()?;
            if label.is_none() && all.last().is_some_and(|last| last.label.is_some()) {
                return trouble(value.line, "values with a name stand after those without one");
            }
            all.push(Given { label, value });
            if !self.eat(",") {
                break;
            }
        }
        if !self.eat(")") {
            return trouble(
                line,
                "this ( has no closing ), or a comma is missing between values",
            );
        }
        Ok(all)
    }

    pub(super) fn suffixed(&mut self) -> Read<Expr> {
        let mut own = self.single()?;
        let line = own.line;
        if let What::Name(name) = &own.what
            && self.goes("(")
        {
            let name = name.clone();
            let what = What::Call(name, self.given()?);
            own = Expr { what, line };
        }
        loop {
            let what = if self.goes("[") {
                self.at += 1;
                let place = self.any()?;
                if !self.eat("]") {
                    return trouble(line, "this [ has no closing ]");
                }
                What::Item(Box::new(own), Box::new(place))
            } else if self.goes(".") {
                self.at += 1;
                let name = self.now().clone();
                if !matches!(name.sort, Sort::Name | Sort::Word) || self.ends() {
                    return self.wrong("a name after the point");
                }
                self.at += 1;
                let mine = own.what == What::Me;
                if self.goes("(") && mine {
                    What::Call(name.text, self.given()?)
                } else if self.goes("(") {
                    What::Method(Box::new(own), name.text, self.given()?)
                } else {
                    What::Field(Box::new(own), name.text)
                }
            } else {
                return Ok(own);
            };
            own = Expr { what, line };
        }
    }
}

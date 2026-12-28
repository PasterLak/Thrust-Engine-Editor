use super::lexer::{Sort, Token, tokens};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub line: usize,
    pub text: String,
}

pub type Read<T> = Result<T, Trouble>;

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub what: What,
    pub from: usize,
    pub to: usize,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Nil,
    Rest,
    Flag(bool),
    Number(String),
    Text(String),
    Name(String),
    Function(Box<Function>),
    Table(Vec<(Key, Expr)>),
    Index(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Method(Box<Expr>, String, Vec<Expr>),
    Two(&'static str, Box<Expr>, Box<Expr>),
    One(&'static str, Box<Expr>),
    Inner(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Key {
    Next,
    Named(String),
    Any(Expr),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Function {
    pub inputs: Vec<String>,
    pub rest: bool,
    pub body: Block,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Block {
    pub list: Vec<Stat>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stat {
    pub what: Do,
    pub from: usize,
    pub to: usize,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Local(Vec<(String, Option<String>)>, Vec<Expr>),
    Set(Vec<Expr>, Vec<Expr>),
    Call(Expr),
    If(Vec<(Expr, Block)>, Option<Block>),
    While(Expr, Block),
    Until(Block, Expr),
    For(String, Vec<Expr>, Block),
    Each(Vec<String>, Vec<Expr>, Block),
    Inside(Block),
    Return(Vec<Expr>),
    Break,
    Goto(String),
    Label(String),
    Function(Vec<String>, Option<String>, Function),
    LocalFunction(String, Function),
}

const SIGNS: [(&str, u8, u8); 21] = [
    ("or", 1, 1),
    ("and", 2, 2),
    ("<", 3, 3),
    (">", 3, 3),
    ("<=", 3, 3),
    (">=", 3, 3),
    ("~=", 3, 3),
    ("==", 3, 3),
    ("|", 4, 4),
    ("~", 5, 5),
    ("&", 6, 6),
    ("<<", 7, 7),
    (">>", 7, 7),
    ("..", 9, 8),
    ("+", 10, 10),
    ("-", 10, 10),
    ("*", 11, 11),
    ("/", 11, 11),
    ("//", 11, 11),
    ("%", 11, 11),
    ("^", 14, 13),
];
pub const UNARY: u8 = 12;
const DEEPEST: usize = 120;

pub fn powers(sign: &str) -> (u8, u8) {
    let found = SIGNS.iter().find(|(known, ..)| *known == sign);
    found.map_or((0, 0), |(_, left, right)| (*left, *right))
}

struct Reader<'a> {
    text: &'a str,
    list: Vec<Token>,
    at: usize,
    depth: usize,
}

pub fn read(text: &str) -> Read<Block> {
    let (list, _) = tokens(text)?;
    let mut reader = Reader {
        text,
        list,
        at: 0,
        depth: 0,
    };
    let block = reader.block()?;
    match reader.now().sort {
        Sort::End => Ok(block),
        _ => Err(reader.wrong("the end of the script")),
    }
}

pub fn read_expr(text: &str) -> Read<Expr> {
    let (list, _) = tokens(text)?;
    let mut reader = Reader {
        text,
        list,
        at: 0,
        depth: 0,
    };
    let expr = reader.expr(0)?;
    match reader.now().sort {
        Sort::End => Ok(expr),
        _ => Err(reader.wrong("the end of the value")),
    }
}

impl Reader<'_> {
    fn now(&self) -> &Token {
        &self.list[self.at.min(self.list.len() - 1)]
    }

    fn word(&self) -> &str {
        let now = self.now();
        &self.text[now.from..now.to]
    }

    fn end(&self) -> usize {
        self.at.checked_sub(1).map_or(0, |at| self.list[at].to)
    }

    fn wrong(&self, wanted: &str) -> Trouble {
        let near = match self.word() {
            "" => "the end",
            word => word,
        };
        Trouble {
            line: self.now().line,
            text: format!("{wanted} expected near {near}"),
        }
    }

    fn is(&self, word: &str) -> bool {
        matches!(self.now().sort, Sort::Sign | Sort::Word) && self.word() == word
    }

    fn eat(&mut self, word: &str) -> bool {
        let found = self.is(word);
        self.at += usize::from(found);
        found
    }

    fn need(&mut self, word: &str) -> Read<()> {
        if self.eat(word) {
            Ok(())
        } else {
            Err(self.wrong(&format!("'{word}'")))
        }
    }

    fn name(&mut self) -> Read<String> {
        if self.now().sort != Sort::Name {
            return Err(self.wrong("a name"));
        }
        let name = self.word().to_owned();
        self.at += 1;
        Ok(name)
    }

    fn block(&mut self) -> Read<Block> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(self.wrong("less nesting"));
        }
        let mut list = Vec::new();
        loop {
            while self.eat(";") {}
            let ends = ["end", "else", "elseif", "until"]
                .iter()
                .any(|word| self.is(word));
            if ends || self.now().sort == Sort::End {
                break;
            }
            let (from, line) = (self.now().from, self.now().line);
            let last = self.is("return");
            let what = self.stat()?;
            let to = self.end();
            list.push(Stat { what, from, to, line });
            if last {
                self.eat(";");
                break;
            }
        }
        self.depth -= 1;
        Ok(Block { list })
    }

    fn closed(&mut self) -> Read<Block> {
        let block = self.block()?;
        self.need("end")?;
        Ok(block)
    }

    fn names(&mut self, first: String) -> Read<Vec<String>> {
        let mut names = vec![first];
        while self.eat(",") {
            names.push(self.name()?);
        }
        Ok(names)
    }

    fn exprs(&mut self) -> Read<Vec<Expr>> {
        let mut list = vec![self.expr(0)?];
        while self.eat(",") {
            list.push(self.expr(0)?);
        }
        Ok(list)
    }

    fn stat(&mut self) -> Read<Do> {
        if self.eat("if") {
            return self.choice();
        }
        if self.eat("while") {
            let when = self.expr(0)?;
            self.need("do")?;
            return Ok(Do::While(when, self.closed()?));
        }
        if self.eat("do") {
            return Ok(Do::Inside(self.closed()?));
        }
        if self.eat("for") {
            return self.repeated();
        }
        if self.eat("repeat") {
            let block = self.block()?;
            self.need("until")?;
            return Ok(Do::Until(block, self.expr(0)?));
        }
        if self.eat("function") {
            let mut path = vec![self.name()?];
            while self.eat(".") {
                path.push(self.name()?);
            }
            let method = if self.eat(":") { Some(self.name()?) } else { None };
            return Ok(Do::Function(path, method, self.function()?));
        }
        if self.eat("local") {
            return self.local();
        }
        if self.eat("return") {
            let ends = ["end", "else", "elseif", "until", ";"]
                .iter()
                .any(|word| self.is(word));
            if ends || self.now().sort == Sort::End {
                return Ok(Do::Return(Vec::new()));
            }
            return Ok(Do::Return(self.exprs()?));
        }
        if self.eat("break") {
            return Ok(Do::Break);
        }
        if self.eat("goto") {
            return Ok(Do::Goto(self.name()?));
        }
        if self.eat("::") {
            let name = self.name()?;
            self.need("::")?;
            return Ok(Do::Label(name));
        }
        let first = self.suffixed()?;
        if self.is("=") || self.is(",") {
            let mut targets = vec![first];
            while self.eat(",") {
                targets.push(self.suffixed()?);
            }
            self.need("=")?;
            let place = |target: &Expr| matches!(target.what, What::Name(_) | What::Index(..));
            if !targets.iter().all(place) {
                return Err(self.wrong("a value that can be changed"));
            }
            return Ok(Do::Set(targets, self.exprs()?));
        }
        match first.what {
            What::Call(..) | What::Method(..) => Ok(Do::Call(first)),
            _ => Err(self.wrong("'='")),
        }
    }

    fn choice(&mut self) -> Read<Do> {
        let mut arms = Vec::new();
        loop {
            let when = self.expr(0)?;
            self.need("then")?;
            arms.push((when, self.block()?));
            if self.eat("elseif") {
                continue;
            }
            if self.eat("else") {
                return Ok(Do::If(arms, Some(self.closed()?)));
            }
            self.need("end")?;
            return Ok(Do::If(arms, None));
        }
    }

    fn repeated(&mut self) -> Read<Do> {
        let first = self.name()?;
        if self.eat("=") {
            let limits = self.exprs()?;
            if !(2..=3).contains(&limits.len()) {
                return Err(self.wrong("a start and an end"));
            }
            self.need("do")?;
            return Ok(Do::For(first, limits, self.closed()?));
        }
        let names = self.names(first)?;
        self.need("in")?;
        let list = self.exprs()?;
        self.need("do")?;
        Ok(Do::Each(names, list, self.closed()?))
    }

    fn local(&mut self) -> Read<Do> {
        if self.eat("function") {
            let name = self.name()?;
            return Ok(Do::LocalFunction(name, self.function()?));
        }
        let mut names = Vec::new();
        loop {
            let name = self.name()?;
            let kind = if self.eat("<") {
                let kind = self.name()?;
                self.need(">")?;
                Some(kind)
            } else {
                None
            };
            names.push((name, kind));
            if !self.eat(",") {
                break;
            }
        }
        let values = if self.eat("=") { self.exprs()? } else { Vec::new() };
        Ok(Do::Local(names, values))
    }

    fn function(&mut self) -> Read<Function> {
        self.need("(")?;
        let mut function = Function::default();
        while !self.is(")") {
            if self.eat("...") {
                function.rest = true;
                break;
            }
            function.inputs.push(self.name()?);
            if !self.eat(",") {
                break;
            }
        }
        self.need(")")?;
        function.body = self.closed()?;
        Ok(function)
    }

    fn made(&self, what: What, from: usize, line: usize) -> Expr {
        let to = self.end();
        Expr { what, from, to, line }
    }

    fn table(&mut self) -> Read<What> {
        let mut fields = Vec::new();
        while !self.is("}") {
            let named = self.now().sort == Sort::Name
                && self
                    .list
                    .get(self.at + 1)
                    .is_some_and(|next| next.sort == Sort::Sign && &self.text[next.from..next.to] == "=");
            let key = if named {
                Key::Named(self.name()?)
            } else if self.eat("[") {
                let key = self.expr(0)?;
                self.need("]")?;
                match key.what {
                    What::Text(name) => Key::Named(name),
                    _ => Key::Any(key),
                }
            } else {
                Key::Next
            };
            if key != Key::Next {
                self.need("=")?;
            }
            fields.push((key, self.expr(0)?));
            if !self.eat(",") && !self.eat(";") {
                break;
            }
        }
        self.need("}")?;
        Ok(What::Table(fields))
    }

    fn suffixed(&mut self) -> Read<Expr> {
        let (from, line) = (self.now().from, self.now().line);
        let mut own = if self.eat("(") {
            let inner = self.expr(0)?;
            self.need(")")?;
            self.made(What::Inner(Box::new(inner)), from, line)
        } else {
            let name = self.name().map_err(|_| self.wrong("a value"))?;
            self.made(What::Name(name), from, line)
        };
        loop {
            let what = if self.eat(".") {
                let (from, line) = (self.now().from, self.now().line);
                let name = self.name()?;
                let key = self.made(What::Text(name), from, line);
                What::Index(Box::new(own), Box::new(key))
            } else if self.eat("[") {
                let key = self.expr(0)?;
                self.need("]")?;
                What::Index(Box::new(own), Box::new(key))
            } else if self.eat(":") {
                let name = self.name()?;
                What::Method(Box::new(own), name, self.given()?)
            } else if self.is("(") || self.is("{") || self.now().sort == Sort::Text {
                What::Call(Box::new(own), self.given()?)
            } else {
                return Ok(own);
            };
            own = self.made(what, from, line);
        }
    }

    fn given(&mut self) -> Read<Vec<Expr>> {
        if self.is("{") || self.now().sort == Sort::Text {
            return Ok(vec![self.simple()?]);
        }
        self.need("(")?;
        if self.eat(")") {
            return Ok(Vec::new());
        }
        let list = self.exprs()?;
        self.need(")")?;
        Ok(list)
    }

    fn simple(&mut self) -> Read<Expr> {
        let (from, line) = (self.now().from, self.now().line);
        let sort = self.now().sort;
        let what = match sort {
            Sort::Number => What::Number(self.word().to_owned()),
            Sort::Text => What::Text(self.now().given.clone()),
            _ if self.is("nil") => What::Nil,
            _ if self.is("true") => What::Flag(true),
            _ if self.is("false") => What::Flag(false),
            _ if self.is("...") => What::Rest,
            _ if self.eat("function") => {
                let function = self.function()?;
                return Ok(self.made(What::Function(Box::new(function)), from, line));
            }
            _ if self.eat("{") => {
                let table = self.table()?;
                return Ok(self.made(table, from, line));
            }
            _ => return self.suffixed(),
        };
        self.at += 1;
        Ok(self.made(what, from, line))
    }

    fn expr(&mut self, least: u8) -> Read<Expr> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err(self.wrong("less nesting"));
        }
        let (from, line) = (self.now().from, self.now().line);
        let sign = ["not", "-", "#", "~"].into_iter().find(|sign| self.is(sign));
        let mut left = if let Some(sign) = sign {
            self.at += 1;
            let inner = self.expr(UNARY)?;
            self.made(What::One(sign, Box::new(inner)), from, line)
        } else {
            self.simple()?
        };
        while let Some((sign, _, power)) = SIGNS
            .iter()
            .find(|(sign, power, _)| self.is(sign) && *power > least)
        {
            self.at += 1;
            let right = self.expr(*power)?;
            left = self.made(What::Two(sign, Box::new(left), Box::new(right)), from, line);
        }
        self.depth -= 1;
        Ok(left)
    }
}

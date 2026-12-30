use super::super::tree::Read;
use super::guards::Promise;
use super::near::maybe;
use super::syntax::{Body, Choice, Do, Expr, Own, Page, Stat, Value, What};
use super::words::{Sort, Token, tokens, trouble};

pub(super) const DEEPEST: usize = 60;
pub(super) const COMPARES: [(&str, &str); 8] = [
    ("=", "="),
    ("==", "="),
    ("!=", "!="),
    ("~=", "!="),
    ("<", "<"),
    (">", ">"),
    ("<=", "<="),
    (">=", ">="),
];
const CHANGES: [(&str, &str); 4] = [("+=", "+"), ("-=", "-"), ("*=", "*"), ("/=", "/")];
const TOPS: [&str; 7] = [
    "when", "every", "function", "shared", "given", "private", "extends",
];
const STARTS: [&str; 9] = [
    "talk", "choose", "if", "repeat", "for", "while", "forever", "return", "stop",
];

pub(super) struct Reader {
    pub(super) list: Vec<Token>,
    pub(super) at: usize,
    pub(super) depth: usize,
}

pub fn read(text: &str) -> Read<Page> {
    let mut reader = Reader::new(text, 1)?;
    reader.braces(text)?;
    reader.page()
}

impl Reader {
    pub(super) fn new(text: &str, line: usize) -> Read<Self> {
        Ok(Self {
            list: tokens(text, line)?,
            at: 0,
            depth: 0,
        })
    }

    fn braces(&self, text: &str) -> Read<()> {
        let gap = |line: usize| {
            let own = text.lines().nth(line - 1).unwrap_or_default();
            own.len() - own.trim_start().len()
        };
        let mut open: Vec<(usize, usize)> = Vec::new();
        for token in self.list.iter().filter(|token| token.sort == Sort::Sign) {
            match token.text.as_str() {
                "{" => open.push((token.line, gap(token.line))),
                "}" => {
                    let Some((line, start)) = open.pop() else {
                        return trouble(token.line, "this } closes nothing");
                    };
                    let odd = token.first && gap(token.line) < start && !open.is_empty();
                    if odd {
                        return trouble(line, "the { of this line has no closing }");
                    }
                }
                _ => {}
            }
        }
        match open.last() {
            Some((line, _)) => trouble(*line, "the { of this line has no closing }"),
            None => Ok(()),
        }
    }

    pub(super) fn now(&self) -> &Token {
        &self.list[self.at.min(self.list.len() - 1)]
    }

    pub(super) fn after(&self, count: usize) -> &Token {
        &self.list[(self.at + count).min(self.list.len() - 1)]
    }

    pub(super) fn line(&self) -> usize {
        self.now().line
    }

    pub(super) fn ends(&self) -> bool {
        self.now().first || self.now().sort == Sort::End
    }

    pub(super) fn is(&self, word: &str) -> bool {
        let now = self.now();
        matches!(now.sort, Sort::Sign | Sort::Word) && now.text == word
    }

    pub(super) fn says(&self, word: &str) -> bool {
        self.now().sort == Sort::Name && self.now().text == word
    }

    pub(super) fn eat(&mut self, word: &str) -> bool {
        let found = self.is(word);
        self.at += usize::from(found);
        found
    }

    fn near(&self) -> String {
        match self.now().sort {
            Sort::End => "the end of the file".into(),
            _ => format!("`{}`", self.now().text),
        }
    }

    pub(super) fn wrong<T>(&self, wanted: &str) -> Read<T> {
        let line = match self.at.checked_sub(1) {
            Some(before) if self.ends() => self.list[before].line,
            _ => self.line(),
        };
        if self.ends() {
            return trouble(line, format!("{wanted} is missing at the end of this line"));
        }
        trouble(line, format!("{wanted} is expected here, not {}", self.near()))
    }

    pub(super) fn need(&mut self, word: &str) -> Read<()> {
        if self.eat(word) {
            return Ok(());
        }
        self.wrong(word)
    }

    pub(super) fn name(&mut self, what: &str) -> Read<String> {
        let now = self.now().clone();
        match now.sort {
            Sort::Name if !self.ends() || self.at == 0 => {
                self.at += 1;
                Ok(now.text)
            }
            Sort::Word if !self.ends() => {
                let text = format!("`{}` is a word of the language, choose another name", now.text);
                trouble(now.line, text)
            }
            _ => self.wrong(what),
        }
    }

    fn page(&mut self) -> Read<Page> {
        let mut page = Page::default();
        while self.now().sort != Sort::End {
            let line = self.line();
            if !self.now().first {
                return trouble(line, format!("put {} on a new line", self.near()));
            }
            if self.says("extends") && self.after(1).text != "=" {
                self.at += 1;
                let name = self.name("the name of a component")?;
                if page.extends.replace((name, line)).is_some() {
                    return trouble(line, "a script extends one component only");
                }
            } else if self.is("when") || self.is("every") {
                page.events.push(self.event()?);
            } else if self.eat("function") {
                page.functions.push(self.own(line, false)?);
            } else if self.is("shared") && self.after(1).text == "function" {
                self.at += 2;
                page.functions.push(self.own(line, true)?);
            } else if self.eat("shared") {
                let open = self.says("open") && self.after(1).sort == Sort::Name && !self.after(1).first;
                self.at += usize::from(open);
                let name = self.name("a name")?;
                let (start, range) = if self.eat("=") {
                    let (start, range) = self.start()?;
                    (Some(start), range)
                } else {
                    (None, None)
                };
                page.values.push(Value {
                    name,
                    open,
                    private: false,
                    start,
                    shared: true,
                    given: false,
                    range,
                    line,
                });
            } else if self.now().sort == Sort::Name && self.after(1).text == "=" && !self.after(1).first
                || self.is_marked("given")
                || self.is_marked("private")
            {
                let [given, private] = ["given", "private"].map(|word| self.is_marked(word));
                self.at += usize::from(given || private);
                let name = self.now().text.clone();
                self.at += 2;
                let (start, range) = self.start()?;
                page.values.push(Value {
                    name,
                    open: false,
                    private,
                    start: Some(start),
                    shared: false,
                    given,
                    range,
                    line,
                });
            } else {
                return self.lost();
            }
        }
        Ok(page)
    }

    fn start(&mut self) -> Read<(Expr, Option<Box<[Expr; 2]>>)> {
        let start = self.value()?;
        if !self.says("to") || self.ends() {
            return Ok((start, None));
        }
        let What::In(start, low) = start.what else {
            return trouble(
                start.line,
                "limits are written like this: health = 10 in 0 to 100",
            );
        };
        self.at += 1;
        Ok((*start, Some(Box::new([*low, self.value()?]))))
    }

    fn promise(&mut self, word: &str) -> Read<Option<Promise>> {
        if !self.says(word) {
            return Ok(None);
        }
        self.at += 1;
        let from = self.at;
        let test = self.condition()?;
        let mut words = String::new();
        for (index, token) in self.list[from..self.at].iter().enumerate() {
            let tight = matches!(token.text.as_str(), ")" | "," | "." | "(" | "]" | "[");
            let open = words.ends_with(['(', '.', '[']);
            let last = words.rsplit(' ').next().unwrap_or_default();
            let word =
                matches!(token.text.as_str(), "(" | "[") && matches!(last, "and" | "or" | "not" | "in");
            if index > 0 && (!tight || word) && !open {
                words.push(' ');
            }
            words.push_str(&token.text);
        }
        Ok(Some(Promise { test, words }))
    }

    fn is_marked(&self, word: &str) -> bool {
        let [name, sign] = [self.after(1), self.after(2)];
        let one_line = !name.first && !sign.first;
        self.now().text == word
            && self.now().sort == Sort::Name
            && one_line
            && name.sort == Sort::Name
            && sign.text == "="
    }

    fn lost<T>(&self) -> Read<T> {
        let now = self.now();
        if now.sort == Sort::Name && self.after(1).sort != Sort::Sign {
            let hint = maybe(&now.text, TOPS.into_iter());
            if !hint.is_empty() {
                return trouble(now.line, format!("`{}` is not known{hint}", now.text));
            }
        }
        if self.is("}") {
            return trouble(now.line, "this } closes nothing");
        }
        trouble(
            now.line,
            "say when to do this: put it inside `when start { }` or `every step { }`",
        )
    }

    fn own(&mut self, line: usize, shared: bool) -> Read<Own> {
        let name = self.name("the name of the function")?;
        self.need("(")?;
        let mut inputs = Vec::new();
        while !self.is(")") {
            inputs.push(self.name("a name")?);
            if !self.eat(",") {
                break;
            }
        }
        self.need(")")?;
        let needs = self.promise("needs")?;
        let gives = self.promise("gives")?;
        let body = self.body()?;
        Ok(Own {
            name,
            inputs,
            body,
            shared,
            needs,
            gives,
            line,
        })
    }

    pub(super) fn body(&mut self) -> Read<Body> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return trouble(self.line(), "too many { inside each other");
        }
        self.need("{")?;
        let (mut list, mut last) = (Vec::new(), 0);
        while !self.is("}") {
            if last == self.line() && !self.now().first {
                return self.crowded();
            }
            let line = self.line();
            let what = self.stat()?;
            last = self.list[self.at - 1].line;
            list.push(Stat { what, line });
        }
        self.at += 1;
        self.depth -= 1;
        Ok(list)
    }

    fn crowded<T>(&self) -> Read<T> {
        let line = self.line();
        let before = &self.list[self.at - 1];
        if before.sort == Sort::Name && !matches!(self.now().sort, Sort::Sign) {
            let hint = maybe(&before.text, STARTS.into_iter());
            if !hint.is_empty() {
                return trouble(line, format!("`{}` is not known{hint}", before.text));
            }
            let text = format!("a command needs brackets: {}({})", before.text, self.now().text);
            return trouble(line, text);
        }
        if self.is(";") {
            return trouble(line, "no ; is needed here");
        }
        if self.is("++") || self.is("--") {
            let sign = &self.now().text[..1];
            return trouble(line, format!("write {} {sign}= 1", before.text));
        }
        trouble(line, format!("put {} on a new line", self.near()))
    }

    fn stat(&mut self) -> Read<Do> {
        let line = self.line();
        if TOPS.iter().any(|word| self.is(word)) {
            let text = format!("`{}` belongs outside of every {{ }}", self.now().text);
            return trouble(line, text);
        }
        if self.is("else") {
            return trouble(line, "this else has no if before it");
        }
        if self.eat("if") {
            return self.choice();
        }
        if self.eat("repeat") {
            if self.is("{") {
                return trouble(line, "write how often: repeat 3 { }, or forever { }");
            }
            return Ok(Do::Repeat(self.value()?, self.body()?));
        }
        if self.eat("forever") {
            return Ok(Do::Forever(self.body()?));
        }
        if self.eat("while") {
            return Ok(Do::While(self.condition()?, self.body()?));
        }
        if self.eat("for") {
            return self.each();
        }
        if self.eat("break") {
            return Ok(Do::Break);
        }
        if self.eat("stop") {
            return Ok(Do::Stop);
        }
        if self.eat("return") {
            let bare = self.ends() || self.is("}");
            return Ok(Do::Return(if bare { None } else { Some(self.value()?) }));
        }
        let asks = self.says("talk") || self.says("choose");
        if asks && self.after(1).text == "{" && self.after(1).sort == Sort::Sign {
            let loops = self.says("talk");
            self.at += 2;
            return self.choices(loops);
        }
        self.plain()
    }

    fn choices(&mut self, loops: bool) -> Read<Do> {
        let mut all = Vec::new();
        while !self.eat("}") {
            let line = self.line();
            if !matches!(self.now().sort, Sort::Text(_)) {
                return trouble(line, "an answer is expected here: \"Yes.\" { }");
            }
            let words = self.single()?;
            let once = self.says("once") && !self.ends();
            self.at += usize::from(once);
            if once && !loops {
                return trouble(line, "choose asks only one time, `once` belongs into talk { }");
            }
            let when = if self.eat("if") {
                Some(self.condition()?)
            } else {
                None
            };
            let body = self.body()?;
            all.push(Choice {
                words,
                once,
                when,
                body,
            });
        }
        if all.is_empty() {
            return trouble(
                self.list[self.at - 1].line,
                "write at least one answer: \"Yes.\" { }",
            );
        }
        Ok(Do::Ask(loops, all))
    }

    fn plain(&mut self) -> Read<Do> {
        let line = self.line();
        let first = self.suffixed()?;
        if self.eat("=") {
            let value = self.value()?;
            return self.set(first, None, value);
        }
        if self.is("==") {
            return trouble(line, "one = is enough: speed = 5");
        }
        for (sign, math) in CHANGES {
            if self.eat(sign) {
                let value = self.value()?;
                return self.set(first, Some(math), value);
            }
        }
        match &first.what {
            What::Call(..) | What::Method(..) => Ok(Do::Call(first)),
            What::Name(name) if self.ends() || self.is("}") => {
                let text = format!("`{name}` does nothing here. A command needs brackets: {name}()");
                trouble(line, text)
            }
            What::Name(_) => self.crowded(),
            _ if self.ends() || self.is("}") => trouble(line, "this value is not used for anything"),
            _ => self.wrong("="),
        }
    }

    fn set(&self, target: Expr, math: Option<&'static str>, value: Expr) -> Read<Do> {
        match target.what {
            What::Name(_) | What::Field(..) | What::Item(..) => Ok(Do::Set(target, math, value)),
            _ => trouble(target.line, "only a value can be changed: speed = 5"),
        }
    }

    fn choice(&mut self) -> Read<Do> {
        let mut arms = Vec::new();
        loop {
            let when = self.condition()?;
            arms.push((when, self.body()?));
            if !self.eat("else") {
                return Ok(Do::If(arms, None));
            }
            if !self.eat("if") {
                return Ok(Do::If(arms, Some(self.body()?)));
            }
        }
    }

    fn each(&mut self) -> Read<Do> {
        let name = self.name("a name")?;
        self.need("in")?;
        let first = self.value()?;
        let down = self.eat("down");
        if self.says("to") && !self.ends() {
            self.at += 1;
            let last = self.value()?;
            return Ok(Do::Count(name, Box::new([first, last]), down, self.body()?));
        }
        if down {
            return self.wrong("to");
        }
        let What::Where(list, test) = first.what else {
            return Ok(Do::Each(name, first, self.body()?));
        };
        let line = test.line;
        let what = Do::If(vec![(*test, self.body()?)], None);
        Ok(Do::Each(name, *list, vec![Stat { what, line }]))
    }
}

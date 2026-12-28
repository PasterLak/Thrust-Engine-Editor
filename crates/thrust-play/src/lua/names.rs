use super::tree::{Block, Do, Expr, Function, Key, Stat, What};

pub struct Names<'s> {
    bound: Vec<String>,
    see: &'s mut dyn FnMut(&str, usize),
}

impl<'s> Names<'s> {
    pub fn new(see: &'s mut dyn FnMut(&str, usize)) -> Self {
        Self {
            bound: Vec::new(),
            see,
        }
    }

    pub fn exprs(&mut self, all: &[Expr]) {
        all.iter().for_each(|own| self.expr(own));
    }

    pub fn expr(&mut self, own: &Expr) {
        match &own.what {
            What::Name(name) if !self.bound.contains(name) => (self.see)(name, own.line),
            What::Function(own) => self.function(own, &[]),
            What::Table(fields) => {
                for (key, value) in fields {
                    if let Key::Any(key) = key {
                        self.expr(key);
                    }
                    self.expr(value);
                }
            }
            What::Index(one, other) | What::Two(_, one, other) => {
                self.expr(one);
                self.expr(other);
            }
            What::Call(from, given) | What::Method(from, _, given) => {
                self.expr(from);
                self.exprs(given);
            }
            What::One(_, inner) | What::Inner(inner) => self.expr(inner),
            _ => {}
        }
    }

    fn function(&mut self, own: &Function, more: &[&str]) {
        let kept = self.bound.len();
        self.bound.extend(more.iter().map(|name| (*name).to_owned()));
        self.bound.extend(own.inputs.iter().cloned());
        self.block(&own.body);
        self.bound.truncate(kept);
    }

    fn within(&mut self, names: &[String], body: &Block) {
        let kept = self.bound.len();
        self.bound.extend(names.iter().cloned());
        self.block(body);
        self.bound.truncate(kept);
    }

    pub fn block(&mut self, own: &Block) {
        let kept = self.bound.len();
        self.stats(&own.list);
        self.bound.truncate(kept);
    }

    pub fn stats(&mut self, all: &[Stat]) {
        all.iter().for_each(|own| self.stat(own));
    }

    pub fn stat(&mut self, own: &Stat) {
        match &own.what {
            Do::Local(names, values) => {
                self.exprs(values);
                self.bound.extend(names.iter().map(|(name, _)| name.clone()));
            }
            Do::Set(targets, values) => {
                self.exprs(targets);
                self.exprs(values);
            }
            Do::Call(call) => self.expr(call),
            Do::If(arms, other) => {
                for (when, body) in arms {
                    self.expr(when);
                    self.block(body);
                }
                other.iter().for_each(|body| self.block(body));
            }
            Do::While(when, body) => {
                self.expr(when);
                self.block(body);
            }
            Do::Until(body, when) => {
                let kept = self.bound.len();
                self.stats(&body.list);
                self.expr(when);
                self.bound.truncate(kept);
            }
            Do::For(name, limits, body) => {
                self.exprs(limits);
                self.within(std::slice::from_ref(name), body);
            }
            Do::Each(names, values, body) => {
                self.exprs(values);
                self.within(names, body);
            }
            Do::Inside(body) => self.block(body),
            Do::Return(values) => self.exprs(values),
            Do::Function(path, method, own_function) => {
                if let Some(first) = path.first().filter(|name| !self.bound.contains(name)) {
                    (self.see)(first, own.line);
                }
                let more: &[&str] = if method.is_some() { &["self"] } else { &[] };
                self.function(own_function, more);
            }
            Do::LocalFunction(name, own) => {
                self.bound.push(name.clone());
                self.function(own, &[]);
            }
            Do::Break | Do::Goto(_) | Do::Label(_) => {}
        }
    }
}

pub fn declared(own: &Stat) -> Vec<&String> {
    match &own.what {
        Do::Local(names, _) => names.iter().map(|(name, _)| name).collect(),
        Do::LocalFunction(name, _) => vec![name],
        _ => Vec::new(),
    }
}

pub fn mentions(stats: &[Stat], wanted: &str) -> bool {
    let mut found = false;
    Names::new(&mut |name, _| found |= name == wanted).stats(stats);
    found
}

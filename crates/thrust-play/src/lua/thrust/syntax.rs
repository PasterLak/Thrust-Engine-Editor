use super::guards::Promise;

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub what: What,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Nothing,
    Me,
    Flag(bool),
    Number(String),
    Text(Vec<Said>),
    Name(String),
    List(Vec<Expr>),
    Record(Vec<(String, Expr)>),
    Item(Box<Expr>, Box<Expr>),
    Field(Box<Expr>, String),
    Call(String, Vec<Given>),
    Method(Box<Expr>, String, Vec<Given>),
    Math(&'static str, Box<Expr>, Box<Expr>),
    Compare(Vec<Expr>, Vec<&'static str>),
    In(Box<Expr>, Box<Expr>),
    Where(Box<Expr>, Box<Expr>),
    Joined(&'static str, Vec<Expr>),
    Not(Box<Expr>),
    Minus(Box<Expr>),
    PerSecond(Box<Expr>),
    Group(Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Plain(String),
    Value(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Given {
    pub label: Option<String>,
    pub value: Expr,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stat {
    pub what: Do,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub words: Expr,
    pub once: bool,
    pub when: Option<Expr>,
    pub body: Body,
}

pub type Body = Vec<Stat>;

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Set(Expr, Option<&'static str>, Expr),
    Call(Expr),
    If(Vec<(Expr, Body)>, Option<Body>),
    Repeat(Expr, Body),
    Count(String, Box<[Expr; 2]>, bool, Body),
    Each(String, Expr, Body),
    While(Expr, Body),
    Forever(Body),
    Ask(bool, Vec<Choice>),
    Break,
    Stop,
    Return(Option<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum When {
    Start,
    Copied,
    Click,
    Step,
    Every(Expr),
    Touch(Option<Expr>),
    Apart(Expr),
    Key(Expr, Option<Expr>),
    Mouse(Expr),
    Hear(Option<Expr>),
    Changes(Expr),
    True(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub when: When,
    pub body: Body,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub name: String,
    pub inputs: Vec<String>,
    pub body: Body,
    pub shared: bool,
    pub needs: Option<Promise>,
    pub gives: Option<Promise>,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    pub name: String,
    pub open: bool,
    pub private: bool,
    pub start: Option<Expr>,
    pub shared: bool,
    pub given: bool,
    pub range: Option<Box<[Expr; 2]>>,
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub extends: Option<(String, usize)>,
    pub values: Vec<Value>,
    pub events: Vec<Event>,
    pub functions: Vec<Own>,
}

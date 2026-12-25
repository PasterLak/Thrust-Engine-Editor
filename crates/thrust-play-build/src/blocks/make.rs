use super::catalog::{Form, Slot, Type};
use super::model::{Block, Fill, Program, Variable};
use std::fmt::Write;

const RESERVED: &[&str] = &[
    "Self", "abstract", "all", "as", "async", "await", "become", "box", "break", "const", "continue",
    "crate", "do", "dyn", "else", "enum", "extern", "false", "final", "flow", "flows", "fn", "for", "gen",
    "if", "impl", "in", "let", "loop", "macro", "match", "me", "memory", "mod", "move", "mut", "override",
    "priv", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "try", "type",
    "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

pub fn field(name: &str) -> String {
    let plain = name.trim().to_lowercase();
    let letters = plain
        .chars()
        .map(|letter| if letter.is_alphanumeric() { letter } else { '_' });
    let mut word: String = letters.collect();
    if word.starts_with(|letter: char| !letter.is_alphabetic()) || word.is_empty() {
        word.insert_str(0, "v_");
    }
    if RESERVED.contains(&word.as_str()) {
        word.push('_');
    }
    word
}

fn waits(block: &Block) -> bool {
    let own = matches!(
        block.is.id,
        "wait"
            | "wait_until"
            | "glide"
            | "say_for"
            | "repeat"
            | "forever"
            | "repeat_until"
            | "stop"
            | "remove"
            | "do"
            | "do_with"
            | "back"
    );
    own || block.arms.iter().flatten().any(waits)
}

fn quoted(text: &str) -> String {
    format!("{text:?}").replace('{', "\\u{7b}")
}

fn decimal(text: &str) -> String {
    let value = text.trim().replace(',', ".").parse::<f32>().ok();
    format!("{:?}", value.filter(|value| value.is_finite()).unwrap_or(0.0))
}

pub fn color(text: &str) -> [f32; 3] {
    let code = u32::from_str_radix(text.trim_start_matches('#'), 16).unwrap_or(0x00ff_ffff);
    [16, 8, 0].map(|shift| ((code >> shift & 255) as f32 / 255.0 * 1000.0).round() / 1000.0)
}

fn converted(from: Type, to: Type, code: &str) -> String {
    match (from, to) {
        (Type::List, Type::Text) => format!("blocks::line(&{code})"),
        (Type::List, Type::Number) => format!("({code}.len() as f32)"),
        (Type::List, Type::Flag) => format!("!{code}.is_empty()"),
        (Type::Text, Type::List) => format!("blocks::list(&{code})"),
        (Type::Number | Type::Flag, Type::List) => {
            format!("vec![{}]", converted(from, Type::Text, code))
        }
        (Type::Number, Type::Text) => format!("blocks::text({code})"),
        (Type::Text, Type::Number) => format!("blocks::number(&{code})"),
        (Type::Flag, Type::Number) => format!("f32::from(u8::from({code}))"),
        (Type::Flag, Type::Text) => format!("(if {code} {{ \"yes\" }} else {{ \"no\" }}).to_owned()"),
        (Type::Number, Type::Flag) => format!("({code} != 0.0)"),
        (Type::Text, Type::Flag) => format!("matches!(({code}).as_str(), \"yes\" | \"true\" | \"1\")"),
        _ => code.to_owned(),
    }
}

pub struct Maker<'a> {
    pub program: &'a Program,
    states: Vec<String>,
    marks: Vec<Option<&'a Block>>,
    calls: Vec<(&'a str, usize)>,
    slots: usize,
    pub plain: bool,
}

impl<'a> Maker<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self {
            program,
            states: Vec::new(),
            marks: Vec::new(),
            calls: Vec::new(),
            slots: 0,
            plain: false,
        }
    }

    fn place(variable: &Variable) -> String {
        let home = if variable.shared { "all" } else { "self" };
        format!("{home}.{}", field(&variable.name))
    }

    pub fn type_of(&self, block: &Block) -> Type {
        match (block.is.id, block.is.form, block.slots.first()) {
            ("variable", _, Some(Fill::Plain(name))) => self
                .program
                .variable(name)
                .map_or(Type::Number, |known| known.kind),
            (_, Form::Value(kind), _) => kind,
            _ => Type::Number,
        }
    }

    fn value(&self, block: &Block) -> String {
        let (id, plain) = (block.is.id, |index: usize| match block.slots.get(index) {
            Some(Fill::Plain(text)) => text.as_str(),
            _ => "",
        });
        if id == "variable" {
            let Some(variable) = self.program.variable(plain(0)) else {
                return "0.0f32".into();
            };
            let place = Self::place(variable);
            return if matches!(variable.kind, Type::Text | Type::List) {
                format!("{place}.clone()")
            } else {
                place
            };
        }
        if id == "function" {
            let value = self.slot(block, 1, Type::Number);
            return match plain(0) {
                "sine" => format!("({value}).to_radians().sin()"),
                "cosine" => format!("({value}).to_radians().cos()"),
                "round" => format!("({value}).round()"),
                "round down" => format!("({value}).floor()"),
                "without sign" => format!("({value}).abs()"),
                _ => format!("blocks::root({value})"),
            };
        }
        self.filled(block)
    }

    fn slot(&self, block: &Block, index: usize, wanted: Type) -> String {
        match block.slots.get(index) {
            Some(Fill::Block(inner)) => converted(self.type_of(inner), wanted, &self.value(inner)),
            Some(Fill::Plain(text)) => match wanted {
                Type::Number => decimal(text),
                Type::Text => format!("{}.to_owned()", quoted(text)),
                Type::Flag => matches!(text.as_str(), "yes" | "true").to_string(),
                Type::List => format!("blocks::list({})", quoted(text)),
            },
            None => "Default::default()".into(),
        }
    }

    fn filled(&self, block: &Block) -> String {
        let mut code = block.is.code.to_owned();
        let mut before = String::new();
        for (index, slot) in block.is.slots.iter().enumerate() {
            let mark = format!("{{{index}}}");
            let text = match (slot, &block.slots[index]) {
                (Slot::List, Fill::Plain(name)) => {
                    let variable = self.program.variable(name);
                    let Some(list) = variable.filter(|known| known.kind == Type::List) else {
                        return match block.is.form {
                            Form::Value(Type::Text) => "String::new()".into(),
                            Form::Value(Type::Flag) => "false".into(),
                            Form::Value(_) => "0.0f32".into(),
                            _ => String::new(),
                        };
                    };
                    Self::place(list)
                }
                (Slot::Color(_), Fill::Plain(text)) => color(text).map(|side| format!("{side:?}")).join(", "),
                (_, Fill::Plain(text)) if slot.wants() == Type::Text => quoted(text),
                (_, Fill::Plain(_)) => self.slot(block, index, slot.wants()),
                (_, Fill::Block(_)) if self.plain => self.slot(block, index, slot.wants()),
                (_, Fill::Block(_)) => {
                    let _ = write!(
                        before,
                        "let s{index} = {}; ",
                        self.slot(block, index, slot.wants())
                    );
                    let by = if slot.wants() == Type::Text {
                        "s{}.as_str()"
                    } else {
                        "s{}"
                    };
                    by.replace("{}", &index.to_string())
                }
            };
            code = code.replace(&mark, &text);
        }
        if before.is_empty() {
            code
        } else {
            format!("{{ {before}{code} }}")
        }
    }

    fn data(&self, block: &Block) -> String {
        let Some(Fill::Plain(name)) = block.slots.first() else {
            return String::new();
        };
        let Some(variable) = self.program.variable(name) else {
            return String::new();
        };
        let place = Self::place(variable);
        if block.is.id == "set" {
            return format!("{place} = {};", self.slot(block, 1, variable.kind));
        }
        let more = self.slot(block, 1, Type::Number);
        match variable.kind {
            Type::Number => format!("{place} += {more};"),
            Type::Text => format!("{place} = blocks::text(blocks::number(&{place}) + {more});"),
            Type::Flag => format!("{place} = {more} != 0.0;"),
            Type::List => String::new(),
        }
    }

    fn plain(&self, block: &Block, out: &mut String) {
        match block.is.id {
            "set" | "change" => out.push_str(&self.data(block)),
            "if" | "if_else" => {
                let _ = writeln!(out, "if {} {{", self.slot(block, 0, Type::Flag));
                block.arms[0].iter().for_each(|inner| self.plain(inner, out));
                if let Some(other) = block.arms.get(1) {
                    out.push_str("} else {\n");
                    other.iter().for_each(|inner| self.plain(inner, out));
                }
                out.push('}');
            }
            "at_once" => {
                let count = self.slot(block, 0, Type::Number);
                let _ = writeln!(out, "for _ in 0..blocks::at_once({count}) {{");
                block.arms[0].iter().for_each(|inner| self.plain(inner, out));
                out.push('}');
            }
            _ => out.push_str(&self.filled(block)),
        }
        out.push('\n');
    }

    fn state(&mut self, mark: Option<&'a Block>) -> usize {
        self.marks.push(mark);
        self.states.push(String::new());
        self.states.len()
    }

    fn put(&mut self, state: usize, code: &str) {
        self.states[state - 1].push_str(code);
        self.states[state - 1].push('\n');
    }

    fn kept(&mut self, count: usize) -> usize {
        self.slots += count;
        self.slots - count
    }

    fn arm(&mut self, blocks: &'a [Block], from: usize, end: &str) {
        if let Some(last) = self.chain(blocks, from) {
            self.put(last, end);
        }
    }

    fn chain(&mut self, blocks: &'a [Block], from: usize) -> Option<usize> {
        let mut now = from;
        for block in blocks {
            now = self.flow(block, now)?;
        }
        Some(now)
    }

    fn flow(&mut self, block: &'a Block, now: usize) -> Option<usize> {
        if !waits(block) {
            let mut code = String::new();
            self.plain(block, &mut code);
            self.put(now, code.trim_end());
            return Some(now);
        }
        match block.is.id {
            "stop" => {
                self.put(now, "flow.at = 0;\nreturn;");
                return None;
            }
            "remove" => {
                self.put(now, "me.gone = true;\nreturn;");
                return None;
            }
            "back" => {
                self.put(now, "flow.back();");
                return None;
            }
            "do" | "do_with" => {
                let Some(Fill::Plain(name)) = block.slots.first() else {
                    return Some(now);
                };
                if self.program.defined(name).is_none() {
                    return Some(now);
                }
                let known = self.calls.iter().find(|(known, _)| known == name);
                let entry = known.map(|(_, entry)| *entry);
                let entry = entry.unwrap_or_else(|| {
                    let entry = self.state(None);
                    self.calls.push((name, entry));
                    entry
                });
                let after = self.state(None);
                let given = [1, 2].map(|index| match block.slots.get(index) {
                    Some(_) => self.slot(block, index, Type::Number),
                    None => "0.0".into(),
                });
                let [a, b] = given;
                let code = format!("let given = [{a}, {b}];\nflow.call({entry}, {after}, given);");
                self.put(now, &code);
                return Some(after);
            }
            _ => {}
        }
        let next = self.state(Some(block));
        match block.is.id {
            "wait" | "say_for" => {
                if block.is.id == "say_for" {
                    let code = self.filled(block);
                    self.put(now, &code);
                }
                let place = usize::from(block.is.id == "say_for");
                let seconds = self.slot(block, place, Type::Number);
                self.put(now, &format!("flow.wait = {seconds};\nflow.at = {next};"));
                self.put(next, "if flow.waits(me.delta) { return; }");
            }
            "glide" => {
                let kept = self.kept(3);
                let [seconds, x, y] = [0, 1, 2].map(|index| self.slot(block, index, Type::Number));
                self.put(
                    now,
                    &format!(
                        "flow.wait = {seconds};\nlet value = {x};\nflow.keep({kept}, value);\nlet value = {y};\nflow.keep({}, value);\nflow.keep({}, me.position().z);\nflow.at = {next};",
                        kept + 1,
                        kept + 2
                    ),
                );
                self.put(
                    next,
                    &format!(
                        "me.glide(flow.wait, [flow.kept({kept}), flow.kept({}), flow.kept({})]);\nif flow.waits(me.delta) {{ return; }}",
                        kept + 1,
                        kept + 2
                    ),
                );
            }
            "wait_until" => {
                self.put(now, &format!("flow.at = {next};"));
                let until = self.slot(block, 0, Type::Flag);
                self.put(next, &format!("if !{until} {{ return; }}"));
            }
            "forever" => {
                self.put(now, &format!("flow.at = {next};"));
                self.arm(&block.arms[0], next, &format!("flow.at = {next};\nreturn;"));
                return None;
            }
            "repeat" => {
                let (kept, after) = (self.kept(1), self.state(None));
                let count = self.slot(block, 0, Type::Number);
                self.put(
                    now,
                    &format!(
                        "let value = blocks::times({count});\nflow.keep({kept}, value);\nflow.at = {next};"
                    ),
                );
                self.put(
                    next,
                    &format!(
                        "let left = flow.kept({kept});\nif left < 0.5 {{ flow.at = {after}; continue; }}\nflow.keep({kept}, left - 1.0);"
                    ),
                );
                self.arm(&block.arms[0], next, &format!("flow.at = {next};\nreturn;"));
                return Some(after);
            }
            "repeat_until" => {
                let (until, after) = (self.slot(block, 0, Type::Flag), self.state(None));
                self.put(now, &format!("flow.at = {next};"));
                self.put(next, &format!("if {until} {{ flow.at = {after}; continue; }}"));
                self.arm(&block.arms[0], next, &format!("flow.at = {next};\nreturn;"));
                return Some(after);
            }
            "at_once" => {
                let (kept, after) = (self.kept(1), self.state(None));
                let count = self.slot(block, 0, Type::Number);
                self.put(
                    now,
                    &format!("let value = blocks::at_once({count}) as f32;\nflow.keep({kept}, value);\nflow.at = {next};"),
                );
                self.put(
                    next,
                    &format!(
                        "let left = flow.kept({kept});\nif left < 0.5 {{ flow.at = {after}; continue; }}\nflow.keep({kept}, left - 1.0);"
                    ),
                );
                self.arm(&block.arms[0], next, &format!("flow.at = {next};"));
                return Some(after);
            }
            _ => {
                let (what, after) = (self.slot(block, 0, Type::Flag), self.state(None));
                let other = if block.arms.len() > 1 {
                    self.state(None)
                } else {
                    after
                };
                self.put(
                    now,
                    &format!("flow.at = if {what} {{ {next} }} else {{ {other} }};"),
                );
                self.arm(&block.arms[0], next, &format!("flow.at = {after};"));
                if let Some(arm) = block.arms.get(1) {
                    self.arm(arm, other, &format!("flow.at = {after};"));
                }
                return Some(after);
            }
        }
        Some(next)
    }

    pub fn event(&self, head: &Block) -> String {
        self.filled(head)
    }

    pub fn stack(&mut self, blocks: &'a [Block]) -> Vec<String> {
        self.states.clear();
        self.marks.clear();
        self.calls.clear();
        self.slots = 0;
        let first = self.state(None);
        self.arm(blocks, first, "flow.at = 0;\nreturn;");
        let mut done = 0;
        while let Some((name, entry)) = self.calls.get(done).copied() {
            self.slots = 2;
            self.arm(
                self.program.defined(name).unwrap_or_default(),
                entry,
                "flow.back();",
            );
            done += 1;
        }
        std::mem::take(&mut self.states)
    }

    pub fn running(mut self, blocks: &'a [Block], at: usize) -> Option<&'a Block> {
        self.stack(blocks);
        self.marks.get(at.checked_sub(1)?).copied().flatten()
    }

    pub fn pretty(&self, blocks: &[Block], depth: usize, out: &mut String) {
        let pad = "    ".repeat(depth);
        for block in blocks {
            let flag = || self.slot(block, 0, Type::Flag);
            let count = || self.slot(block, 0, Type::Number);
            let head = match block.is.id {
                "wait" => format!("wait({}).await;", count()),
                "say_for" => format!(
                    "{}\n{pad}wait({}).await;",
                    self.filled(block),
                    self.slot(block, 1, Type::Number)
                ),
                "glide" => {
                    let [seconds, x, y] = [0, 1, 2].map(|index| self.slot(block, index, Type::Number));
                    format!("glide({seconds}, {x}, {y}).await;")
                }
                "wait_until" => format!("wait_until({}).await;", flag()),
                "stop" => "return;".into(),
                "remove" => "me.remove();".into(),
                "back" => "return;".into(),
                "do" | "do_with" => {
                    let name = super::own_name(block);
                    let given: Vec<_> = (1..block.slots.len())
                        .map(|index| self.slot(block, index, Type::Number))
                        .collect();
                    format!("{name}({}).await;", given.join(", "))
                }
                "set" | "change" => self.data(block),
                "forever" => "loop {".into(),
                "repeat" | "at_once" => format!("for _ in 0..{} {{", count().trim_end_matches(".0")),
                "repeat_until" => format!("while !{} {{", flag()),
                "if" | "if_else" => format!("if {} {{", flag()),
                _ => self.filled(block),
            };
            let _ = writeln!(out, "{pad}{head}");
            for (index, arm) in block.arms.iter().enumerate() {
                if index > 0 {
                    let _ = writeln!(out, "{pad}}} else {{");
                }
                self.pretty(arm, depth + 1, out);
            }
            if !block.arms.is_empty() {
                if matches!(block.is.id, "forever" | "repeat" | "repeat_until") {
                    let _ = writeln!(out, "{pad}    next_step().await;");
                }
                let _ = writeln!(out, "{pad}}}");
            }
        }
    }
}

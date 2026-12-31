use super::catalog::{Form, Slot, Type};
use super::model::{Block, Fill, Program, Variable};
use super::states::{Step, Walk};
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

fn quoted(text: &str) -> String {
    format!("{text:?}").replace('{', "\\u{7b}")
}

pub fn decimal_of(text: &str) -> f32 {
    let value = text.trim().replace(',', ".").parse::<f32>().ok();
    value.filter(|value| value.is_finite()).unwrap_or(0.0)
}

fn decimal(text: &str) -> String {
    format!("{:?}", decimal_of(text))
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

pub fn type_of(program: &Program, block: &Block) -> Type {
    match (block.is.id, block.is.form, block.slots.first()) {
        ("variable", _, Some(Fill::Plain(name))) => {
            program.variable(name).map_or(Type::Number, |known| known.kind)
        }
        (_, Form::Value(kind), _) => kind,
        _ => Type::Number,
    }
}

fn is_number(program: &Program, fill: &Fill) -> bool {
    match fill {
        Fill::Block(inner) => type_of(program, inner) == Type::Number,
        Fill::Plain(text) => text.parse::<f32>().is_ok_and(|value| {
            let near = (value * 1000.0).round() / 1000.0 + 0.0;
            near.is_finite() && near.to_string() == *text
        }),
    }
}

pub fn compares_numbers(program: &Program, block: &Block) -> bool {
    let some = |fill: &Fill| matches!(fill, Fill::Block(_));
    let sides = block.slots.get(..2).unwrap_or_default();
    sides.iter().any(some) && sides.iter().all(|fill| is_number(program, fill))
}

pub struct Maker<'a> {
    pub program: &'a Program,
}

impl<'a> Maker<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self { program }
    }

    fn place(variable: &Variable) -> String {
        let home = if variable.shared { "all" } else { "self" };
        format!("{home}.{}", field(&variable.name))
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
        if id == "given" {
            return match block.slots.get(1) {
                Some(Fill::Plain(place)) => format!("flow.given({place})"),
                _ => "0.0f32".into(),
            };
        }
        if id == "function" {
            let mut value = self.slot(block, 1, Type::Number);
            if matches!(block.slots.get(1), Some(Fill::Plain(_))) {
                value.push_str("_f32");
            }
            return match plain(0) {
                "sine" => format!("({value}).to_radians().sin()"),
                "cosine" => format!("({value}).to_radians().cos()"),
                "round" => format!("({value}).round()"),
                "round down" => format!("({value}).floor()"),
                "round up" => format!("({value}).ceil()"),
                "without sign" => format!("({value}).abs()"),
                _ => format!("blocks::root({value})"),
            };
        }
        self.filled(block)
    }

    fn kept(&self, block: &Block) -> Option<String> {
        let Some(Fill::Plain(name)) = block.slots.first().filter(|_| block.is.id == "variable") else {
            return None;
        };
        self.program.variable(name).map(Self::place)
    }

    fn slot(&self, block: &Block, index: usize, wanted: Type) -> String {
        match block.slots.get(index) {
            Some(Fill::Block(inner)) => {
                let own = type_of(self.program, inner);
                let kept = self.kept(inner).filter(|_| own != wanted);
                converted(own, wanted, &kept.unwrap_or_else(|| self.value(inner)))
            }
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
        if block.is.id == "same" && compares_numbers(self.program, block) {
            let [one, other] = [0, 1].map(|index| self.slot(block, index, Type::Number));
            return format!("blocks::alike({one}, {other})");
        }
        let mut code = block.is.code.to_owned();
        let lent = code.contains("(self,");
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
                (_, Fill::Block(inner))
                    if !lent
                        && slot.wants() == Type::Text
                        && type_of(self.program, inner) == Type::Text
                        && self.kept(inner).is_some() =>
                {
                    let place = self.kept(inner).unwrap_or_default();
                    format!("{place}.as_str()")
                }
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
            if let (Type::Text, Some(Fill::Plain(text))) = (variable.kind, block.slots.get(1)) {
                return format!("{}.clone_into(&mut {place});", quoted(text));
            }
            if let (Type::Text | Type::List, Some(Fill::Block(inner))) = (variable.kind, block.slots.get(1))
                && type_of(self.program, inner) == variable.kind
                && let Some(from) = self.kept(inner)
            {
                return if from == place {
                    String::new()
                } else {
                    format!("{place}.clone_from(&{from});")
                };
            }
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

    fn step(&self, step: &Step) -> String {
        match step {
            Step::Do(block) => {
                let mut code = String::new();
                self.plain(block, &mut code);
                code.trim_end().to_owned()
            }
            Step::Stop => "flow.at = 0;\nreturn;".into(),
            Step::Gone => "me.gone = true;\nreturn;".into(),
            Step::Back => "flow.back();".into(),
            Step::Call(entry, after, block) => {
                let count = block.slots.len() - 1;
                let given: Vec<_> = (1..=count)
                    .map(|index| self.slot(block, index, Type::Number))
                    .collect();
                let given = given.join(", ");
                format!("let given: [f32; {count}] = [{given}];\nflow.call({entry}, {after}, &given);")
            }
            Step::Wait(block, place, next) => {
                let seconds = self.slot(block, *place, Type::Number);
                format!("flow.wait = {seconds};\nflow.at = {next};")
            }
            Step::Waits => "if flow.waits(me.delta) { return; }".into(),
            Step::Glide(block, kept, next) => {
                let [seconds, x, y] = [0, 1, 2].map(|index| self.slot(block, index, Type::Number));
                format!(
                    "flow.wait = {seconds};\nlet value = {x};\nflow.keep({kept}, value);\nlet value = {y};\nflow.keep({}, value);\nflow.keep({}, me.position().z);\nflow.at = {next};",
                    kept + 1,
                    kept + 2
                )
            }
            Step::Gliding(kept) => format!(
                "me.glide(flow.wait, [flow.kept({kept}), flow.kept({}), flow.kept({})]);\nif flow.waits(me.delta) {{ return; }}",
                kept + 1,
                kept + 2
            ),
            Step::Swing(block, kept, next) => {
                let [degrees, seconds] = [0, 2].map(|index| self.slot(block, index, Type::Number));
                let axis = quoted(block.plain(1));
                format!(
                    "flow.wait = blocks::moment({seconds});\nlet value = me.axis({axis}) as f32;\nflow.keep({kept}, value);\nlet value = {degrees} / flow.wait;\nflow.keep({}, value);\nflow.at = {next};",
                    kept + 1
                )
            }
            Step::Swinging(kept) => format!(
                "me.swing(flow.wait, flow.kept({kept}) as usize, flow.kept({}));\nif flow.waits(me.delta) {{ return; }}",
                kept + 1
            ),
            Step::Go(next) => format!("flow.at = {next};"),
            Step::Pause(next) => format!("flow.at = {next};\nreturn;"),
            Step::Until(block) => format!("if !{} {{ return; }}", self.slot(block, 0, Type::Flag)),
            Step::Tell(block) => {
                let words = self.slot(block, 0, Type::Text);
                format!("let words = {words};\nif !me.tell(&words, None, 0.0, None) {{ return; }}")
            }
            Step::Ask(block, arms) => {
                let words = (0..arms.len()).map(|index| self.slot(block, index, Type::Text));
                let words = words.collect::<Vec<_>>().join(", ");
                let list = arms.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
                format!(
                    "let words = vec![{words}];\nlet Some(place) = me.ask(words) else {{ return; }};\nflow.at = [{list}][place.clamp(1, {}) - 1];",
                    arms.len()
                )
            }
            Step::Count(block, kept, next) => {
                let count = self.slot(block, 0, Type::Number);
                let count = match block.is.id {
                    "repeat" => format!("blocks::times({count})"),
                    _ => format!("blocks::at_once({count}) as f32"),
                };
                format!("let value = {count};\nflow.keep({kept}, value);\nflow.at = {next};")
            }
            Step::Left(kept, after) => format!(
                "let left = flow.kept({kept});\nif left < 0.5 {{ flow.at = {after}; continue; }}\nflow.keep({kept}, left - 1.0);"
            ),
            Step::Leave(block, after) => {
                let until = self.slot(block, 0, Type::Flag);
                format!("if {until} {{ flow.at = {after}; continue; }}")
            }
            Step::Branch(block, next, other) => {
                let what = self.slot(block, 0, Type::Flag);
                format!("flow.at = if {what} {{ {next} }} else {{ {other} }};")
            }
        }
    }

    pub fn event(&self, head: &Block) -> String {
        self.filled(head)
    }

    pub fn stack(&self, blocks: &'a [Block]) -> Vec<String> {
        let states = Walk::over(self.program, blocks).states();
        let state = |steps: &Vec<Step>| -> String {
            let lines = steps.iter().map(|step| self.step(step) + "\n");
            lines.collect()
        };
        states.iter().map(state).collect()
    }
}

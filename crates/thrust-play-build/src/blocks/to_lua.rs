mod plain;

use super::make::{color, decimal_of, field, type_of};
use super::model::{Block, Fill, Program};
use super::speech::{SAYINGS, Saying};
use super::{Form, Slot, Type, packs};
use crate::script::flows::rests;
use crate::script::lexer::{is_name, is_word};
use crate::script::print::{self, quoted};
use crate::script::tree::{What, read};
use std::fmt::Write;

pub use plain::{decimal, exchanged, plain};
use plain::{is_number, latin, literal, start, turned, wrapped};

pub const STAND_IN: &str = "Part";
const HOOKS: [&str; 9] = [
    "start",
    "copied",
    "update",
    "touch",
    "message",
    "click",
    "when",
    "glide",
    "turn_slowly",
];
const GETTERS: [&str; 11] = [
    "x",
    "y",
    "z",
    "direction",
    "size",
    "words",
    "value",
    "name",
    "time",
    "delta",
    "flat",
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub text: String,
    pub renamed: Vec<(String, String)>,
}

struct Teller<'a> {
    program: &'a Program,
    fields: Vec<(&'a str, String)>,
    owns: Vec<(&'a str, String)>,
    inside: bool,
}

impl<'a> Teller<'a> {
    fn new(program: &'a Program) -> (Self, Vec<(String, String)>) {
        let mut renamed = Vec::new();
        let mut used = Vec::new();
        program.blocks(|block| {
            let sayings = SAYINGS.iter().filter(|own| own.id == block.is.id);
            used.extend(sayings.map(|own| own.lua));
        });
        let read = |name: &str| {
            let own = format!("self.{name}");
            GETTERS.contains(&name) && used.iter().any(|lua| lua.split(' ').any(|word| word == own))
        };
        let done = |name: &str| {
            let call = format!("self:{name}(");
            crate::lua::actions().any(|action| action == name)
                && (!crate::lua::came_later(name) || used.iter().any(|lua| lua.contains(&call)))
        };
        let taken = |name: &str| HOOKS.contains(&name) || read(name) || done(name);
        let mut fields = Vec::new();
        for variable in &program.variables {
            let mut name = field(&variable.name);
            while !variable.shared && taken(&name) {
                name.push('_');
            }
            if name != field(&variable.name) {
                renamed.push((field(&variable.name), name.clone()));
            }
            let home = if variable.shared { "shared" } else { "self" };
            let place = if is_name(&name) && !is_word(&name) {
                format!("{home}.{name}")
            } else {
                format!("{home}[{}]", quoted(&name))
            };
            fields.push((variable.name.as_str(), place));
        }
        let mut owns: Vec<(&str, String)> = Vec::new();
        for stack in &program.stacks {
            let Some(head) = stack.blocks.first().filter(|head| head.is.id == "define") else {
                continue;
            };
            let own = head.plain(0);
            let mut name = plain(own);
            let clash = |name: &str| {
                let place = format!("self.{name}");
                taken(name)
                    || GETTERS.contains(&name)
                    || fields.iter().any(|(_, known)| *known == place)
                    || owns.iter().any(|(_, known)| known == name)
            };
            while clash(&name) {
                name.push('_');
            }
            if !owns.iter().any(|(known, _)| *known == own) {
                owns.push((own, name));
            }
        }
        let teller = Self {
            program,
            fields,
            owns,
            inside: false,
        };
        (teller, renamed)
    }

    fn place(&self, name: &str) -> Option<(&str, Type)> {
        let index = self.program.variables.iter().position(|own| own.name == name)?;
        Some((&self.fields[index].1, self.program.variables[index].kind))
    }

    fn own(&self, block: &Block) -> Option<String> {
        let name = packs::called(block.is.id)?;
        let given = block.is.slots.iter().enumerate().map(|(index, slot)| match slot {
            Slot::Pick(_) => quoted(block.plain(index)),
            slot => self.slot(block, index, slot.wants()),
        });
        Some(format!("self:{name}({})", given.collect::<Vec<_>>().join(", ")))
    }

    fn value(&self, block: &Block) -> String {
        if let Some(own) = self.own(block) {
            return own;
        }
        match block.is.id {
            "variable" => self
                .place(block.plain(0))
                .map_or("0", |(place, _)| place)
                .to_owned(),
            "given" => plain(block.plain(0)),
            "lua_number" | "lua_text" | "lua_flag" => {
                let text = block.plain(0);
                if text.trim().is_empty() {
                    "nil".into()
                } else {
                    text.to_owned()
                }
            }
            "same" => self.same(block),
            _ => self.filled(block).unwrap_or_else(|| {
                let kind = type_of(self.program, block);
                literal("", kind)
            }),
        }
    }

    fn same(&self, block: &Block) -> String {
        let types = [0, 1].map(|index| match block.slots.get(index) {
            Some(Fill::Block(inner)) => Some(type_of(self.program, inner)),
            _ => None,
        });
        let sides = [0, 1].map(|index| match (block.slots.get(index), types[1 - index]) {
            (Some(Fill::Block(inner)), _) if types[index] != Some(Type::List) => self.value(inner),
            (Some(Fill::Plain(text)), Some(Type::Number)) if is_number(text) => text.clone(),
            _ => self.slot(block, index, Type::Text),
        });
        let text = |index: usize| types[index].is_none_or(|kind| kind == Type::Text);
        if text(0) && text(1) {
            format!("{} == {}", wrapped(&sides[0]), wrapped(&sides[1]))
        } else {
            format!("blocks.same({}, {})", sides[0], sides[1])
        }
    }

    fn slot(&self, block: &Block, index: usize, wanted: Type) -> String {
        match block.slots.get(index) {
            Some(Fill::Block(inner)) => turned(type_of(self.program, inner), wanted, self.value(inner)),
            Some(Fill::Plain(text)) => literal(text, wanted),
            None => literal("", wanted),
        }
    }

    fn saying(block: &Block) -> Option<&'static Saying> {
        let steady = |index: usize| {
            let value = decimal_of(block.plain(index));
            matches!(block.slots.get(index), Some(Fill::Plain(_))) && value > 0.0
        };
        SAYINGS.iter().find(|own| {
            own.id == block.is.id
                && own.fixed.iter().all(|(place, text)| block.plain(*place) == *text)
                && match own.lua {
                    "blocks.divide({0}, {1})" | "blocks.remainder({0}, {1})" => !steady(1),
                    "math.sqrt(math.max({1}, 0))" => !steady(1),
                    _ => true,
                }
        })
    }

    fn filled(&self, block: &Block) -> Option<String> {
        let mut code = Self::saying(block)?.lua.to_owned();
        for (index, slot) in block.is.slots.iter().enumerate() {
            let text = match slot {
                Slot::List => {
                    let (place, kind) = self.place(block.plain(index))?;
                    if kind != Type::List {
                        return None;
                    }
                    place.to_owned()
                }
                Slot::Pick(choices) if choices.first().is_some_and(|own| own.starts_with("around")) => {
                    let axis = block.plain(index).chars().last().unwrap_or('y');
                    quoted(&axis.to_string())
                }
                slot => {
                    let minus = format!("-{{{index}}}");
                    if let Some(Fill::Plain(text)) = block.slots.get(index).filter(|_| code.contains(&minus))
                    {
                        code = code.replace(&minus, &decimal(-decimal_of(text)));
                    }
                    wrapped(&self.slot(block, index, slot.wants()))
                }
            };
            code = code.replace(&format!("{{{index}}}"), &text);
        }
        Some(code)
    }

    fn count(&self, block: &Block) -> String {
        match block.slots.first() {
            Some(Fill::Plain(text)) => decimal(decimal_of(text).round().clamp(0.0, 1e7)),
            _ => format!("blocks.round({})", self.slot(block, 0, Type::Number)),
        }
    }

    fn arm(&self, blocks: &[Block], out: &mut String) {
        for block in blocks {
            self.stat(block, out);
            if block.is.form == Form::End || block.is.id == "forever" {
                return;
            }
        }
    }

    fn stat(&self, block: &Block, out: &mut String) {
        let flag = || self.slot(block, 0, Type::Flag);
        let until = || wrapped(&flag());
        let end = if self.inside { "stop()" } else { "return" };
        let (head, tail) = match block.is.id {
            "stop" => (end.to_owned(), ""),
            "back" => ("return".into(), ""),
            "remove" => (format!("self:remove() {end}"), ""),
            "wait_until" => (format!("while not {} do wait() end", until()), ""),
            "forever" => ("while true do".into(), "wait() end"),
            "repeat" => (format!("for _ = 1, {} do", self.count(block)), "wait() end"),
            "at_once" => (format!("for _ = 1, {} do", self.count(block)), "end"),
            "repeat_until" => (format!("while not {} do", until()), "wait() end"),
            "if" | "if_else" => (format!("if {} then", flag()), "end"),
            "say_for" => {
                let (text, time) = (self.slot(block, 0, Type::Text), self.slot(block, 1, Type::Number));
                (format!("self:say({text}, {time}) wait({time})"), "")
            }
            "tell" => {
                let text = self.slot(block, 0, Type::Text);
                (format!("while not self:tell({text}) do wait() end"), "")
            }
            "ask_two" | "ask_three" => {
                let words = (0..block.slots.len()).map(|index| self.slot(block, index, Type::Text));
                let words = words.collect::<Vec<_>>().join(", ");
                let head = format!(
                    "do\nlocal chosen = self:ask({{ {words} }})\nwhile not chosen do\nwait()\nchosen = self:ask({{ {words} }})\nend\nif chosen == 1 then"
                );
                (head, "end\nend")
            }
            "color" => {
                let sides = color(block.plain(0)).map(decimal);
                (format!("self:paint({})", sides.join(", ")), "")
            }
            "do" => {
                let own = self.owns.iter().find(|(name, _)| *name == block.plain(0));
                let Some((_, name)) = own else { return };
                let given = (1..block.slots.len()).map(|index| self.slot(block, index, Type::Number));
                (
                    format!("self:{name}({})", given.collect::<Vec<_>>().join(", ")),
                    "",
                )
            }
            "set" | "change" => (self.data(block), ""),
            "lua" => (block.plain(0).to_owned(), ""),
            _ => {
                let own = self.own(block).or_else(|| self.filled(block));
                (own.unwrap_or_default(), "")
            }
        };
        out.push_str(&head);
        out.push('\n');
        for (index, arm) in block.arms.iter().enumerate() {
            match index {
                0 => {}
                _ if index + 1 < block.arms.len() => {
                    let _ = writeln!(out, "elseif chosen == {} then", index + 1);
                }
                _ => out.push_str("else\n"),
            }
            let ends = arm
                .last()
                .is_some_and(|last| last.is.form == Form::End || last.is.id == "forever");
            self.arm(arm, out);
            if ends && tail == "wait() end" {
                out.push_str("end\n");
                return;
            }
        }
        out.push_str(tail);
        out.push('\n');
    }

    fn data(&self, block: &Block) -> String {
        let Some((place, kind)) = self.place(block.plain(0)) else {
            return String::new();
        };
        if block.is.id == "set" {
            return format!("{place} = {}", self.slot(block, 1, kind));
        }
        let more = wrapped(&self.slot(block, 1, Type::Number));
        match kind {
            Type::Number => format!("{place} = {place} + {more}"),
            Type::Text => format!("{place} = blocks.text(blocks.number({place}) + {more})"),
            Type::Flag => format!("{place} = {more} ~= 0"),
            Type::List => String::new(),
        }
    }

    fn event(&self, head: &Block) -> String {
        let text = |index: usize| match head.slots.get(index) {
            Some(Fill::Block(_)) => {
                format!("function(self) return {} end", self.slot(head, index, Type::Text))
            }
            _ => self.slot(head, index, Type::Text),
        };
        match head.is.id {
            "when_start" => "\"start\"".into(),
            "when_copied" => "\"copied\"".into(),
            "when_step" => "\"step\"".into(),
            "when_key" if head.plain(1) == "pressed" => format!("\"key\", {}", text(0)),
            "when_key" => format!("\"key\", {}, {}", text(0), text(1)),
            "when_clicked" if head.plain(0) == "clicked" => "\"mouse\"".into(),
            "when_clicked" => format!("\"mouse\", {}", text(0)),
            "when_touch" => format!("\"touch\", {}", text(0)),
            "when_apart" => format!("\"apart\", {}", text(0)),
            "when_hear" => format!("\"hear\", {}", text(0)),
            _ => format!("function(self) return {} end", self.slot(head, 0, Type::Flag)),
        }
    }
}

pub fn pretty(text: &str) -> String {
    match read(text) {
        Ok(block) => print::block(&block, 0),
        Err(_) => format!("{}\n", text.trim_end()),
    }
}

fn group(word: &str, variables: &[(String, String)]) -> String {
    if variables.is_empty() {
        return format!("{word} {{}}\n");
    }
    let rows: String = variables
        .iter()
        .map(|(name, value)| format!("    {} = {value},\n", print::key(name)))
        .collect();
    format!("{word} {{\n{rows}}}\n")
}

fn remarks(program: &Program) -> Vec<(usize, String)> {
    let near = |place: [f32; 4]| {
        let far = |at: [f32; 2]| (at[1] - place[1]).abs() + (at[0] - place[0]).abs() * 0.3;
        let stacks = program.stacks.iter().enumerate();
        let near = stacks.min_by(|(_, one), (_, other)| far(one.at).total_cmp(&far(other.at)));
        near.map_or(0, |(index, _)| index)
    };
    let text = |text: &str| -> String { text.lines().map(|line| format!("-- {line}\n")).collect() };
    let notes = program.notes.iter().filter(|note| !note.text.trim().is_empty());
    notes.map(|note| (near(note.place), text(&note.text))).collect()
}

pub fn to_lua(name: &str, program: &Program) -> Told {
    let (mut teller, renamed) = Teller::new(program);
    let mut part: String = name
        .chars()
        .flat_map(|letter| {
            {
                let small = letter.to_lowercase().next().unwrap_or(letter);
                let own = latin(small);
                if letter.is_uppercase() {
                    crate::shapes::pascal(&own)
                } else {
                    own
                }
            }
            .chars()
            .collect::<Vec<_>>()
        })
        .collect();
    if !is_name(&part) || is_word(&part) {
        part = "Own".into();
    }
    let own = |shared: bool| -> Vec<(String, String)> {
        let list = program.variables.iter().zip(&teller.fields);
        let list = list.filter(|(variable, _)| variable.shared == shared);
        list.map(|(variable, (_, place))| {
            let name = place.split_once('.').map(|(_, name)| name.to_owned());
            (name.unwrap_or_else(|| field(&variable.name)), start(variable))
        })
        .collect()
    };
    let (mut fields, shared) = (own(false), own(true));
    let (mut before, mut after, mut late) = (String::new(), String::new(), false);
    let notes = remarks(program);
    let notes_of = |index: usize| -> String {
        let own = notes.iter().filter(|(place, _)| *place == index);
        own.map(|(_, text)| text.as_str()).collect()
    };
    let flows = program.flows().count();
    let mut body = String::new();
    let mut place = 0;
    for (index, stack) in program.stacks.iter().enumerate() {
        let Some(head) = stack.blocks.first().filter(|head| head.is.form == Form::Event) else {
            body.push_str(&notes_of(index));
            continue;
        };
        if head.is.id == "lua_file" {
            let text = head.plain(0);
            if let Some(more) = extra_fields(text) {
                fields.extend(more);
                continue;
            }
            late |= exchanged(text, STAND_IN, "") != text;
            let own = format!(
                "{}{}\n",
                notes_of(index),
                pretty(&exchanged(text, STAND_IN, &part))
            );
            if late { &mut after } else { &mut before }.push_str(&own);
            continue;
        }
        teller.inside = head.is.id == "define";
        let mut code = String::new();
        teller.arm(&stack.blocks[1..], &mut code);
        let code = exchanged(&code, STAND_IN, &part);
        let told = if teller.inside {
            let Some((_, name)) = teller.owns.iter().find(|(own, _)| *own == head.plain(0)) else {
                continue;
            };
            let inputs = program.inputs(head.plain(0));
            let inputs: Vec<_> = inputs.iter().map(|name| plain(name)).collect();
            format!("function {part}:{name}({})\n{code}end", inputs.join(", "))
        } else {
            place += 1;
            let still = read(&code).is_ok_and(|block| {
                !rests(&block, "self", &|name| {
                    teller.owns.iter().any(|(_, own)| own == name) || packs::is_call(name)
                })
            });
            if head.is.id == "when_step" && place == flows && still {
                format!("function {part}:update()\n{code}end")
            } else {
                format!("{part}:when({}, function(self)\n{code}end)", teller.event(head))
            }
        };
        let _ = writeln!(body, "{}{}", notes_of(index), pretty(&told));
    }
    let mut text = before;
    let _ = writeln!(text, "local {part} = {}", group("part", &fields));
    if !shared.is_empty() {
        let _ = writeln!(text, "{}", group("shared", &shared));
    }
    let more: String = packs::used(program)
        .iter()
        .map(|pack| pack.lua(&part) + "\n")
        .collect();
    let text = text + &after + &more + &body;
    Told {
        text: text.trim_end().to_owned() + "\n",
        renamed,
    }
}

fn extra_fields(text: &str) -> Option<Vec<(String, String)>> {
    use crate::script::tree::{Do, Key};
    let block = read(text).ok()?;
    let [own] = block.list.as_slice() else {
        return None;
    };
    let Do::Call(call) = &own.what else { return None };
    let given = crate::script::flows::global(call, "part")?;
    let What::Table(fields) = &given.first()?.what else {
        return None;
    };
    fields
        .iter()
        .map(|(key, value)| match key {
            Key::Named(name) => Some((name.clone(), print::expr(value, 0, 1))),
            _ => None,
        })
        .collect()
}

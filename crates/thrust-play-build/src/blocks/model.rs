use super::catalog::{Kind, Slot, Type, find};
use serde_json::{Value, json};

pub const MOST_INPUTS: usize = 8;
const EXTRA: Slot = Slot::Number("0");
const OLD: &str = "\0";

#[derive(Clone, PartialEq, Debug)]
pub enum Fill {
    Plain(String),
    Block(Box<Block>),
}

#[derive(Clone, PartialEq)]
pub struct Block {
    pub is: &'static Kind,
    pub slots: Vec<Fill>,
    pub arms: Vec<Vec<Block>>,
    pub seat: Seat,
    pub names: Vec<String>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Seat {
    pub at: Option<[f32; 2]>,
    pub folded: bool,
    pub bends: Vec<[f32; 2]>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    pub place: [f32; 4],
    pub text: String,
    pub paint: u8,
}

impl std::fmt::Debug for Block {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = out.debug_struct("Block");
        out.field("is", &self.is)
            .field("slots", &self.slots)
            .field("arms", &self.arms)
            .finish()
    }
}

fn pair(value: &Value) -> Option<[f32; 2]> {
    let side = |axis: usize| {
        let side = value.get(axis)?.as_f64()? as f32;
        side.is_finite().then_some(side.clamp(-1e6, 1e6))
    };
    Some([side(0)?, side(1)?])
}

fn whole<const N: usize>(sides: [f32; N]) -> Value {
    sides.iter().map(|side| side.round() as i64).collect()
}

#[derive(Clone, PartialEq, Debug)]
pub struct Stack {
    pub at: [f32; 2],
    pub blocks: Vec<Block>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Variable {
    pub name: String,
    pub kind: Type,
    pub start: String,
    pub shared: bool,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Program {
    pub variables: Vec<Variable>,
    pub stacks: Vec<Stack>,
    pub notes: Vec<Note>,
}

impl PartialEq for Kind {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Block {
    pub fn new(kind: &'static Kind) -> Self {
        Self {
            is: kind,
            slots: kind
                .slots
                .iter()
                .map(|slot| Fill::Plain(slot.usual().into()))
                .collect(),
            arms: match kind.form {
                super::Form::Wrap(arms) => vec![Vec::new(); arms.len()],
                _ => Vec::new(),
            },
            seat: Seat::default(),
            names: Vec::new(),
        }
    }

    pub fn slot(&self, index: usize) -> Slot {
        self.is.slots.get(index).copied().unwrap_or(EXTRA)
    }

    pub fn kinds(&self) -> impl Iterator<Item = Slot> + Clone + use<> {
        let extra = self.slots.len().saturating_sub(self.is.slots.len());
        let own = self.is.slots.iter().copied();
        own.chain(std::iter::repeat_n(EXTRA, extra))
    }

    pub fn piece(&self, index: usize) -> &str {
        let own = self.is.slots.len();
        let named = index.checked_sub(own).and_then(|index| self.names.get(index));
        let words = || self.is.words.split('%').nth(index.min(own)).unwrap_or_default();
        named.map_or_else(words, String::as_str).trim()
    }

    pub fn plain(&self, index: usize) -> &str {
        match self.slots.get(index) {
            Some(Fill::Plain(text)) => text,
            _ => "",
        }
    }

    fn show(&self) -> Value {
        let mut value = json!({ "is": self.is.id });
        if !self.slots.is_empty() {
            let slots = self.slots.iter().map(|fill| match fill {
                Fill::Plain(text) => Value::from(text.as_str()),
                Fill::Block(block) => block.show(),
            });
            value["slots"] = slots.collect();
        }
        if !self.arms.is_empty() {
            value["arms"] = self.arms.iter().map(|arm| show_all(arm)).collect();
        }
        if let Some(at) = self.seat.at {
            value["node"] = whole(at);
        }
        if self.seat.folded {
            value["folded"] = true.into();
        }
        if !self.seat.bends.is_empty() {
            value["bends"] = self.seat.bends.iter().map(|bend| whole(*bend)).collect();
        }
        value
    }

    fn read(value: &Value, depth: usize) -> Result<Self, String> {
        if depth > 64 {
            return Err("the blocks are nested too deeply".into());
        }
        let id = value.get("is").and_then(Value::as_str).unwrap_or_default();
        let (id, old) = match id {
            "do_with" => ("do", None),
            "given_a" => ("given", Some("a")),
            "given_b" => ("given", Some("b")),
            _ => (id, None),
        };
        let kind = find(id).ok_or_else(|| match id.strip_prefix(super::packs::MARK) {
            Some(id) => format!("the file `assets/blocks/{id}.block` is missing or has a mistake"),
            None => format!("there is no block `{id}`"),
        })?;
        let mut block = Self::new(kind);
        let list = |name: &str| value.get(name).and_then(Value::as_array).into_iter().flatten();
        if let Some(name) = old {
            block.slots[0] = Fill::Plain(name.into());
        }
        if id == "define" {
            block.slots[1] = Fill::Plain(OLD.into());
        }
        if id == "do" {
            let extra = list("slots").count().saturating_sub(1).min(MOST_INPUTS);
            block.slots.resize(1 + extra, Fill::Plain("0".into()));
        }
        for (slot, value) in block.slots.iter_mut().zip(list("slots")) {
            *slot = match value {
                Value::String(text) => Fill::Plain(text.clone()),
                Value::Object(_) => Fill::Block(Box::new(Self::read(value, depth + 1)?)),
                other => Fill::Plain(other.to_string()),
            };
        }
        for (arm, value) in block.arms.iter_mut().zip(list("arms")) {
            *arm = read_all(value, depth + 1)?;
        }
        block.seat = Seat {
            at: value.get("node").and_then(pair),
            folded: value.get("folded").and_then(Value::as_bool) == Some(true),
            bends: list("bends").filter_map(pair).collect(),
        };
        Ok(block)
    }

    pub fn walk(&self, see: &mut impl FnMut(&Block)) {
        see(self);
        for fill in &self.slots {
            if let Fill::Block(block) = fill {
                block.walk(see);
            }
        }
        self.arms.iter().flatten().for_each(|block| block.walk(see));
    }

    pub fn walk_mut(&mut self, see: &mut impl FnMut(&mut Block)) {
        see(self);
        for fill in &mut self.slots {
            if let Fill::Block(block) = fill {
                block.walk_mut(see);
            }
        }
        for block in self.arms.iter_mut().flatten() {
            block.walk_mut(see);
        }
    }
}

fn show_all(blocks: &[Block]) -> Value {
    blocks.iter().map(Block::show).collect()
}

fn read_all(value: &Value, depth: usize) -> Result<Vec<Block>, String> {
    let list = value.as_array().into_iter().flatten();
    list.map(|value| Block::read(value, depth)).collect()
}

pub fn inputs_of(text: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in text.split(',').map(str::trim).filter(|name| !name.is_empty()) {
        if names.len() < MOST_INPUTS && !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
    }
    names
}

pub fn pairs(old: &[String], new: &[String]) -> Vec<Option<usize>> {
    let mut found: Vec<_> = new
        .iter()
        .map(|name| old.iter().position(|known| known == name))
        .collect();
    let mut left = (0..old.len()).filter(|index| !new.contains(&old[*index]));
    for place in &mut found {
        if place.is_none() {
            *place = left.next();
        }
    }
    found
}

fn head_of(stack: &Stack) -> Option<&Block> {
    stack.blocks.first().filter(|head| head.is.id == "define")
}

pub fn type_name(kind: Type) -> &'static str {
    match kind {
        Type::Number => "number",
        Type::Text => "text",
        Type::Flag => "yes or no",
        Type::List => "list",
    }
}

impl Program {
    pub fn read(text: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        let list = |name: &str| value.get(name).and_then(Value::as_array).into_iter().flatten();
        let word = |value: &Value, name: &str| {
            let found = value.get(name).and_then(Value::as_str);
            found.unwrap_or_default().to_owned()
        };
        let variables = list("variables").map(|value| Variable {
            name: word(value, "name"),
            kind: match word(value, "kind").as_str() {
                "text" => Type::Text,
                "yes or no" => Type::Flag,
                "list" => Type::List,
                _ => Type::Number,
            },
            start: word(value, "start"),
            shared: value.get("shared").and_then(Value::as_bool).unwrap_or(false),
        });
        let stacks = list("stacks").map(|value| {
            let place = |axis: usize| value.get("at").and_then(|at| at.get(axis)?.as_f64());
            Ok(Stack {
                at: [0, 1].map(|axis| place(axis).unwrap_or(0.0) as f32),
                blocks: read_all(value.get("blocks").unwrap_or(&Value::Null), 0)?,
            })
        });
        let notes = list("notes").filter_map(|value| {
            let ([x, y], [w, h]) = (pair(value.get("at")?)?, pair(value.get("size")?)?);
            Some(Note {
                place: [x, y, w.max(80.0), h.max(60.0)],
                text: word(value, "text"),
                paint: value.get("paint").and_then(Value::as_u64).unwrap_or(0) as u8,
            })
        });
        let mut program = Self {
            notes: notes.collect(),
            variables: variables.filter(|variable| !variable.name.is_empty()).collect(),
            stacks: stacks.collect::<Result<_, String>>()?,
        };
        program.renew();
        program.settle();
        Ok(program)
    }

    fn renew(&mut self) {
        let mut given = Vec::new();
        self.blocks(|block| {
            if block.is.id == "do" && block.slots.len() > 1 {
                given.push(block.plain(0).to_owned());
            }
        });
        for stack in &mut self.stacks {
            let Some(head) = head_of(stack).filter(|head| head.plain(1) == OLD) else {
                continue;
            };
            let mut used = given.iter().any(|name| name == head.plain(0));
            for block in &stack.blocks {
                block.walk(&mut |block| used |= block.is.id == "given");
            }
            let names = if used { "a, b" } else { "" };
            stack.blocks[0].slots[1] = Fill::Plain(names.into());
        }
    }

    pub fn settle(&mut self) {
        let heads = self.stacks.iter().filter_map(head_of);
        let known: Vec<_> = heads
            .map(|head| (head.plain(0).to_owned(), inputs_of(head.plain(1))))
            .collect();
        for block in self.stacks.iter_mut().flat_map(|stack| &mut stack.blocks) {
            block.walk_mut(&mut |block| {
                if block.is.id != "do" {
                    return;
                }
                let own = known.iter().find(|(name, _)| name == block.plain(0));
                let Some((_, names)) = own else { return };
                if block.names == *names && block.slots.len() == names.len() + 1 {
                    return;
                }
                let mut old = block.slots.split_off(1);
                block.names.resize(old.len(), String::new());
                for place in pairs(&block.names, names) {
                    let empty = Fill::Plain("0".into());
                    let fill = place.map(|place| std::mem::replace(&mut old[place], empty.clone()));
                    block.slots.push(fill.unwrap_or(empty));
                }
                block.names.clone_from(names);
            });
        }
    }

    pub fn placed(&self) -> Self {
        let mut program = self.clone();
        for stack in &mut program.stacks {
            let Some(names) = head_of(stack).map(|head| inputs_of(head.plain(1))) else {
                continue;
            };
            for block in &mut stack.blocks {
                block.walk_mut(&mut |block| {
                    let known = names.iter().position(|name| name == block.plain(0));
                    if let Some(place) = known.filter(|_| block.is.id == "given") {
                        block.slots.push(Fill::Plain(place.to_string()));
                    }
                });
            }
        }
        program
    }

    pub fn inputs(&self, name: &str) -> Vec<String> {
        let mut heads = self.stacks.iter().filter_map(head_of);
        let head = heads.find(|head| head.plain(0) == name);
        head.map(|head| inputs_of(head.plain(1))).unwrap_or_default()
    }

    pub fn show(&self) -> String {
        let variables = self.variables.iter().map(|variable| {
            json!({
                "name": variable.name, "kind": type_name(variable.kind),
                "start": variable.start, "shared": variable.shared,
            })
        });
        let stacks = self.stacks.iter().map(|stack| {
            json!({ "at": stack.at.map(|side| side.round() as i64), "blocks": show_all(&stack.blocks) })
        });
        let mut value = json!({
            "version": 1, "variables": variables.collect::<Value>(), "stacks": stacks.collect::<Value>(),
        });
        if !self.notes.is_empty() {
            let notes = self.notes.iter().map(|note| {
                let [x, y, w, h] = note.place;
                json!({ "at": whole([x, y]), "size": whole([w, h]), "text": note.text, "paint": note.paint })
            });
            value["notes"] = notes.collect();
        }
        format!("{value:#}\n")
    }

    pub fn blocks(&self, mut see: impl FnMut(&Block)) {
        let all = self.stacks.iter().flat_map(|stack| &stack.blocks);
        all.for_each(|block| block.walk(&mut see));
    }

    pub fn defined(&self, name: &str) -> Option<&[Block]> {
        let found = self.stacks.iter().find(|stack| {
            let head = stack.blocks.first();
            head.is_some_and(|head| head.is.id == "define" && head.slots[0] == Fill::Plain(name.to_owned()))
        });
        found.map(|stack| &stack.blocks[1..])
    }

    pub fn flows(&self) -> impl Iterator<Item = &Stack> {
        self.stacks.iter().filter(|stack| {
            let head = stack.blocks.first();
            head.is_some_and(|head| {
                head.is.form == super::Form::Event && !matches!(head.is.id, "define" | "lua_file")
            })
        })
    }

    pub fn has_lua(&self) -> bool {
        let mut found = false;
        self.blocks(|block| {
            found |= block.is.id.starts_with("lua") || block.is.id.starts_with(super::packs::MARK);
        });
        found
    }

    pub fn variable(&self, name: &str) -> Option<&Variable> {
        self.variables.iter().find(|variable| variable.name == name)
    }
}

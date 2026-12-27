use super::kinds::{self, Kind, OUTPUT, Type, VALUES, Wants};
use serde_json::{Value, json};
use thrust_play::shade::GRAPH as MARK;

const MOST: usize = 400;

#[derive(Clone, PartialEq, Debug)]
pub struct Node {
    pub id: u32,
    pub kind: &'static Kind,
    pub pick: usize,
    pub values: Vec<[f32; 3]>,
    pub at: [f32; 2],
    pub name: String,
    pub code: String,
    pub off: bool,
    pub shut: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Wire {
    pub from: (u32, usize),
    pub to: (u32, usize),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Frame {
    pub rect: [f32; 4],
    pub text: String,
    pub paint: u8,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
    pub frames: Vec<Frame>,
}

impl PartialEq for Kind {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Node {
    pub fn is_setting(&self) -> bool {
        VALUES.contains(&self.kind.id)
    }

    pub fn gives(&self, out: usize) -> Type {
        self.kind.outs.get(out).map_or(Type::One, |out| out.gives)
    }
}

fn mark_of(code: &str) -> u64 {
    let start = 0xcbf2_9ce4_8422_2325_u64;
    code.split_whitespace()
        .flat_map(|word| word.bytes().chain(*b" "))
        .fold(start, |sum, byte| {
            (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
}

fn round(value: f32) -> f64 {
    let text = format!("{value}");
    text.parse().unwrap_or_default()
}

fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        if letter.is_ascii() {
            out.push(letter);
        } else {
            for half in letter.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\u{half:04x}"));
            }
        }
    }
    out
}

fn floats<const N: usize>(value: &Value) -> Option<[f32; N]> {
    let list = value.as_array().filter(|list| list.len() == N)?;
    let mut out = [0.0; N];
    for (out, value) in out.iter_mut().zip(list) {
        *out = value.as_f64()? as f32;
    }
    out.iter().all(|value| value.is_finite()).then_some(out)
}

pub fn split(text: &str) -> (String, Option<&str>) {
    let mut code = String::with_capacity(text.len());
    let mut graph = None;
    for line in text.lines() {
        match line.strip_prefix(MARK) {
            Some(found) => graph = Some(found),
            None => {
                code.push_str(line);
                code.push('\n');
            }
        }
    }
    (code, graph)
}

impl Graph {
    pub fn read(text: &str) -> Option<(Self, bool)> {
        let (code, graph) = split(text);
        let value: Value = serde_json::from_str(graph?).ok()?;
        let graph = Self::from_value(&value)?;
        let mark = value.get("mark").and_then(Value::as_str);
        Some((graph, mark == Some(&format!("{:x}", mark_of(&code)))))
    }

    pub fn write(&self, code: &str) -> String {
        let mut value = self.to_value();
        value["mark"] = format!("{:x}", mark_of(code)).into();
        format!("{}\n\n{MARK}{}\n", code.trim_end(), plain(&value.to_string()))
    }

    pub fn from_value(value: &Value) -> Option<Self> {
        let mut graph = Self::default();
        for value in value.get("nodes")?.as_array()?.iter().take(MOST) {
            let Some(kind) = value.get("kind").and_then(Value::as_str).and_then(kinds::find) else {
                continue;
            };
            let id = value.get("id").and_then(Value::as_u64)? as u32;
            let text = |key: &str| {
                let text = value.get(key).and_then(Value::as_str);
                text.unwrap_or_default().to_owned()
            };
            let is = |key: &str| value.get(key).and_then(Value::as_bool) == Some(true);
            let pick = kind.picks.iter().position(|(name, _)| *name == text("pick"));
            let own = value.get("values");
            let values = kind.ins.iter().map(|input| {
                let own = own.and_then(|own| own.get(input.name)).and_then(floats::<3>);
                own.unwrap_or(input.usual)
            });
            if graph.node(id).is_none() {
                graph.nodes.push(Node {
                    id,
                    kind,
                    pick: pick.unwrap_or(0),
                    values: values.collect(),
                    at: value.get("at").and_then(floats::<2>).unwrap_or_default(),
                    name: text("name"),
                    code: text("code"),
                    off: is("off"),
                    shut: is("shut"),
                });
            }
        }
        for wire in value.get("wires").and_then(Value::as_array).into_iter().flatten() {
            let end = |key: usize| -> Option<(u32, &str)> {
                Some((wire.get(key)?.as_u64()? as u32, wire.get(key + 1)?.as_str()?))
            };
            let (Some(from), Some(to)) = (end(0), end(2)) else {
                continue;
            };
            let out = graph
                .node(from.0)
                .and_then(|node| node.kind.outs.iter().position(|out| out.name == from.1));
            let into = graph
                .node(to.0)
                .and_then(|node| node.kind.ins.iter().position(|input| input.name == to.1));
            if let (Some(out), Some(into)) = (out, into) {
                graph.connect((from.0, out), (to.0, into));
            }
        }
        for frame in value
            .get("frames")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(rect) = frame.get("rect").and_then(floats::<4>) else {
                continue;
            };
            let text = frame.get("text").and_then(Value::as_str);
            graph.frames.push(Frame {
                rect,
                text: text.unwrap_or_default().to_owned(),
                paint: frame.get("paint").and_then(Value::as_u64).unwrap_or(0) as u8,
            });
        }
        Some(graph)
    }

    pub fn to_value(&self) -> Value {
        let nodes = self.nodes.iter().map(|node| {
            let mut out = json!({
                "id": node.id,
                "kind": node.kind.id,
                "at": node.at.map(|side| f64::from(side.round())),
            });
            if let Some((pick, _)) = node.kind.picks.get(node.pick) {
                out["pick"] = (*pick).into();
            }
            for (input, own) in node.kind.ins.iter().zip(&node.values) {
                if *own != input.usual {
                    out["values"][input.name] = json!(own.map(round));
                }
            }
            for (key, text) in [("name", &node.name), ("code", &node.code)] {
                if !text.is_empty() {
                    out[key] = text.as_str().into();
                }
            }
            for (key, on) in [("off", node.off), ("shut", node.shut)] {
                if on {
                    out[key] = true.into();
                }
            }
            out
        });
        let wires = self.wires.iter().filter_map(|wire| {
            let from = self.node(wire.from.0)?.kind.outs.get(wire.from.1)?.name;
            let to = self.node(wire.to.0)?.kind.ins.get(wire.to.1)?.name;
            Some(json!([wire.from.0, from, wire.to.0, to]))
        });
        let frames = self.frames.iter().map(|frame| {
            json!({
                "rect": frame.rect.map(|side| f64::from(side.round())),
                "text": frame.text,
                "paint": frame.paint,
            })
        });
        json!({
            "nodes": nodes.collect::<Vec<_>>(),
            "wires": wires.collect::<Vec<_>>(),
            "frames": frames.collect::<Vec<_>>(),
        })
    }

    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn node_mut(&mut self, id: u32) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    pub fn output(&self) -> Option<&Node> {
        self.nodes.iter().find(|node| node.kind.id == OUTPUT)
    }

    pub fn add(&mut self, kind: &'static Kind, at: [f32; 2]) -> u32 {
        let id = self.nodes.iter().map(|node| node.id).max().unwrap_or(0) + 1;
        self.nodes.push(Node {
            id,
            kind,
            pick: 0,
            values: kind.ins.iter().map(|input| input.usual).collect(),
            at,
            name: String::new(),
            code: String::new(),
            off: false,
            shut: false,
        });
        id
    }

    pub fn remove(&mut self, ids: &[u32]) {
        let gone = |id: u32| ids.contains(&id);
        self.nodes.retain(|node| !gone(node.id) || node.kind.id == OUTPUT);
        let left: Vec<u32> = self.nodes.iter().map(|node| node.id).collect();
        self.wires
            .retain(|wire| left.contains(&wire.from.0) && left.contains(&wire.to.0));
    }

    pub fn dissolve(&mut self, id: u32) {
        let Some(node) = self.node(id).cloned() else {
            return;
        };
        if let Some(from) = self.through(&node).and_then(|input| self.source(id, input)) {
            let ends: Vec<(u32, usize)> = self
                .wires
                .iter()
                .filter(|wire| wire.from.0 == id)
                .map(|wire| wire.to)
                .collect();
            for to in ends {
                self.connect(from, to);
            }
        }
        self.remove(&[id]);
    }

    pub fn through(&self, node: &Node) -> Option<usize> {
        let wired = |index: &usize| self.source(node.id, *index).is_some();
        let given = node.gives(0);
        let same = |index: &usize| node.kind.ins[*index].wants.kind() == given;
        let count = node.kind.ins.len();
        let found = (0..count).filter(wired).find(same);
        found.or_else(|| (0..count).find(wired))
    }

    pub fn source(&self, id: u32, input: usize) -> Option<(u32, usize)> {
        let wire = self.wires.iter().find(|wire| wire.to == (id, input))?;
        Some(wire.from)
    }

    pub fn depends(&self, id: u32, on: u32) -> bool {
        let mut open = vec![id];
        let mut seen = Vec::new();
        while let Some(id) = open.pop() {
            if id == on {
                return true;
            }
            if !seen.contains(&id) {
                seen.push(id);
                open.extend(
                    self.wires
                        .iter()
                        .filter(|wire| wire.to.0 == id)
                        .map(|wire| wire.from.0),
                );
            }
        }
        false
    }

    pub fn connect(&mut self, from: (u32, usize), to: (u32, usize)) -> bool {
        let known = |(id, index): (u32, usize), out: bool| {
            self.node(id).is_some_and(|node| {
                index
                    < if out {
                        node.kind.outs.len()
                    } else {
                        node.kind.ins.len()
                    }
            })
        };
        if !known(from, true) || !known(to, false) || self.depends(from.0, to.0) {
            return false;
        }
        self.wires.retain(|wire| wire.to != to);
        self.wires.push(Wire { from, to });
        true
    }

    pub fn order(&self) -> Vec<u32> {
        fn visit(graph: &Graph, id: u32, done: &mut Vec<u32>, open: &mut Vec<u32>) {
            if done.contains(&id) || open.contains(&id) {
                return;
            }
            open.push(id);
            if let Some(node) = graph.node(id) {
                for input in 0..node.kind.ins.len() {
                    if let Some((from, _)) = graph.source(id, input) {
                        visit(graph, from, done, open);
                    }
                }
            }
            open.pop();
            done.push(id);
        }
        let mut done = Vec::new();
        for node in &self.nodes {
            visit(self, node.id, &mut done, &mut Vec::new());
        }
        done
    }

    pub fn above(&self, id: u32) -> Vec<u32> {
        let mut order = self.order();
        order.retain(|other| *other != id && self.depends(id, *other));
        order
    }

    pub fn part(&self, ids: &[u32]) -> Self {
        let mut part = self.clone();
        part.nodes
            .retain(|node| ids.contains(&node.id) && node.kind.id != OUTPUT);
        part.wires
            .retain(|wire| ids.contains(&wire.from.0) && ids.contains(&wire.to.0));
        part.wires
            .retain(|wire| part.nodes.iter().any(|node| node.id == wire.to.0));
        part.frames.clear();
        part
    }

    pub fn insert(&mut self, part: &Self, shift: [f32; 2]) -> Vec<u32> {
        let first = self.nodes.iter().map(|node| node.id).max().unwrap_or(0) + 1;
        let mut ids = Vec::new();
        let mut names = Vec::new();
        for node in &part.nodes {
            if node.kind.id == OUTPUT {
                continue;
            }
            let id = first + ids.len() as u32;
            names.push((node.id, id));
            ids.push(id);
            let name = self.free_name(&node.name, id);
            self.nodes.push(Node {
                id,
                name,
                at: [node.at[0] + shift[0], node.at[1] + shift[1]],
                ..node.clone()
            });
        }
        let new = |old: u32| names.iter().find(|(from, _)| *from == old).map(|(_, to)| *to);
        for wire in &part.wires {
            if let (Some(from), Some(to)) = (new(wire.from.0), new(wire.to.0)) {
                self.connect((from, wire.from.1), (to, wire.to.1));
            }
        }
        ids
    }

    pub fn free_name(&self, wanted: &str, own: u32) -> String {
        if wanted.is_empty() {
            return String::new();
        }
        let used = |name: &str| self.nodes.iter().any(|node| node.id != own && node.name == name);
        let stem = wanted.trim_end_matches(|letter: char| letter.is_ascii_digit());
        let mut name = wanted.to_owned();
        let mut count = 2;
        while used(&name) {
            name = format!("{stem}{count}");
            count += 1;
        }
        name
    }
}

pub fn setting_name(wanted: &str, wants: Wants) -> String {
    let mut name: String = wanted
        .trim()
        .to_lowercase()
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                '_'
            }
        })
        .collect();
    while name.contains("__") {
        name = name.replace("__", "_");
    }
    let mut name = name.trim_matches('_').to_owned();
    if name.is_empty() {
        return name;
    }
    if name.starts_with(|letter: char| letter.is_ascii_digit()) {
        name.insert_str(0, "value_");
    }
    if wants == Wants::Color && !name.contains("color") {
        name.push_str("_color");
    }
    let numbered = name.strip_prefix('n').is_some_and(|rest| {
        let digits = rest.trim_start_matches(|letter: char| letter.is_ascii_digit());
        digits.len() < rest.len() && (digits.is_empty() || digits.starts_with('_'))
    });
    if thrust_play::shade::is_taken(&name) || super::library::is_taken(&name) || numbered {
        name.push_str("_value");
    }
    name
}

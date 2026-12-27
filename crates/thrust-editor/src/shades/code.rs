use super::graph::{Graph, Node};
use super::kinds::{BUMP, In, OUTPUT, OWN, Type, WHOLE, Wants};
use super::library;
use std::fmt::Write;

pub const KNOBS: usize = 200;
pub const LINES: u32 = 1000;

#[derive(Default)]
pub struct Preview {
    pub source: String,
    pub knobs: Vec<[f32; 4]>,
    pub round: Vec<u32>,
    pub moves: bool,
}

#[derive(Default)]
struct Knobs {
    live: bool,
    values: Vec<[f32; 4]>,
}

struct Writer<'a> {
    graph: &'a Graph,
    knobs: Knobs,
    extra: String,
    head: String,
    bumps: Vec<u32>,
}

fn number(value: f32) -> String {
    let value = if value.is_finite() { value } else { 0.0 };
    format!("{value:?}")
}

fn literal(value: &[f32]) -> String {
    match value {
        [one] => number(*one),
        many if many.iter().all(|value| *value == many[0]) => {
            format!("vec{}({})", many.len(), number(many[0]))
        }
        many => {
            let parts: Vec<_> = many.iter().map(|value| number(*value)).collect();
            format!("vec{}({})", many.len(), parts.join(", "))
        }
    }
}

fn word(kind: Type) -> &'static str {
    match kind {
        Type::One => "float",
        Type::Two => "vec2",
        Type::Three => "vec3",
    }
}

fn turned(text: String, from: Type, wants: Wants) -> String {
    match (from, wants.kind()) {
        (Type::One, Type::Two) => format!("vec2({text})"),
        (Type::One, Type::Three) => format!("vec3({text})"),
        (Type::Two, Type::One) => format!("({text}.x + {text}.y) * 0.5"),
        (Type::Two, Type::Three) => format!("vec3({text}, 0.0)"),
        (Type::Three, Type::One) => format!("dot({text}, vec3(0.3333333))"),
        (Type::Three, Type::Two) if wants == Wants::Flat => format!("flatAt({text}, dress.normal)"),
        (Type::Three, Type::Two) => format!("{text}.xy"),
        _ => text,
    }
}

fn is_atom(text: &str) -> bool {
    let plain = |letter: char| letter.is_alphanumeric() || matches!(letter, '_' | '.');
    if text.chars().all(plain) {
        return true;
    }
    let Some(open) = text.find('(') else {
        return false;
    };
    if !text[..open].chars().all(plain) || !text.ends_with(')') {
        return false;
    }
    let mut depth = 0;
    for (index, letter) in text.char_indices() {
        match letter {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && index > open {
            return index + 1 == text.len();
        }
    }
    false
}

fn filled(pattern: &str, parts: &[String]) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let end = rest[at..].find('}').map_or(rest.len(), |end| at + end);
        let part = rest[at + 1..end]
            .parse::<usize>()
            .ok()
            .and_then(|index| parts.get(index));
        let part = part.map_or("0.0", String::as_str);
        let whole = at == 0 && end + 1 == pattern.len();
        let after = rest.as_bytes().get(end + 1);
        let inside = rest[..at].ends_with('(') || rest[..at].ends_with(", ");
        let ends = matches!(after, Some(b')' | b','));
        if whole || is_atom(part) || (inside && ends) {
            out.push_str(part);
        } else {
            let _ = write!(out, "({part})");
        }
        rest = rest.get(end + 1..).unwrap_or_default();
    }
    out + rest
}

pub fn variable(id: u32, name: &str) -> String {
    format!("n{id}_{name}")
}

fn is_own(node: &Node) -> bool {
    [OWN, WHOLE].contains(&node.kind.id)
}

fn own_function(node: &Node) -> String {
    if node.kind.id == WHOLE {
        let code = node.code.replace("dressSurface", &format!("whole{}", node.id));
        return format!("{}\n\n", code.trim());
    }
    let gives = if node.pick == 0 { "vec3" } else { "float" };
    let code = node.code.trim();
    let body = if code.is_empty() {
        let usual = if node.pick == 0 { "a" } else { "c" };
        format!("    return {usual};")
    } else if code.contains("return") {
        let lines: Vec<_> = code
            .lines()
            .map(|line| format!("    {line}").trim_end().to_owned())
            .collect();
        lines.join("\n")
    } else {
        format!("    return {gives}({});", code.trim_end_matches(';'))
    };
    format!(
        "{gives} own{}(vec3 a, vec3 b, float c, float d, Dress dress) {{\n{body}\n}}\n\n",
        node.id
    )
}

impl Writer<'_> {
    fn value(&mut self, value: &[f32]) -> String {
        if !self.knobs.live || self.knobs.values.len() >= KNOBS {
            return literal(value);
        }
        let mut whole = [0.0; 4];
        whole[..value.len()].copy_from_slice(value);
        self.knobs.values.push(whole);
        let letters = &"xyz"[..value.len()];
        format!("knobs[{}].{letters}", self.knobs.values.len() - 1)
    }

    fn input(&mut self, node: &Node, index: usize) -> String {
        let input: &In = &node.kind.ins[index];
        if let Some((from, out)) = self.graph.source(node.id, index)
            && let Some(source) = self.graph.node(from)
        {
            let given = source.gives(out);
            let name = if source.is_setting() && !source.name.is_empty() && !self.knobs.live && !source.off {
                source.name.clone()
            } else {
                variable(from, source.kind.outs[out].name)
            };
            return turned(name, given, input.wants);
        }
        match input.wants {
            Wants::Place => "dress.place".into(),
            Wants::Flat => "flatAt(dress.place, dress.normal)".into(),
            Wants::Normal => "dress.normal".into(),
            wants => {
                let count = wants.kind().count();
                let value = node.values.get(index).copied().unwrap_or_default();
                self.value(&value[..count])
            }
        }
    }

    fn uses(&self, node: &Node, out: usize, among: &[u32]) -> bool {
        self.knobs.live
            || self
                .graph
                .wires
                .iter()
                .any(|wire| wire.from == (node.id, out) && among.contains(&wire.to.0))
    }

    fn node(&mut self, id: u32, among: &[u32], body: &mut String) {
        let graph = self.graph;
        let Some(node) = graph.node(id) else {
            return;
        };
        if node.kind.id == OUTPUT
            || (node.is_setting() && !node.name.is_empty() && !self.knobs.live && !node.off)
        {
            return;
        }
        let mut parts: Vec<String> = Vec::new();
        for index in 0..node.kind.ins.len() {
            parts.push(self.input(node, index));
        }
        let through = graph.through(node);
        if node.kind.id == WHOLE && !node.off {
            let _ = writeln!(body, "    Dress look{id}_ = dress;\n    whole{id}(look{id}_);");
        }
        for (index, out) in node.kind.outs.iter().enumerate() {
            if !self.uses(node, index, among) {
                continue;
            }
            let name = variable(id, out.name);
            let code = if node.off {
                match through {
                    Some(input) => {
                        let wants = match out.gives {
                            Type::One => Wants::Number,
                            Type::Two => Wants::Pair,
                            Type::Three => Wants::Vector,
                        };
                        let from = node.kind.ins[input].wants.kind();
                        turned(filled("{0}", &[parts[input].clone()]), from, wants)
                    }
                    None => literal(&[0.0; 3][..out.gives.count()]),
                }
            } else if node.kind.id == BUMP {
                self.bump(node, &parts)
            } else if node.kind.id == WHOLE {
                format!("look{id}_.{}", out.name)
            } else if node.kind.id == OWN {
                let call = format!("own{id}({}, dress)", parts.join(", "));
                match (node.pick, index) {
                    (0, 0) | (1, 1) => call,
                    (0, _) => format!("{call}.x"),
                    _ => format!("vec3({call})"),
                }
            } else {
                let pattern = match node.kind.picks.get(node.pick) {
                    Some((_, picked)) if out.code.is_empty() => picked,
                    _ => out.code,
                };
                filled(pattern, &parts)
            };
            let _ = writeln!(body, "    {} {name} = {code};", word(out.gives));
        }
    }

    fn bump(&mut self, node: &Node, parts: &[String]) -> String {
        let normal = &parts[3];
        if self.graph.source(node.id, 0).is_none() {
            return normal.clone();
        }
        let id = node.id;
        let call = format!("bump{id}(dress, {normal}, {}, {})", parts[1], parts[2]);
        if self.bumps.contains(&id) {
            return call;
        }
        self.bumps.push(id);
        let above = {
            let from = self.graph.source(node.id, 0).map_or(0, |(from, _)| from);
            let mut above = self.graph.above(from);
            above.push(from);
            above
        };
        let mut body = String::new();
        let mut among = above.clone();
        among.push(node.id);
        for id in &above {
            self.node(*id, &among, &mut body);
        }
        let height = self.input(node, 0);
        let _ = write!(
            self.extra,
            "float height{id}(Dress dress, vec3 shift_) {{\n    dress.place += shift_;\n{body}    return {height};\n}}\n\n"
        );
        let _ = write!(
            self.extra,
            "vec3 bump{id}(Dress dress, vec3 normal_, float strength_, float step_) {{
    float size_ = max(step_, 0.0001);
    float here_ = height{id}(dress, vec3(0.0));
    vec3 slope_ = vec3(
        height{id}(dress, vec3(size_, 0.0, 0.0)) - here_,
        height{id}(dress, vec3(0.0, size_, 0.0)) - here_,
        height{id}(dress, vec3(0.0, 0.0, size_)) - here_) / size_;
    slope_ -= normal_ * dot(slope_, normal_);
    return normalize(normal_ - slope_ * strength_ * 0.1);
}}\n\n"
        );
        call
    }

    fn output(&mut self, node: &Node) -> String {
        let mut out = String::new();
        let parts: Vec<String> = (0..node.kind.ins.len())
            .map(|index| self.input(node, index))
            .collect();
        for (index, input) in node.kind.ins.iter().enumerate() {
            let wired = self.graph.source(node.id, index).is_some();
            let own = node.values[index] != input.usual;
            let code = match input.name {
                "power" => continue,
                "glow" if !wired && !own => continue,
                "glow" => filled("{0} * {1}", &[parts[index].clone(), parts[index + 1].clone()]),
                "shade" if !wired && !own => continue,
                "normal" if !wired => continue,
                "normal" => filled("normalize({0})", &[parts[index].clone()]),
                "roughness" => filled("clamp({0}, 0.02, 1.0)", &[parts[index].clone()]),
                "metal" => filled("clamp({0}, 0.0, 1.0)", &[parts[index].clone()]),
                _ => parts[index].clone(),
            };
            let _ = writeln!(out, "    dress.{} = {code};", input.name);
        }
        out
    }
}

pub fn build(graph: &Graph) -> String {
    let mut writer = Writer {
        graph,
        knobs: Knobs::default(),
        extra: String::new(),
        head: String::new(),
        bumps: Vec::new(),
    };
    let output = graph.output();
    let above = output.map(|output| graph.above(output.id)).unwrap_or_default();
    for node in graph
        .nodes
        .iter()
        .filter(|node| node.is_setting() && !node.name.is_empty())
    {
        let count = node.gives(0).count();
        let _ = writeln!(
            writer.head,
            "uniform {} {} = {};",
            word(node.gives(0)),
            node.name,
            literal(&node.values[0][..count])
        );
    }
    let mut among = above.clone();
    among.extend(output.map(|output| output.id));
    let mut body = String::new();
    let mut own = String::new();
    for id in &above {
        writer.node(*id, &among, &mut body);
        if let Some(node) = graph.node(*id).filter(|node| is_own(node) && !node.off) {
            own.push_str(&own_function(node));
        }
    }
    let last = output.map(|output| writer.output(output)).unwrap_or_default();
    let main = format!("void dressSurface(inout Dress dress) {{\n{body}{last}}}\n");
    let code = format!("{own}{}{main}", writer.extra);
    let gap = if writer.head.is_empty() { "" } else { "\n" };
    format!("{}{gap}{}{code}", writer.head, library::needed(&code))
}

pub fn preview(graph: &Graph) -> Preview {
    let mut writer = Writer {
        graph,
        knobs: Knobs {
            live: true,
            values: Vec::new(),
        },
        extra: String::new(),
        head: String::new(),
        bumps: Vec::new(),
    };
    let order = graph.order();
    let mut names = String::new();
    for node in graph
        .nodes
        .iter()
        .filter(|node| node.is_setting() && !node.name.is_empty())
    {
        let count = node.gives(0).count();
        let place = writer.value(&node.values[0][..count]);
        let _ = writeln!(names, "#define {} {place}", node.name);
    }
    let (mut body, mut own) = (String::new(), String::new());
    let mut round: Vec<u32> = Vec::new();
    for id in &order {
        let Some(node) = graph.node(*id) else {
            continue;
        };
        if node.kind.id == OUTPUT {
            continue;
        }
        if is_own(node) {
            let _ = write!(own, "#line {}\n{}#line 1\n", id * LINES + 1, own_function(node));
        }
        let from_round = (0..node.kind.ins.len())
            .filter_map(|input| graph.source(*id, input))
            .any(|(from, _)| round.contains(&from));
        if node.kind.round || from_round {
            round.push(*id);
        }
        writer.node(*id, &order, &mut body);
        let Some(out) = node.kind.outs.first() else {
            continue;
        };
        let name = variable(*id, out.name);
        let shown = match (out.gives, out.name) {
            (Type::One, _) => format!("vec4(vec3({name}), 0.0)"),
            (Type::Two, _) => format!("vec4(fract({name}), 0.0, 0.0)"),
            (_, "color") => format!("vec4({name}, 1.0)"),
            (_, "normal" | "view" | "vector") => format!("vec4({name} * 0.5 + vec3(0.5), 0.0)"),
            _ => format!("vec4(fract({name}), 0.0)"),
        };
        let _ = writeln!(body, "    if (pick == {id}) {{ return {shown}; }}");
    }
    let last = graph
        .output()
        .map(|output| writer.output(output))
        .unwrap_or_default();
    let code = format!(
        "{own}{}vec4 lookAt(inout Dress dress, int pick) {{\n{body}{last}    return vec4(dress.color, 1.0);\n}}\n",
        writer.extra
    );
    let moves = code.contains(".time");
    Preview {
        source: format!("{}{names}{code}", library::needed(&code)),
        knobs: writer.knobs.values,
        round,
        moves,
    }
}

use super::graph::Graph;
use super::kinds::{self, OUTPUT, WHOLE};
use super::tidy::arrange;
use thrust_play::shade::Shade;

struct Maker {
    graph: Graph,
    output: u32,
}

impl Maker {
    fn new() -> Self {
        let mut graph = Graph::default();
        let output = kinds::find(OUTPUT).map_or(0, |kind| graph.add(kind, [0.0; 2]));
        Self { graph, output }
    }

    fn node(&mut self, kind: &str, pick: &str, values: &[(&str, [f32; 3])]) -> u32 {
        let Some(kind) = kinds::find(kind) else {
            return 0;
        };
        let id = self.graph.add(kind, [0.0; 2]);
        if let Some(node) = self.graph.node_mut(id) {
            node.pick = kind.picks.iter().position(|(name, _)| *name == pick).unwrap_or(0);
            for (name, value) in values {
                if let Some(index) = kind.ins.iter().position(|input| input.name == *name) {
                    node.values[index] = *value;
                }
            }
        }
        id
    }

    fn setting(&mut self, kind: &str, name: &str, value: [f32; 3]) -> u32 {
        let id = self.node(kind, "", &[]);
        if let Some(node) = self.graph.node_mut(id) {
            name.clone_into(&mut node.name);
            node.values[0] = value;
        }
        id
    }

    fn join(&mut self, (from, out): (u32, &str), (to, input): (u32, &str)) {
        let out = self
            .graph
            .node(from)
            .and_then(|node| node.kind.outs.iter().position(|own| own.name == out));
        let input = self
            .graph
            .node(to)
            .and_then(|node| node.kind.ins.iter().position(|own| own.name == input));
        if let (Some(out), Some(input)) = (out, input) {
            self.graph.connect((from, out), (to, input));
        }
    }

    fn done(mut self) -> Graph {
        arrange(&mut self.graph, &[]);
        self.graph
    }
}

fn plain() -> Graph {
    let mut own = Maker::new();
    let output = own.output;
    let from = own.node("material", "", &[]);
    for name in ["color", "roughness", "metal"] {
        own.join((from, name), (output, name));
    }
    own.done()
}

fn wall() -> Graph {
    let mut own = Maker::new();
    let output = own.output;
    let bricks = own.node("bricks", "", &[("scale", [2.0; 3]), ("gap", [0.08; 3])]);
    let first = own.setting("paint", "brick_color", [0.42, 0.13, 0.07]);
    let hue = own.node("hue", "", &[]);
    let bright = own.node("range", "", &[("low", [0.55; 3]), ("high", [1.25; 3])]);
    let mortar = own.node("paint", "", &[("color", [0.45, 0.42, 0.38])]);
    let mix = own.node("mix", "plain", &[]);
    let dirt = own.node("noise", "", &[("scale", [9.0; 3]), ("detail", [4.0; 3])]);
    let shade = own.node("mix", "overlay", &[("amount", [0.6; 3])]);
    let height = own.node("math", "subtract", &[]);
    let rough = own.node("math", "multiply", &[("b", [0.25; 3])]);
    let bump = own.node("bump", "", &[("strength", [1.2; 3])]);
    own.join((bricks, "random"), (bright, "value"));
    own.join((bright, "value"), (hue, "bright"));
    own.join((first, "color"), (hue, "color"));
    own.join((bricks, "brick"), (mix, "amount"));
    own.join((mortar, "color"), (mix, "a"));
    own.join((hue, "color"), (mix, "b"));
    own.join((mix, "color"), (shade, "a"));
    own.join((dirt, "value"), (shade, "b"));
    own.join((dirt, "value"), (rough, "a"));
    own.join((bricks, "height"), (height, "a"));
    own.join((rough, "value"), (height, "b"));
    own.join((height, "value"), (bump, "height"));
    own.join((shade, "color"), (output, "color"));
    own.join((bump, "normal"), (output, "normal"));
    if let Some(node) = own.graph.node_mut(output) {
        node.values[1] = [0.85; 3];
    }
    own.done()
}

fn magma() -> Graph {
    let mut own = Maker::new();
    let output = own.output;
    let speed = own.setting("number", "speed", [0.15; 3]);
    let time = own.node("time", "", &[]);
    let shift = own.node("join", "", &[]);
    let place = own.node("move", "", &[]);
    let warp = own.node("warp", "", &[("strength", [0.35; 3]), ("scale", [1.6; 3])]);
    let cells = own.node("cells", "", &[("scale", [1.8; 3])]);
    let crack = own.node("edge", "", &[("where", [0.12; 3]), ("soft", [0.1; 3])]);
    let hot = own.node("invert", "", &[]);
    let colors = own.node(
        "colors",
        "smooth",
        &[
            ("first", [0.0; 3]),
            ("second", [0.5, 0.03, 0.0]),
            ("third", [1.0, 0.25, 0.02]),
            ("fourth", [1.0, 0.75, 0.25]),
        ],
    );
    let power = own.setting("number", "power", [4.0; 3]);
    let stone = own.node("noise", "", &[("scale", [6.0; 3]), ("detail", [5.0; 3])]);
    let dark = own.node(
        "mix",
        "plain",
        &[("a", [0.012, 0.01, 0.01]), ("b", [0.07, 0.055, 0.05])],
    );
    let bump = own.node("bump", "", &[("strength", [1.5; 3])]);
    own.join((speed, "value"), (time, "speed"));
    own.join((time, "time"), (shift, "y"));
    own.join((shift, "vector"), (place, "move"));
    own.join((place, "at"), (warp, "at"));
    own.join((warp, "at"), (cells, "at"));
    own.join((cells, "edge"), (crack, "value"));
    own.join((crack, "value"), (hot, "value"));
    own.join((hot, "value"), (colors, "value"));
    own.join((colors, "color"), (output, "glow"));
    own.join((power, "value"), (output, "power"));
    own.join((stone, "value"), (dark, "amount"));
    own.join((dark, "color"), (output, "color"));
    own.join((stone, "value"), (bump, "height"));
    own.join((bump, "normal"), (output, "normal"));
    if let Some(node) = own.graph.node_mut(output) {
        node.values[1] = [0.75; 3];
    }
    own.done()
}

fn hologram() -> Graph {
    let mut own = Maker::new();
    let output = own.output;
    let color = own.setting("paint", "light_color", [0.08, 0.6, 1.0]);
    let time = own.node("time", "", &[("speed", [0.4; 3])]);
    let lines = own.node("waves", "up", &[("scale", [9.0; 3])]);
    let sharp = own.node("math", "power", &[("b", [4.0; 3])]);
    let rim = own.node("rim", "", &[("power", [2.5; 3])]);
    let both = own.node("math", "add", &[]);
    let glow = own.node("mix", "plain", &[("a", [0.0; 3])]);
    own.join((time, "time"), (lines, "shift"));
    own.join((lines, "value"), (sharp, "a"));
    own.join((sharp, "value"), (both, "a"));
    own.join((rim, "rim"), (both, "b"));
    own.join((both, "value"), (glow, "amount"));
    own.join((color, "color"), (glow, "b"));
    own.join((glow, "color"), (output, "glow"));
    if let Some(node) = own.graph.node_mut(output) {
        node.values[0] = [0.01, 0.015, 0.03];
        node.values[1] = [0.2; 3];
        node.values[4] = [2.5; 3];
    }
    own.done()
}

pub fn is_recipe(name: &str) -> bool {
    crate::project::DRAWN.contains(&name)
}

pub fn start(name: &str) -> Graph {
    match name {
        "wall" => wall(),
        "magma" => magma(),
        "hologram" => hologram(),
        _ => plain(),
    }
}

pub fn wrapped(text: &str) -> Option<Graph> {
    let (text, _) = super::graph::split(text);
    let shade = Shade::read(&text).ok()?;
    let mut own = Maker::new();
    let output = own.output;
    let mut code = String::new();
    for line in text.lines() {
        let wide = line.trim_start().starts_with("uniform vec4");
        if line.split_whitespace().next() == Some("uniform") && !wide {
            continue;
        }
        code.push_str(line);
        code.push('\n');
    }
    for dial in &shade.dials {
        let kind = match dial.usual.len() {
            1 => "number",
            2 => "pair",
            3 if dial.name.contains("color") => "paint",
            3 => "arrow",
            _ => continue,
        };
        let mut value = [dial.usual[0]; 3];
        value[..dial.usual.len()].copy_from_slice(&dial.usual);
        own.setting(kind, &dial.name, value);
    }
    let whole = own.node(WHOLE, "", &[]);
    code.trim().clone_into(&mut own.graph.node_mut(whole)?.code);
    for name in ["color", "roughness", "metal", "glow", "shade", "normal"] {
        own.join((whole, name), (output, name));
    }
    Some(own.done())
}

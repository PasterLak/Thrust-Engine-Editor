pub mod catalog;
mod make;
pub mod model;
mod states;

pub use catalog::{Form, Group, KEYS, KINDS, Kind, Slot, Type, find};
use make::Maker;
pub use make::{color, decimal_of, field, type_of};
pub use model::{
    Block, Fill, MOST_INPUTS, Note, Program, Seat, Stack, Variable, inputs_of, pairs, type_name,
};
pub use states::{States, Step, Walk};
use std::fmt::Write;

fn rust_type(kind: Type) -> &'static str {
    match kind {
        Type::Number => "f32",
        Type::Text => "String",
        Type::Flag => "bool",
        Type::List => "Vec<String>",
    }
}

fn start(variable: &Variable) -> String {
    let given = format!("{:?}.to_owned()", variable.start);
    match variable.kind {
        Type::Number => {
            let value = variable.start.trim().parse::<f32>().ok();
            format!("{:?}", value.filter(|value| value.is_finite()).unwrap_or(0.0))
        }
        Type::Text => given,
        Type::Flag => matches!(variable.start.as_str(), "yes" | "true").to_string(),
        Type::List => format!("::thrust_play::blocks::list({:?})", variable.start),
    }
}

fn structure(name: &str, how: &str, variables: &[&Variable], more: [&str; 2]) -> String {
    let mut out = format!("pub struct {name} {{\n");
    for variable in variables {
        let _ = writeln!(
            out,
            "    pub {}: {},",
            field(&variable.name),
            rust_type(variable.kind)
        );
    }
    let _ = write!(out, "{}}}\n::thrust_play::{how}!({name} {{\n", more[0]);
    for variable in variables {
        let _ = writeln!(out, "    {}: {},", field(&variable.name), start(variable));
    }
    let _ = writeln!(out, "{}}});", more[1]);
    out
}

pub fn part_name(file: &str) -> String {
    let words = file.split(|letter: char| !letter.is_alphanumeric());
    let name: String = words.map(crate::shapes::pascal).collect();
    if name.starts_with(char::is_alphabetic) {
        name
    } else {
        format!("Blocks{name}")
    }
}

pub fn shared(programs: &[&Program]) -> Result<String, String> {
    let mut all: Vec<&Variable> = Vec::new();
    for variable in programs
        .iter()
        .flat_map(|program| &program.variables)
        .filter(|own| own.shared)
    {
        match all
            .iter()
            .find(|known| field(&known.name) == field(&variable.name))
        {
            Some(known) if known.kind != variable.kind => {
                return Err(format!(
                    "`{}` is a {} here and a {} in another script",
                    variable.name,
                    type_name(variable.kind),
                    type_name(known.kind)
                ));
            }
            Some(_) => {}
            None => all.push(variable),
        }
    }
    if all.is_empty() {
        return Ok("pub struct Everyone;\n::thrust_play::resource!(Everyone);\n".into());
    }
    Ok(structure("Everyone", "resource", &all, ["", ""]))
}

fn number_of(text: &str) -> u32 {
    text.bytes()
        .fold(0x811C_9DC5, |hash: u32, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        })
        .max(1)
}

pub fn mark(program: &Program) -> u32 {
    let flows: Vec<_> = program.flows().map(|stack| &stack.blocks).collect();
    let own: Vec<_> = program
        .stacks
        .iter()
        .filter(|stack| {
            let head = stack.blocks.first();
            head.is_some_and(|head| head.is.id == "define")
        })
        .map(|stack| &stack.blocks)
        .collect();
    number_of(&format!("{flows:?}{own:?}"))
}

pub fn rust(name: &str, program: &Program) -> String {
    let program = &program.placed();
    let own: Vec<_> = program
        .variables
        .iter()
        .filter(|variable| !variable.shared)
        .collect();
    let mut out = String::from("use ::thrust_play::blocks::{self, Flow, Me, Memory, Program};\n");
    let hidden = ["    pub memory: Memory,\n", "    memory: Memory::default(),\n"];
    out.push_str(&structure(name, "part", &own, hidden));
    let maker = Maker::new(program);
    let (mut steps, mut flows) = (String::new(), String::new());
    let mut count = 0;
    for stack in program.flows() {
        let (event, states) = (maker.event(&stack.blocks[0]), maker.stack(&stack.blocks[1..]));
        let _ = writeln!(steps, "        self.flow_{count}(all, me, &mut flows[{count}]);");
        let _ = writeln!(
            flows,
            "    fn flow_{count}(&mut self, all: &mut super::everyone::Everyone, me: &mut Me, flow: &mut Flow) {{\n        if {event} {{ flow.start(); }}\n        let mut turns = 0;\n        while !me.gone && turns < blocks::TURNS {{\n            turns += 1;\n            match flow.at {{"
        );
        for (index, state) in states.iter().enumerate() {
            let _ = writeln!(flows, "{} => {{\n{state}}}", index + 1);
        }
        flows.push_str("_ => return,\n            }\n        }\n    }\n");
        count += 1;
    }
    let _ = write!(
        out,
        "impl {name} {{\n{flows}}}\nimpl Program for {name} {{\n    type Shared = super::everyone::Everyone;\n    const CODE: u32 = {};\n    const FLOWS: usize = {count};\n    fn memory(&mut self) -> &mut Memory {{ &mut self.memory }}\n    fn step(&mut self, all: &mut Self::Shared, me: &mut Me, flows: &mut [Flow]) {{\n        let _ = (&*all, &*me, &*flows);\n{steps}    }}\n}}\npub fn run(mut commands: ::thrust_play::ecs::Commands) {{\n    commands.run(|world| blocks::run::<{name}>(world, super::COPIES));\n}}\n",
        number_of(&flows)
    );
    out
}

fn own_name(block: &Block) -> String {
    match block.slots.first() {
        Some(Fill::Plain(name)) => field(name),
        _ => String::new(),
    }
}

pub fn running(program: &Program, flow: usize, at: usize) -> Option<&Block> {
    let stack = program.flows().nth(flow)?;
    Walk::over(program, &stack.blocks[1..]).running(at)
}

pub fn pretty(program: &Program) -> String {
    let mut maker = Maker::new(program);
    maker.plain = true;
    let mut out = String::new();
    for variable in &program.variables {
        let shared = if variable.shared {
            "   // shared by everyone"
        } else {
            ""
        };
        let (name, kind) = (field(&variable.name), rust_type(variable.kind));
        let _ = writeln!(out, "let mut {name}: {kind} = {};{shared}", start(variable));
    }
    for stack in &program.stacks {
        let Some(head) = stack.blocks.first().filter(|head| head.is.form == Form::Event) else {
            continue;
        };
        let words = match head.is.id {
            "define" => {
                let inputs = program.inputs(&match &head.slots[0] {
                    Fill::Plain(name) => name.clone(),
                    Fill::Block(_) => String::new(),
                });
                let inputs: Vec<_> = inputs.iter().map(|name| field(name)).collect();
                format!("fn {}({})", own_name(head), inputs.join(", "))
            }
            _ => format!("when {}", maker.event(head)),
        };
        let _ = writeln!(out, "\n{words} {{");
        maker.pretty(&stack.blocks[1..], 1, &mut out);
        out.push_str("}\n");
    }
    let mut text = out.trim_start().to_owned();
    for (long, short) in [
        ("::thrust_play::", ""),
        ("self.", ""),
        ("all.", ""),
        ("blocks::", ""),
        (".to_owned()", ""),
        (".clone()", ""),
        ("(*", "("),
        ("== *", "== "),
        ("flow.turned", "just_became"),
    ] {
        text = text.replace(long, short);
    }
    text
}

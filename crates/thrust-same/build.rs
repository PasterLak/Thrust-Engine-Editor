use serde_json::{Value, json};
use std::path::Path;
use std::{env, fs, io};
use thrust_play_build::blocks::{Block, Fill, Form, KINDS, Kind, Program, Slot, Stack, Type, Variable, find};

const TOGETHER: usize = 4;

fn plain(id: &str, slots: &[&str]) -> Option<Block> {
    let mut block = Block::new(find(id)?);
    for (slot, text) in block.slots.iter_mut().zip(slots) {
        *slot = Fill::Plain((*text).to_owned());
    }
    Some(block)
}

fn filled(kind: &'static Kind) -> Block {
    let mut block = Block::new(kind);
    for (slot, fill) in kind.slots.iter().zip(&mut block.slots) {
        let text = match slot {
            Slot::Variable => "seen",
            Slot::List => "items",
            Slot::Thing("") => "Other",
            _ => continue,
        };
        *fill = Fill::Plain(text.to_owned());
    }
    for arm in &mut block.arms {
        arm.extend(plain("change_x", &["0.1"]));
    }
    block
}

fn stack(blocks: impl IntoIterator<Item = Option<Block>>) -> Stack {
    Stack {
        at: [0.0; 2],
        blocks: blocks.into_iter().flatten().collect(),
    }
}

fn tried(kind: &'static Kind) -> Stack {
    let start = || plain("when_start", &[]);
    match kind.form {
        Form::Event => stack([Some(filled(kind)), plain("change", &["seen", "1"])]),
        Form::Action | Form::Wrap(_) | Form::End => stack([
            start(),
            plain("list_add", &["7", "items"]),
            Some(filled(kind)),
            plain("change_y", &["0.2"]),
        ]),
        Form::Value(_) => {
            let mut set = plain("set", &["words", ""]);
            if let Some(set) = &mut set {
                set.slots[1] = Fill::Block(Box::new(filled(kind)));
            }
            let mut around = plain("forever", &[]);
            if let Some(around) = &mut around {
                around.arms[0].extend(set);
            }
            stack([start(), around])
        }
    }
}

fn variables() -> Vec<Variable> {
    let one = |name: &str, kind, start: &str| Variable {
        name: name.into(),
        kind,
        start: start.into(),
        shared: false,
    };
    vec![
        one("seen", Type::Number, "1"),
        one("words", Type::Text, ""),
        one("items", Type::List, ""),
    ]
}

fn mixed() -> Value {
    let number = |id: &str, one: Value, two: Value| json!({ "is": id, "slots": [one, two] });
    let given = |id: &str| json!({ "is": id });
    let input = |name: &str| json!({ "is": "given", "slots": [name] });
    let count = json!({ "is": "variable", "slots": ["count"] });
    let set = |name: &str, value: Value| json!({ "is": "set", "slots": [name, value] });
    let more = |by: &str| json!({ "is": "change", "slots": ["count", by] });
    let wait = |time: &str| json!({ "is": "wait", "slots": [time] });
    json!({
        "variables": [
            { "name": "count", "kind": "number", "start": "0" }, { "name": "told", "kind": "text", "start": "" },
            { "name": "sure", "kind": "yes or no", "start": "false" }, { "name": "all", "kind": "list", "start": "" },
        ],
        "stacks": [
            { "blocks": [given("when_start"), { "is": "repeat", "slots": ["3"], "arms": [[
                { "is": "repeat", "slots": ["2"], "arms": [[more("1"), wait("0.05")]] },
                { "is": "if_else", "slots": [number("less", count.clone(), json!("4"))], "arms": [
                    [set("told", number("join", json!("n"), count.clone()))], [set("sure", json!("true"))]] },
                { "is": "list_add", "slots": [count.clone(), "all"] },
            ]] },
            { "is": "do_with", "slots": ["add up", "4", count.clone()] },
            { "is": "at_once", "slots": ["5"], "arms": [[more("0.5")]] },
            { "is": "repeat_until", "slots": [number("more", count.clone(), json!("30"))], "arms": [[more("3")]] },
            { "is": "wait_until", "slots": [number("more", given("time"), json!("1"))] },
            set("told", number("letter", json!("2"), json!("hello"))),
            { "is": "list_replace", "slots": ["1", "all", "x"] }, { "is": "list_remove", "slots": ["9", "all"] },
            set("count", number("divide", json!("1"), json!("0"))),
            set("count", number("add", json!("two"), json!("2.5"))), given("stop"), more("100")] },
            { "blocks": [{ "is": "define", "slots": ["add up"] },
                { "is": "change", "slots": ["count", number("multiply", given("given_a"), given("given_b"))] },
                { "is": "if", "slots": [number("more", given("given_a"), json!("1"))], "arms": [[
                    { "is": "do_with", "slots": ["add up", number("subtract", given("given_a"), json!("1")), "1"] }]] },
                wait("0.02"), given("back"), more("1000")] },
            { "blocks": [given("when_start"), { "is": "do", "slots": ["mix", "7", "2", count.clone()] },
                { "is": "do", "slots": ["bare"] }] },
            { "blocks": [{ "is": "define", "slots": ["mix", "How Many, size, type"] },
                { "is": "repeat", "slots": [input("size")], "arms": [[
                    { "is": "change", "slots": ["count", number("subtract", input("How Many"), input("type"))] },
                    { "is": "do", "slots": ["add up", input("size"), input("How Many")] }]] },
                { "is": "change", "slots": ["count", input("nobody")] }] },
            { "blocks": [{ "is": "define", "slots": ["bare", ""] }, { "is": "repeat", "slots": ["2"], "arms": [[more("7")]] }] },
            { "blocks": [{ "is": "when_true", "slots": [number("more", count.clone(), json!("5"))] },
                { "is": "send", "slots": ["go"] }, { "is": "forever", "arms": [[{ "is": "turn_right", "slots": ["3"] }]] }] },
            { "blocks": [{ "is": "when_hear", "slots": ["go"] }, { "is": "glide", "slots": ["0.5", "3", "4"] },
                { "is": "say_for", "slots": [number("join", json!("at "), given("x")), "0.2"] }] },
        ],
    })
}

fn paths() -> Value {
    let read = |id: &str, path: &str| json!({ "is": id, "slots": [path] });
    let set = |name: &str, value: Value| json!({ "is": "set", "slots": [name, value] });
    let put = |path: &str, value: &str| json!({ "is": "put_value", "slots": [path, value] });
    json!({
        "variables": [
            { "name": "count", "kind": "number", "start": "0" }, { "name": "told", "kind": "text", "start": "" },
            { "name": "sure", "kind": "yes or no", "start": "false" }, { "name": "words", "kind": "text", "start": "" },
            { "name": "coins", "kind": "number", "start": "1", "shared": true },
        ],
        "stacks": [{ "blocks": [
            { "is": "when_start" }, set("count", json!("5")), set("told", read("value_at", "Paths.count")),
            put("my.Paths.count", "7"), { "is": "change", "slots": ["count", "1"] },
            { "is": "change", "slots": ["coins", "2"] }, set("words", read("value_at", "coins")),
            put("coins", "9"), { "is": "change", "slots": ["coins", "1"] },
            set("words", json!({ "is": "join", "slots": [{ "is": "variable", "slots": ["words"] }, read("value_at", "coins")] })),
            set("sure", read("is_on", "Paths.Paths.count")),
        ] }],
    })
}

fn main() -> io::Result<()> {
    let root = Path::new(&env::var("OUT_DIR").unwrap_or_default()).join("project");
    let scripts = root.join("scripts");
    let _ = fs::remove_dir_all(&scripts);
    fs::create_dir_all(&scripts)?;
    for (index, kinds) in KINDS.chunks(TOGETHER).enumerate() {
        let mut stacks: Vec<_> = kinds.iter().map(tried).collect();
        if !kinds.iter().any(|kind| kind.id == "define") {
            stacks.push(stack([plain("define", &["dance"]), plain("change_z", &["0.3"])]));
        }
        let program = Program {
            variables: variables(),
            stacks,
            notes: Vec::new(),
        };
        fs::write(scripts.join(format!("group_{index:02}.blocks")), program.show())?;
    }
    fs::write(scripts.join("mixed.blocks"), mixed().to_string())?;
    fs::write(scripts.join("paths.blocks"), paths().to_string())?;
    println!("cargo::rustc-env=SAME_PROJECT={}", root.display());
    thrust_play_build::scan(&scripts.to_string_lossy())
}

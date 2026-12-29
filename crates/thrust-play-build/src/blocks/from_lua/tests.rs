#![cfg(test)]
#![allow(clippy::unwrap_used)]
use super::super::to_lua::to_lua;
use super::super::{Form, KINDS, part_name};
use super::*;
use std::path::Path;

fn scripts(end: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let folders = ["templates", "tests/templates"].map(|folder| root.join(folder));
    let mut all = Vec::new();
    for folder in folders
        .iter()
        .flat_map(|folder| std::fs::read_dir(folder).unwrap())
    {
        let scripts = std::fs::read_dir(folder.unwrap().path().join("scripts"));
        for file in scripts.into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_some_and(|own| own == end) {
                let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                all.push((name, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    assert!(all.len() > 4, "{end}");
    all
}

fn shapes(program: &Program) -> Vec<Vec<Block>> {
    program.stacks.iter().map(|stack| stack.blocks.clone()).collect()
}

fn right(name: &str, text: &str) {
    let module = name.replace('-', "_");
    let found = crate::lua::read(&[(&module, text)]);
    let known = found
        .as_ref()
        .err()
        .is_some_and(|(_, trouble)| trouble.text.contains("there is no script"));
    assert!(found.is_ok() || known, "{name}: {found:?}\n{text}");
}

#[test]
fn blocks_of_every_template_come_back_from_lua() {
    for (name, text) in scripts("blocks") {
        let program = Program::read(&text).unwrap();
        let told = to_lua(&part_name(&name), &program);
        right(&name, &told.text);
        let back = from_lua(&told.text).unwrap();
        assert_eq!(back.pieces, 0, "{}", told.text);
        let again = to_lua(&part_name(&name), &back.program);
        assert_eq!(again.text, told.text);
        assert_eq!(
            back.program.stacks.len(),
            program.flows().count() + defined(&program)
        );
    }
}

#[test]
fn talks_come_back_from_lua() {
    for id in ["tell", "ask_two", "ask_three"] {
        let mut asks = made(id, Vec::new());
        for arm in &mut asks.arms {
            arm.push(made("tell", Vec::new()));
        }
        let mut program = Program::default();
        program.stacks.push(Stack {
            at: [0.0; 2],
            blocks: vec![made("when_start", Vec::new()), asks, made("jump", Vec::new())],
        });
        let told = to_lua("Talker", &program);
        right("talker", &told.text);
        let back = from_lua(&told.text).unwrap();
        assert_eq!(shapes(&back.program), shapes(&program), "{}", told.text);
        assert_eq!((back.pieces, back.program.variables.len()), (0, 0));
    }
}

fn defined(program: &Program) -> usize {
    let heads = program.stacks.iter().filter_map(|stack| stack.blocks.first());
    heads.filter(|head| head.is.id == "define").count()
}

#[test]
fn every_block_goes_to_lua_and_comes_back() {
    let mut program = Program::default();
    let variable = |name: &str, kind: Type| Variable {
        name: name.into(),
        kind,
        start: String::new(),
        shared: false,
    };
    program.variables = vec![
        variable("n", Type::Number),
        variable("names", Type::List),
        variable("said", Type::Text),
        variable("on", Type::Flag),
    ];
    for kind in KINDS
        .iter()
        .filter(|kind| !kind.id.starts_with("lua") && kind.id != "given")
    {
        let mut block = Block::new(kind);
        for (slot, fill) in kind.slots.iter().zip(&mut block.slots) {
            match slot {
                super::super::Slot::Variable => *fill = said("n"),
                super::super::Slot::List => *fill = said("names"),
                super::super::Slot::Flag => {
                    *fill = Fill::Block(Box::new(made("grounded", Vec::new())));
                }
                super::super::Slot::Color(_) => *fill = said("#ff8040"),
                _ => {}
            }
        }
        let blocks = match kind.form {
            Form::Event => vec![block],
            Form::Value(Type::Flag) => vec![
                made("when_start", Vec::new()),
                made("set", vec![said("on"), Fill::Block(Box::new(block))]),
            ],
            Form::Value(Type::Text) if kind.id != "variable" => vec![
                made("when_start", Vec::new()),
                made("write", vec![Fill::Block(Box::new(block))]),
            ],
            Form::Value(_) => vec![
                made("when_start", Vec::new()),
                made("set", vec![said("n"), Fill::Block(Box::new(block))]),
            ],
            _ if kind.id == "back" => vec![made("define", vec![said("dance"), said("")]), block],
            _ => vec![made("when_start", Vec::new()), block],
        };
        program.stacks = vec![Stack { at: [0.0; 2], blocks }];
        if kind.id == "do" {
            let blocks = vec![made("define", vec![said("dance"), said("")])];
            program.stacks.push(Stack { at: [0.0; 2], blocks });
        }
        let told = to_lua("Cat", &program).text;
        right("cat", &told);
        let back = from_lua(&told).unwrap();
        assert_eq!(back.pieces, 0, "{}\n{told}", kind.id);
        let shown = to_lua("Cat", &back.program).text;
        assert_eq!(shown, told, "{}", kind.id);
        let same = shapes(&back.program) == shapes(&program);
        assert!(
            same || matches!(kind.id, "same" | "repeat_until"),
            "{}\n{told}",
            kind.id
        );
    }
}

#[test]
fn lua_of_every_template_becomes_blocks_and_stays_right() {
    let (mut pieces, mut blocks) = (0, 0);
    for (name, text) in scripts("lua") {
        let Ok(turned) = from_lua(&text) else {
            assert!(!text.contains("= part"), "{name}");
            continue;
        };
        let part = part_name(&name);
        let told = to_lua(&part, &turned.program);
        right(&name, &told.text);
        let read = |text: &str| crate::lua::read(&[(&name.replace('-', "_"), text)]).ok();
        if let (Some(old), Some(new)) = (read(&text), read(&told.text)) {
            for (field, kind, start) in &old[0].fields {
                let known = new[0].fields.iter().find(|(own, ..)| own == field).unwrap();
                assert_eq!((&known.1, &known.2), (kind, start), "{name}");
            }
            assert_eq!(old[0].shared.len(), new[0].shared.len());
        }
        pieces += turned.pieces;
        turned.program.blocks(|_| blocks += 1);
        let again = from_lua(&told.text).unwrap();
        let twice = to_lua(&part, &again.program).text;
        assert_eq!(twice, told.text, "{name}");
        assert_eq!(Program::read(&turned.program.show()).unwrap(), turned.program);
    }
    println!("{pieces} pieces of Lua in {blocks} blocks");
}

#[test]
fn a_script_is_understood_and_the_rest_stays_lua() {
    let text = "-- Opens for the player
local Door = part { speed = 2, Aim = vec(1, 0, 0), opened = false }
shared { keys = 0 }
local limit = 3
local function near(own) return own:distance_to(\"Player\") < limit end
function Door:slide(far, times)
    for _ = 1, times do
        self.y = self.y + far * self.delta -- up
        wait()
    end
end
function Door:touch(other)
    if other == \"Player\" then shared.keys = shared.keys - 1 elseif other == \"Fox\" then self:remove() end
end
function Door:update(delta)
    local height = self.y * 2
    if near(self) and height > 1 then
        self:move(0, delta * self.speed, 0)
    end
    local way = self:position()
    self:put(way * 2)
end
Door:when(\"key\", \"E\", function(self)
    if self.opened then return end
    self.opened = true
    self:slide(1, 10)
    self:say(\"open \" .. shared.keys, 2)
    wait(2)
end)";
    let turned = from_lua(text).unwrap();
    let told = to_lua("Door", &turned.program).text;
    right("door", &told);
    assert_eq!(turned.renamed, [("Aim".to_owned(), "aim".to_owned())]);
    assert_eq!(turned.program.notes.len(), 2);
    let heads: Vec<_> = turned
        .program
        .stacks
        .iter()
        .map(|stack| stack.blocks[0].is.id)
        .collect();
    assert_eq!(
        heads,
        [
            "lua_file",
            "lua_file",
            "lua_file",
            "define",
            "when_touch",
            "when_touch",
            "when_step",
            "when_key"
        ]
    );
    let shown = turned.program.show();
    for part in [
        "say_for",
        "\"height\"",
        "near(self)",
        "local way = self:position() self:put(way * 2)",
    ] {
        assert!(shown.contains(part), "{part}\n{shown}");
    }
    for part in [
        "-- Opens for the player",
        "aim = vec(1, 0, 0)",
        "function Door:slide(far, times)",
        "local limit = 3",
    ] {
        assert!(told.contains(part), "{part}\n{told}");
    }
    assert!(from_lua("return { a = 1 }").is_err() && from_lua("local a = ").is_err());
}

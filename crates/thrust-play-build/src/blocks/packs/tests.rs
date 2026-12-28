#![cfg(test)]
#![allow(clippy::unwrap_used)]
use super::super::from_lua::from_lua;
use super::super::to_lua::to_lua;
use super::super::{Block, Program, Stack, find};
use super::*;

const HOPS: &str = "local high = 5
local function twice(value) return value * 2, { high = high } end
local Block = block {
    words = \"hop {times} times to {who} {how}\",
    times = 3, who = thing(\"Player\"), how = { \"fast\", \"slowly\" }, group = \"motion\",
}
function Block:run(how, times, who)
    for _ = 1, times do
        self:jump_up(twice(high))
        if how == \"fast\" and self:block_near(who) then return end
        wait(1)
    end
end";
const NEAR: &str = "local Near = block { words = \"near {who}?\", who = thing(\"Player\"), gives = \"flag\" }
function Near:run(who) return self:distance_to(who) < 3 end";

fn place(name: &str, all: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("thrust-packs-{name}-{}", std::process::id()));
    std::fs::create_dir_all(folder(&root).join("more")).unwrap();
    for (name, text) in all {
        std::fs::write(folder(&root).join(name), text).unwrap();
    }
    root
}

#[test]
fn files_become_blocks_that_go_to_lua_and_back() {
    let root = place("both", &[("hops.block", HOPS), ("more/near.block", NEAR)]);
    assert_eq!(load(&root), []);
    let kind = find("own:hops").unwrap();
    assert_eq!((kind.words, kind.slots.len()), ("hop % times to % %", 3));
    let program = Program {
        stacks: vec![Stack {
            at: [40.0; 2],
            blocks: vec![Block::new(find("when_start").unwrap()), Block::new(kind)],
        }],
        ..Program::default()
    };
    assert!(program.has_lua());
    assert_eq!(Program::read(&program.show()).unwrap(), program);
    let told = to_lua("Cat", &program).text;
    assert!(
        told.contains("self:block_hops(3, \"Player\", \"fast\")"),
        "{told}"
    );
    assert!(told.contains("{ high = hops_high }") && told.contains("function Cat:block_near(who)"));
    crate::lua::read(&[("cat", &told)]).unwrap();
    let back = from_lua(&told).unwrap();
    assert_eq!((back.pieces, back.program.stacks.len()), (0, 1), "{told}");
    assert_eq!(back.program.stacks[0].blocks, program.stacks[0].blocks);
    std::fs::remove_dir_all(&root).unwrap();
    assert!(load(&root).is_empty() && find("own:hops").is_none());
    assert!(Program::read(&program.show()).unwrap_err().contains("hops.block"));
}

#[test]
fn mistakes_name_the_line() {
    let wrong = |text: &str| read::read("own", text).unwrap_err();
    let head = "local B = block { words = \"go {far}\", far = 1 }\n";
    assert_eq!(wrong("local a = = 1").0, 1);
    assert!(wrong("print(1)").1.contains("needs"));
    assert!(wrong(head).1.contains("add `function B:run(far)`"));
    assert_eq!(wrong(&format!("{head}function B:run() end")).0, 2);
    assert_eq!(wrong(&format!("{head}function B:run(far) end\nprint(2)")).0, 3);
    let gives = "local B = block { words = \"far\", gives = \"number\" }\nfunction B:run() wait(1) end";
    assert!(wrong(gives).1.contains("cannot wait"));
    assert!(
        wrong("local B = block { words = \"go {far}\" }")
            .1
            .contains("first value")
    );
}

#[test]
fn a_new_name_reaches_every_use() {
    let text = r#"{"is": "own:hop"} {"is": "own:hops"} self:block_hop(1) block_hops my_block_hop"#;
    let next = r#"{"is": "own:leap"} {"is": "own:hops"} self:block_leap(1) block_hops my_block_hop"#;
    assert_eq!(renamed(text, "hop", "leap"), next);
}

#[test]
fn an_own_block_becomes_a_file() {
    let text = "local Cat = part { lives = 9 }
function Cat:hop(height)
    self:jump_up(height)
    wait(1)
end
function Cat:die()
    self.lives = self.lives - 1
end
Cat:when(\"start\", function(self)
    self:hop(4)
    self:die()
end)";
    let mut program = from_lua(text).unwrap().program;
    let at = |program: &Program, name: &str| {
        let mut stacks = program.stacks.iter();
        stacks.position(|own| own.blocks[0].plain(0) == name).unwrap()
    };
    assert_eq!(saved(&program, at(&program, "die")), Err(vec!["lives".into()]));
    let (name, file) = saved(&program, at(&program, "hop")).unwrap();
    let root = place("save", &[("hop.block", &file)]);
    assert_eq!(load(&root), [], "{file}");
    let own = at(&program, "hop");
    replaced(&mut program, own, &name, find("own:hop").unwrap());
    let told = to_lua("Cat", &program).text;
    assert!(
        told.contains("self:block_hop(4)") && !told.contains("Cat:hop("),
        "{told}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

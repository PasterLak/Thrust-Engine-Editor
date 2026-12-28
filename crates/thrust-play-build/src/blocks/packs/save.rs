use super::super::to_lua::{plain, to_lua};
use super::super::{Block, Fill, Kind, Program, Slot, inputs_of};
use crate::script::lexer::{Sort, tokens};
use crate::script::print::{self, quoted};
use crate::script::tree::{Do, read};

fn tied(program: &Program, blocks: &[Block]) -> Vec<String> {
    let mut found = Vec::new();
    let mut add = |name: &str| {
        if !found.iter().any(|known| known == name) {
            found.push(name.to_owned());
        }
    };
    let mut see = |block: &Block| {
        let own = block.is.id == "do";
        for (slot, fill) in block.kinds().zip(&block.slots) {
            if let Fill::Plain(name) = fill
                && (matches!(slot, Slot::Variable | Slot::List) || (own && matches!(slot, Slot::Own(_))))
            {
                add(name);
            }
        }
        if !block.is.id.starts_with("lua") {
            return;
        }
        let text = block.plain(0);
        let Ok((list, _)) = tokens(text) else { return };
        for pair in list.windows(3).filter(|pair| pair[2].sort == Sort::Name) {
            let [home, dot, name] = [0, 1, 2].map(|index| &text[pair[index].from..pair[index].to]);
            let known = program
                .variables
                .iter()
                .any(|own| super::super::field(&own.name) == name);
            if matches!(home, "self" | "shared") && dot == "." && known {
                add(name);
            }
        }
    };
    blocks.iter().for_each(|block| block.walk(&mut see));
    found
}

pub fn saved(program: &Program, stack: usize) -> Result<(String, String), Vec<String>> {
    let Some(own) = program
        .stacks
        .get(stack)
        .filter(|own| own.blocks[0].is.id == "define")
    else {
        return Err(Vec::new());
    };
    let tied = tied(program, &own.blocks[1..]);
    if !tied.is_empty() {
        return Err(tied);
    }
    let name = own.blocks[0].plain(0).trim().to_owned();
    let inputs = inputs_of(own.blocks[0].plain(1));
    let lone = Program {
        stacks: vec![own.clone()],
        ..Program::default()
    };
    let told = to_lua("Block", &lone).text;
    let list = read(&told).map(|block| block.list).unwrap_or_default();
    let run = list.into_iter().find_map(|mut own| match &mut own.what {
        Do::Function(_, Some(known), _) if !super::is_call(known) => {
            "run".clone_into(known);
            Some(print::stat(&own, 0))
        }
        _ => None,
    });
    let clean = |text: &str| text.replace(['{', '}', '%'], "");
    let mut words = clean(&name);
    let mut fields = String::new();
    for input in &inputs {
        let own = plain(input);
        words.push_str(&format!(" {} {{{own}}}", clean(input)));
        fields.push_str(&format!("    {} = 0,\n", print::key(&own)));
    }
    let head = format!(
        "local Block = block {{\n    words = {},\n{fields}}}\n",
        quoted(&words)
    );
    Ok((
        name,
        format!("{head}\n{}\n", run.ok_or_else(Vec::new)?.trim_end()),
    ))
}

pub fn replaced(program: &mut Program, stack: usize, name: &str, kind: &'static Kind) {
    if stack < program.stacks.len() {
        program.stacks.remove(stack);
    }
    for block in program.stacks.iter_mut().flat_map(|stack| &mut stack.blocks) {
        block.walk_mut(&mut |block| {
            if block.is.id != "do" || block.plain(0) != name {
                return;
            }
            let mut next = Block::new(kind);
            for (slot, old) in next.slots.iter_mut().zip(block.slots.drain(..).skip(1)) {
                *slot = old;
            }
            next.seat = std::mem::take(&mut block.seat);
            *block = next;
        });
    }
}

pub fn renamed(text: &str, old: &str, new: &str) -> String {
    let text = text.replace(
        &format!("\"{}{old}\"", super::MARK),
        &format!("\"{}{new}\"", super::MARK),
    );
    let (from, mut out, mut at) = (format!("{}{old}", super::CALL), String::new(), 0);
    for (place, _) in text.match_indices(&from) {
        let part = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
        let end = place + from.len();
        if !text[..place].ends_with(part) && !text[end..].starts_with(part) {
            out.push_str(&text[at..place]);
            out.push_str(&format!("{}{new}", super::CALL));
            at = end;
        }
    }
    out + &text[at..]
}

use super::super::tree::{Block, Do, Expr, Stat, What};

pub const MARK: &str = "__calm()";
const HANDS: [&str; 5] = ["put", "add", "remove", "remove_at", "clear"];

fn add(name: &str, out: &mut Vec<String>) {
    if !out.iter().any(|known| known == name) {
        out.push(name.to_owned());
    }
}

fn of_call(own: &Expr, out: &mut Vec<String>) {
    let What::Call(from, given) = &own.what else {
        return;
    };
    let What::Index(kit, name) = &from.what else {
        return;
    };
    let is_kit = matches!(&kit.what, What::Name(name) if name == "kit");
    let changes = matches!(&name.what, What::Text(name) if HANDS.contains(&name.as_str()));
    if let Some(What::Name(list)) = given.first().map(|first| &first.what)
        && is_kit
        && changes
    {
        add(list, out);
    }
}

fn of_block(own: &Block, out: &mut Vec<String>) {
    own.list.iter().for_each(|own| changed(own, out));
}

pub fn changed(own: &Stat, out: &mut Vec<String>) {
    match &own.what {
        Do::Set(targets, _) => {
            for target in targets {
                match &target.what {
                    What::Name(name) => add(name, out),
                    What::Index(from, _) => {
                        if let What::Name(name) = &from.what {
                            add(name, out);
                        }
                    }
                    _ => {}
                }
            }
        }
        Do::Call(call) => of_call(call, out),
        Do::If(arms, other) => {
            arms.iter().for_each(|(_, body)| of_block(body, out));
            other.iter().for_each(|body| of_block(body, out));
        }
        Do::Inside(body)
        | Do::While(_, body)
        | Do::Until(body, _)
        | Do::For(_, _, body)
        | Do::Each(_, _, body) => of_block(body, out),
        _ => {}
    }
}

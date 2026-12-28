use super::super::speech::{said, texts};
use super::super::to_lua::{STAND_IN, decimal, exchanged};
use super::super::{Form, Group, Kind, Slot, Type};
use super::{CALL, MARK, Pack};
use crate::script::flows::{global, rests, waiting_names, weave};
use crate::script::names::declared;
use crate::script::print::{self, quoted};
use crate::script::tree::{Do, Expr, Key, Stat, What, read as parse};

type Done<T> = Result<T, (usize, String)>;

fn lasting(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn head(own: &Stat) -> Option<(&str, &[(Key, Expr)])> {
    let Do::Local(names, values) = &own.what else {
        return None;
    };
    let ([(name, None)], [call]) = (names.as_slice(), values.as_slice()) else {
        return None;
    };
    match &global(call, "block")?.first()?.what {
        What::Table(fields) => Some((name, fields)),
        _ => None,
    }
}

fn text(own: &Expr) -> Option<&str> {
    match &own.what {
        What::Text(text) => Some(text),
        _ => None,
    }
}

fn slot(own: &Expr) -> Option<Slot> {
    if let Some(number) = said(own) {
        return Some(Slot::Number(lasting(&decimal(number as f32))));
    }
    if let Some(list) = texts(own).filter(|list| !list.is_empty()) {
        let list: Vec<_> = list.into_iter().map(lasting).collect();
        return Some(Slot::Pick(list.leak()));
    }
    match &own.what {
        What::Text(text) => Some(Slot::Text(lasting(text))),
        What::Flag(_) => Some(Slot::Flag),
        What::Call(from, given) => {
            let What::Name(what) = &from.what else { return None };
            let usual = lasting(given.first().and_then(text).unwrap_or_default());
            match what.as_str() {
                "thing" => Some(Slot::Thing(usual)),
                "message" => Some(Slot::Message(usual)),
                "picture" => Some(Slot::Picture),
                "sound" => Some(Slot::Sound),
                "scene" => Some(Slot::Scene),
                _ => None,
            }
        }
        _ => None,
    }
}

fn holes(words: &str) -> Result<(String, Vec<String>), String> {
    let (mut out, mut names) = (String::new(), Vec::new());
    let mut rest = words;
    while let Some((before, after)) = rest.split_once('{') {
        let (name, more) = after.split_once('}').ok_or("a `{` in `words` has no `}`")?;
        let name = name.trim();
        if !crate::script::lexer::is_name(name) || names.iter().any(|known| known == name) {
            return Err(format!("`{{{name}}}` in `words` has to be a name used once"));
        }
        out.push_str(&before.replace('%', ""));
        out.push('%');
        names.push(name.to_owned());
        rest = more;
    }
    out.push_str(&rest.replace('%', ""));
    Ok((out.trim().to_owned(), names))
}

pub fn read(id: &str, source: &str) -> Done<Pack> {
    let block = parse(source).map_err(|wrong| (wrong.line, wrong.text))?;
    let place = block.list.iter().position(|own| head(own).is_some());
    let place = place.ok_or((
        1,
        "a block file needs `local Block = block { words = \"...\" }`".to_owned(),
    ))?;
    let line = block.list[place].line;
    let Some((me, fields)) = head(&block.list[place]) else {
        return Err((line, "the block has no table".into()));
    };
    let wrong = |text: String| (line, text);
    let field = |wanted: &str| {
        fields
            .iter()
            .find(|(key, _)| matches!(key, Key::Named(name) if name == wanted))
            .map(|(_, value)| value)
    };
    let words = field("words").and_then(text);
    let words = words.ok_or_else(|| wrong("give the block its `words = \"...\"`".into()))?;
    let (shown, names) = holes(words).map_err(wrong)?;
    if shown.replace('%', "").trim().is_empty() {
        return Err(wrong("`words` needs at least one word".into()));
    }
    for (key, value) in fields {
        let known = match key {
            Key::Named(name) => matches!(name.as_str(), "words" | "gives" | "group") || names.contains(name),
            _ => false,
        };
        if !known {
            let text = "this value is not in `words`, write its name there in `{ }`";
            return Err((value.line, text.into()));
        }
    }
    let mut slots = Vec::new();
    for name in &names {
        let value =
            field(name).ok_or_else(|| wrong(format!("give `{name}` a first value, such as `{name} = 1`")))?;
        slots.push(slot(value).ok_or_else(|| {
            (
                value.line,
                format!("`{name}` can be a number, a text, true or false, a list of texts, thing(\"Player\"), message(\"go\"), picture(), sound() or scene()"),
            )
        })?);
    }
    let form = match field("gives") {
        None => Form::Action,
        Some(gives) => Form::Value(match text(gives) {
            Some("number") => Type::Number,
            Some("text") => Type::Text,
            Some("flag") => Type::Flag,
            _ => return Err((gives.line, "`gives` is \"number\", \"text\" or \"flag\"".into())),
        }),
    };
    let group = match field("group") {
        None => Group::Own,
        Some(own) => {
            let wanted = text(own).unwrap_or_default().to_lowercase();
            let found = Group::ALL
                .into_iter()
                .find(|group| group.title().to_lowercase() == wanted);
            found.ok_or_else(|| {
                let all: Vec<_> = Group::ALL.iter().map(|group| group.title()).collect();
                (own.line, format!("`group` is one of: {}", all.join(", ")))
            })?
        }
    };
    let (mut body, mut locals, mut ran) = (String::new(), Vec::new(), None);
    for (index, own) in block.list.iter().enumerate().filter(|(index, _)| *index != place) {
        match &own.what {
            Do::Local(..) | Do::LocalFunction(..) => {
                locals.extend(declared(own).into_iter().cloned());
                body.push_str(&print::stat(own, 0));
                body.push('\n');
            }
            Do::Function(path, Some(name), function)
                if path.len() == 1 && path[0] == me && name == "run" && index > place =>
            {
                let mut wanted = names.clone();
                let mut given = function.inputs.clone();
                wanted.sort();
                given.sort();
                if wanted != given || function.rest {
                    let text = format!("this has to be `function {me}:run({})`", names.join(", "));
                    return Err((own.line, text));
                }
                let mut function = function.clone();
                function.inputs.clone_from(&names);
                ran = Some((own, function));
            }
            _ => {
                let text = format!("only `local` helpers and `function {me}:run(...)` can stand here");
                return Err((own.line, text));
            }
        }
    }
    let (own, function) =
        ran.ok_or_else(|| wrong(format!("add `function {me}:run({})`", names.join(", "))))?;
    let waiting = waiting_names(&block);
    let waits = rests(&function.body, "self", &|name| {
        waiting.iter().any(|own| own == name) || name.starts_with(CALL)
    });
    if form != Form::Action && waits {
        return Err((own.line, "a block that gives a value cannot wait".into()));
    }
    let run = Stat {
        what: Do::Function(vec![STAND_IN.into()], Some(format!("{CALL}{id}")), function),
        ..own.clone()
    };
    body.push_str(&print::stat(&run, 0));
    for name in locals {
        body = exchanged(&body, &name, &format!("{id}_{name}"));
    }
    let body = exchanged(&body, me, STAND_IN);
    let given = vec!["0"; names.len()].join(", ");
    let whole = format!(
        "local {STAND_IN} = part {{}}\n{body}\n{STAND_IN}:when({}, function(self) self:{CALL}{id}({given}) end)",
        quoted("start")
    );
    weave(&whole).map_err(|wrong| (own.line, wrong.text))?;
    Ok(Pack {
        id: id.to_owned(),
        kind: Kind {
            id: lasting(&format!("{MARK}{id}")),
            group,
            form,
            words: lasting(&shown),
            slots: slots.leak(),
            code: "",
        },
        body,
    })
}

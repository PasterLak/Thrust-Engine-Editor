use super::lexer::{is_name, is_word};
use super::tree::{Block, Do, Expr, Function, Key, Stat, UNARY, What, powers};
use std::fmt::Write;

const WIDE: usize = 90;

pub fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            letter if letter.is_control() => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(letter));
            }
            letter => out.push(letter),
        }
    }
    out.push('"');
    out
}

fn pad(depth: usize) -> String {
    "    ".repeat(depth)
}

pub fn key(name: &str) -> String {
    if is_name(name) && !is_word(name) {
        name.to_owned()
    } else {
        format!("[{}]", quoted(name))
    }
}

pub fn list(all: &[Expr], depth: usize) -> String {
    let all: Vec<_> = all.iter().map(|own| expr(own, 0, depth)).collect();
    all.join(", ")
}

fn base(own: &Expr, depth: usize) -> String {
    let inner = match &own.what {
        What::Inner(inner) => inner,
        _ => own,
    };
    let text = expr(inner, 0, depth);
    match inner.what {
        What::Name(_) | What::Index(..) | What::Call(..) | What::Method(..) => text,
        _ => format!("({text})"),
    }
}

fn table(fields: &[(Key, Expr)], depth: usize) -> String {
    if fields.is_empty() {
        return "{}".into();
    }
    let rows = |depth: usize| -> Vec<String> {
        let row = |(name, value): &(Key, Expr)| {
            let value = expr(value, 0, depth);
            match name {
                Key::Next => value,
                Key::Named(name) => format!("{} = {value}", key(name)),
                Key::Any(name) => format!("[{}] = {value}", expr(name, 0, depth)),
            }
        };
        fields.iter().map(row).collect()
    };
    let flat = rows(depth).join(", ");
    if flat.len() + depth * 4 < WIDE && !flat.contains('\n') {
        return format!("{{ {flat} }}");
    }
    let inner = pad(depth + 1);
    let rows: String = rows(depth + 1)
        .iter()
        .map(|row| format!("{inner}{row},\n"))
        .collect();
    format!("{{\n{rows}{}}}", pad(depth))
}

fn function(own: &Function, depth: usize) -> String {
    let mut inputs = own.inputs.clone();
    inputs.extend(own.rest.then(|| "...".to_owned()));
    format!(
        "({})\n{}{}end",
        inputs.join(", "),
        block(&own.body, depth + 1),
        pad(depth)
    )
}

pub fn expr(own: &Expr, least: u8, depth: usize) -> String {
    let (text, power) = match &own.what {
        What::Nil => ("nil".into(), 99),
        What::Rest => ("...".into(), 99),
        What::Flag(flag) => (flag.to_string(), 99),
        What::Number(number) => (number.clone(), 99),
        What::Text(text) => (quoted(text), 99),
        What::Name(name) => (name.clone(), 99),
        What::Function(own) => (format!("function{}", function(own, depth)), 99),
        What::Table(fields) => (table(fields, depth), 99),
        What::Index(from, name) => {
            let from = base(from, depth);
            let text = match &name.what {
                What::Text(name) if is_name(name) && !is_word(name) => format!("{from}.{name}"),
                _ => format!("{from}[{}]", expr(name, 0, depth)),
            };
            (text, 99)
        }
        What::Call(from, given) => {
            let from = base(from, depth);
            let text = match given.as_slice() {
                [
                    Expr {
                        what: What::Table(fields),
                        ..
                    },
                ] => format!("{from} {}", table(fields, depth)),
                given => format!("{from}({})", list(given, depth)),
            };
            (text, 99)
        }
        What::Method(from, name, given) => (
            format!("{}:{name}({})", base(from, depth), list(given, depth)),
            99,
        ),
        What::Two(sign, left, right) => {
            let (own, next) = powers(sign);
            let (left_least, right_least) = if own > next { (own, next) } else { (own - 1, own) };
            let (left, right) = (expr(left, left_least, depth), expr(right, right_least, depth));
            (format!("{left} {sign} {right}"), own)
        }
        What::One(sign, inner) => {
            let text = expr(inner, UNARY - 1, depth);
            let gap = if *sign == "not" || text.starts_with(sign) {
                " "
            } else {
                ""
            };
            (format!("{sign}{gap}{text}"), UNARY)
        }
        What::Inner(inner) => match inner.what {
            What::Call(..) | What::Method(..) | What::Rest => (format!("({})", expr(inner, 0, depth)), 99),
            _ => return expr(inner, least, depth),
        },
    };
    if power > least { text } else { format!("({text})") }
}

pub fn block(own: &Block, depth: usize) -> String {
    own.list
        .iter()
        .map(|own| format!("{}{}\n", pad(depth), stat(own, depth)))
        .collect()
}

pub fn stat(own: &Stat, depth: usize) -> String {
    let (inner, end) = (depth + 1, format!("{}end", pad(depth)));
    match &own.what {
        Do::Local(names, values) => {
            let names: Vec<_> = names
                .iter()
                .map(|(name, kind)| match kind {
                    Some(kind) => format!("{name} <{kind}>"),
                    None => name.clone(),
                })
                .collect();
            let names = names.join(", ");
            if values.is_empty() {
                format!("local {names}")
            } else {
                format!("local {names} = {}", list(values, depth))
            }
        }
        Do::Set(targets, values) => {
            let text = format!("{} = {}", list(targets, depth), list(values, depth));
            guarded(text)
        }
        Do::Call(call) => guarded(expr(call, 0, depth)),
        Do::If(arms, other) => {
            let mut text = String::new();
            for (index, (when, body)) in arms.iter().enumerate() {
                let word = if index == 0 { "if" } else { "elseif" };
                let start = if index == 0 { String::new() } else { pad(depth) };
                let _ = write!(
                    text,
                    "{start}{word} {} then\n{}",
                    expr(when, 0, depth),
                    block(body, inner)
                );
            }
            if let Some(other) = other {
                let _ = write!(text, "{}else\n{}", pad(depth), block(other, inner));
            }
            text + &end
        }
        Do::While(when, body) => {
            format!("while {} do\n{}{end}", expr(when, 0, depth), block(body, inner))
        }
        Do::Until(body, when) => format!(
            "repeat\n{}{}until {}",
            block(body, inner),
            pad(depth),
            expr(when, 0, depth)
        ),
        Do::For(name, limits, body) => format!(
            "for {name} = {} do\n{}{end}",
            list(limits, depth),
            block(body, inner)
        ),
        Do::Each(names, values, body) => format!(
            "for {} in {} do\n{}{end}",
            names.join(", "),
            list(values, depth),
            block(body, inner)
        ),
        Do::Inside(body) => format!("do\n{}{end}", block(body, inner)),
        Do::Return(values) if values.is_empty() => "return".into(),
        Do::Return(values) => format!("return {}", list(values, depth)),
        Do::Break => "break".into(),
        Do::Goto(name) => format!("goto {name}"),
        Do::Label(name) => format!("::{name}::"),
        Do::Function(path, method, own) => {
            let method = method.as_ref().map(|name| format!(":{name}"));
            let name = path.join(".") + &method.unwrap_or_default();
            format!("function {name}{}", function(own, depth))
        }
        Do::LocalFunction(name, own) => format!("local function {name}{}", function(own, depth)),
    }
}

fn guarded(text: String) -> String {
    if text.starts_with('(') {
        format!(";{text}")
    } else {
        text
    }
}

pub fn line(text: &str) -> String {
    let lines: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    lines.join(" ")
}

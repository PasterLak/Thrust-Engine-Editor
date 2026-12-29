use crate::script::thrust;
use crate::shapes::pieces;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Float,
    Int(&'static str),
    Flag,
    Text,
    Words,
    Spot,
    List,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Give {
    pub name: String,
    pub call: String,
    pub me: bool,
    pub names: Vec<String>,
    pub inputs: Vec<Kind>,
    pub output: Option<Kind>,
    pub line: usize,
}

fn of_rust(word: &str) -> Option<Kind> {
    Some(match word {
        "f32" => Kind::Float,
        "f64" => Kind::Int("f64"),
        "i32" => Kind::Int("i32"),
        "u32" => Kind::Int("u32"),
        "usize" => Kind::Int("usize"),
        "bool" => Kind::Flag,
        "&str" => Kind::Text,
        "String" => Kind::Words,
        "Vec3" => Kind::Spot,
        "&[String]" | "Vec<String>" => Kind::List,
        _ => return None,
    })
}

pub fn of_sharp(word: &str) -> Option<Kind> {
    Some(match word {
        "float" => Kind::Float,
        "int" => Kind::Int("int"),
        "uint" => Kind::Int("uint"),
        "double" => Kind::Int("double"),
        "bool" => Kind::Flag,
        "string" => Kind::Text,
        "Vector3" => Kind::Spot,
        "string[]" => Kind::List,
        _ => return None,
    })
}

impl Give {
    fn shown(&self) -> String {
        format!("{}({})", self.name, self.names.join(", "))
    }
}

pub fn all(file: &str, text: &str) -> Vec<Give> {
    if file.ends_with(".rs") {
        let all = rust(text).into_iter().filter_map(|(_, own)| match own {
            Own::Give(own) => Some(own),
            _ => None,
        });
        all.collect()
    } else if file.ends_with(".cs") {
        crate::sharp::gives(text).unwrap_or_default()
    } else {
        Vec::new()
    }
}

pub fn offered(file: &str, text: &str) -> Vec<(String, String)> {
    all(file, text)
        .into_iter()
        .map(|own| (own.name.clone(), own.shown()))
        .collect()
}

pub enum Own {
    System,
    Give(Give),
    Helper,
}

fn close(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (at, letter) in text[open..].char_indices() {
        match letter {
            '(' | '[' => depth += 1,
            ')' | ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + at);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn rust(text: &str) -> Vec<(String, Own)> {
    let mut found = Vec::new();
    let mut from = 0;
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let start = from;
        from += line.len();
        let Some(rest) = line.strip_prefix("pub fn ") else {
            continue;
        };
        let name = crate::word(rest);
        if name.is_empty() {
            continue;
        }
        let at = start + "pub fn ".len() + name.len();
        found.push((name.clone(), read_rust(text, at, name, index + 1)));
    }
    found
}

fn read_rust(text: &str, at: usize, name: String, line: usize) -> Own {
    let whole = || {
        let open = text[at..].starts_with('(').then_some(at)?;
        let end = close(text, open)?;
        let after = &text[end + 1..];
        let head = &after[..after.find(['{', ';'])?];
        Some((
            &text[open + 1..end],
            head.trim().strip_prefix("->").map(str::trim),
        ))
    };
    let Some((inside, output)) = whole() else {
        return Own::System;
    };
    let names = pieces(inside).into_iter().filter_map(|own| {
        let name = own.split_once(':')?.0.trim();
        Some(name.trim_start_matches("mut ").to_owned())
    });
    let plain = |own: &str| own.split_whitespace().collect::<Vec<_>>().join(" ");
    let kinds: Vec<_> = pieces(inside)
        .into_iter()
        .filter_map(|own| Some(plain(own.split_once(':')?.1)))
        .collect();
    let me = kinds.first().is_some_and(|kind| {
        let bare = kind.strip_prefix("&mut ").unwrap_or(kind);
        matches!(bare, "Me" | "Me<'_>") && kind.starts_with("&mut ")
    });
    let rest = &kinds[usize::from(me)..];
    let inputs: Vec<_> = rest.iter().map(|kind| of_rust(kind)).collect();
    let output = output.filter(|own| *own != "()").map(of_rust);
    let answers = matches!(output, Some(Some(_)));
    if !me && !answers && inputs.iter().all(Option::is_none) {
        return Own::System;
    }
    let (Some(inputs), None | Some(Some(_))) = (inputs.into_iter().collect::<Option<Vec<_>>>(), output)
    else {
        return Own::Helper;
    };
    Own::Give(Give {
        call: name.clone(),
        name,
        me,
        names: names.skip(usize::from(me)).collect(),
        inputs,
        output: output.flatten(),
        line,
    })
}

pub fn write(all: &[(String, Give)], sharp: &[(String, Give)]) -> String {
    let mut out = String::from("const OFFERS: &[::thrust_play::lua::Offer] = &[\n");
    for (module, give) in all {
        let mut given = Vec::new();
        if give.me {
            given.push("me".to_owned());
        }
        for (place, kind) in give.inputs.iter().enumerate() {
            given.push(match kind {
                Kind::Float => format!("given.number({place})?"),
                Kind::Int(kind) => format!("given.number({place})? as {kind}"),
                Kind::Flag => format!("given.flag({place})?"),
                Kind::Text => format!("&given.text({place})?"),
                Kind::Words => format!("given.text({place})?"),
                Kind::Spot => format!("given.spot({place})?"),
                Kind::List => format!("given.list({place})?"),
            });
        }
        let call = format!("{module}::{}({})", give.call, given.join(", "));
        let _ = writeln!(
            out,
            "    ::thrust_play::lua::Offer {{ part: {:?}, name: {:?}, run: |me, given| {{ let _ = (&me, &given); Ok(::thrust_play::lua::Said::from({call})) }} }},",
            thrust::key(module),
            give.name
        );
    }
    for (index, (module, give)) in sharp.iter().enumerate() {
        let _ = writeln!(
            out,
            "    ::thrust_play::lua::Offer {{ part: {:?}, name: {:?}, run: |me, given| sharp_offer(SHARP_RUNS - SHARP_OFFERS + {index}, me, given, {:?}) }},",
            thrust::key(module),
            give.name,
            match give.output {
                None => "",
                Some(Kind::Float | Kind::Int(_)) => "number",
                Some(Kind::Flag) => "flag",
                Some(Kind::Text | Kind::Words) => "text",
                Some(Kind::Spot) => "spot",
                Some(Kind::List) => "list",
            }
        );
    }
    out.push_str("];\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functions_with_plain_values_are_offered_and_systems_stay_systems() {
        let text = "pub fn update(world: &mut World) -> Result<()> {\n}\npub fn run(a: Res<Clock>) {}\npub fn hurt(\n    me: &mut Me,\n    power: f32,\n    kind: &str,\n) -> bool {\n}\npub fn mix(a: f32, b: Vec3) -> Vec3 { b }\npub fn far(a: f32, list: &[Place]) -> f32 { a }\npub fn name() -> String { String::new() }\npub fn odd<T>(a: T) {}\n";
        let found = rust(text);
        let shown: Vec<_> = found
            .iter()
            .map(|(name, own)| match own {
                Own::System => format!("{name} system"),
                Own::Helper => format!("{name} helper"),
                Own::Give(own) => format!("{name} {} {} {:?}", own.me, own.inputs.len(), own.output),
            })
            .collect();
        assert_eq!(
            shown,
            [
                "update system",
                "run system",
                "hurt true 2 Some(Flag)",
                "mix false 2 Some(Spot)",
                "far helper",
                "name false 0 Some(Words)",
                "odd system",
            ]
        );
    }
}

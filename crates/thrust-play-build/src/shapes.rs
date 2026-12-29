use crate::script::thrust::base::Fields;
use crate::script::thrust::known::Kind as Sort;
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Float,
    Int,
    Uint,
    Bool,
    Text,
    Vector(usize),
    Turn,
    Entity { always: bool },
    Choice(String),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    Plain,
    Number(String),
    Flag(bool),
    Text(String),
    Numbers(Vec<String>),
    Choice(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Field {
    pub name: String,
    pub sharp: String,
    pub kind: Kind,
    pub value: Value,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Part {
    pub name: String,
    pub rust: String,
    pub sharp: String,
    pub shared: bool,
    pub foreign: bool,
    pub built: bool,
    pub fields: Vec<Field>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Choice {
    pub name: String,
    pub rust: String,
    pub sharp: String,
    pub foreign: bool,
    pub options: Vec<String>,
}

pub fn snake(name: &str) -> String {
    let mut out = String::new();
    let mut before = false;
    for letter in name.chars() {
        if letter.is_uppercase() && before {
            out.push('_');
        }
        before = letter.is_lowercase() || letter.is_ascii_digit();
        out.extend(letter.to_lowercase());
    }
    out
}

pub fn pascal(name: &str) -> String {
    let words = name.split('_').map(|word| {
        let mut letters = word.chars();
        let first = letters.next().into_iter().flat_map(char::to_uppercase);
        first.chain(letters).collect::<String>()
    });
    words.collect()
}

pub fn pieces(text: &str) -> Vec<&str> {
    let (mut depth, mut from, mut quoted, mut before) = (0i32, 0, false, ' ');
    let mut found = Vec::new();
    for (index, letter) in text.char_indices() {
        match letter {
            '"' if before != '\\' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth -= 1,
            ',' if depth == 0 => {
                found.push(text[from..index].trim());
                from = index + 1;
            }
            _ => {}
        }
        before = letter;
    }
    found.push(text[from..].trim());
    found.retain(|piece| !piece.is_empty());
    found
}

pub fn number(text: &str) -> Option<String> {
    let text = text.trim();
    if let Some((above, below)) = text.split_once('/') {
        let value = number(above)?.parse::<f64>().ok()? / number(below)?.parse::<f64>().ok()?;
        return value.is_finite().then(|| (value as f32).to_string());
    }
    let text = text.replace('_', "");
    let text = text.trim_end_matches(['f', 'F', 'u', 'U']);
    let text = text.strip_suffix("f32").unwrap_or(text);
    text.parse::<f64>().ok()?;
    Some(text.to_owned())
}

fn numbers(text: &str, count: usize) -> Option<Value> {
    let mut values: Vec<_> = pieces(text).into_iter().map(number).collect::<Option<_>>()?;
    if values.len() == 1 {
        values = vec![values[0].clone(); count];
    }
    (values.len() == count).then_some(Value::Numbers(values))
}

pub fn value(kind: &Kind, text: &str) -> Option<Value> {
    let text = text.trim();
    if text.is_empty() || text == "default" {
        return Some(Value::Plain);
    }
    let inner = text.split_once('(').and_then(|(_, rest)| rest.strip_suffix(')'));
    let last = text.rsplit(['.', ':']).next().unwrap_or(text);
    match kind {
        Kind::Float | Kind::Int | Kind::Uint => number(text).map(Value::Number),
        Kind::Bool => text.parse().ok().map(Value::Flag),
        Kind::Text => {
            let empty = matches!(text, "String::new()" | "string.Empty");
            let from = text.find('"').unwrap_or(0);
            let to = text.rfind('"').unwrap_or(0);
            if empty {
                Some(Value::Plain)
            } else {
                (from < to && !text.starts_with(['@', '$'])).then(|| Value::Text(text[from..=to].to_owned()))
            }
        }
        Kind::Vector(count) => match last {
            "ZERO" | "Zero" => Some(Value::Plain),
            "ONE" | "One" => Some(Value::Numbers(vec!["1".into(); *count])),
            "X" | "UnitX" | "Y" | "UnitY" | "Z" | "UnitZ" => {
                let axis = "XYZ".find(last.trim_start_matches("Unit"))?;
                let side = |index| if index == axis { "1" } else { "0" }.to_owned();
                Some(Value::Numbers((0..*count).map(side).collect()))
            }
            _ => numbers(inner?, *count),
        },
        Kind::Turn => match last {
            "IDENTITY" | "Identity" => Some(Value::Plain),
            _ => None,
        },
        Kind::Entity { .. } => (last == "None").then_some(Value::Plain),
        Kind::Choice(_) => Some(Value::Choice(last.to_owned())),
    }
}

fn decimal(text: &str) -> String {
    if text.contains(['.', 'e', 'E']) {
        text.to_owned()
    } else {
        format!("{text}.0")
    }
}

impl Field {
    pub fn rust_type(&self) -> String {
        match &self.kind {
            Kind::Float => "f32".into(),
            Kind::Int => "i32".into(),
            Kind::Uint => "u32".into(),
            Kind::Bool => "bool".into(),
            Kind::Text => "String".into(),
            Kind::Vector(count) => format!("::thrust_play::core::math::Vec{count}"),
            Kind::Turn => "::thrust_play::core::math::Quat".into(),
            Kind::Entity { .. } => "Option<::thrust_play::ecs::Entity>".into(),
            Kind::Choice(name) => name.clone(),
        }
    }

    pub fn rust_value(&self) -> String {
        match (&self.kind, &self.value) {
            (Kind::Float, Value::Number(text)) => decimal(text),
            (_, Value::Number(text)) => text.clone(),
            (_, Value::Flag(flag)) => flag.to_string(),
            (_, Value::Text(text)) => format!("{text}.to_owned()"),
            (Kind::Vector(count), Value::Numbers(list)) => {
                let list: Vec<_> = list.iter().map(|text| decimal(text)).collect();
                format!("::thrust_play::core::math::Vec{count}::new({})", list.join(", "))
            }
            (Kind::Choice(name), Value::Choice(option)) => format!("{name}::{option}"),
            (Kind::Choice(name), _) => format!("{name}::default()"),
            (Kind::Turn, _) => "::thrust_play::core::math::Quat::IDENTITY".into(),
            _ => "Default::default()".into(),
        }
    }

    pub fn sharp_type(&self) -> String {
        match &self.kind {
            Kind::Float => "float".into(),
            Kind::Int => "int".into(),
            Kind::Uint => "uint".into(),
            Kind::Bool => "bool".into(),
            Kind::Text => "string".into(),
            Kind::Vector(count) => format!("Vector{count}"),
            Kind::Turn => "Quaternion".into(),
            Kind::Entity { .. } => "Entity".into(),
            Kind::Choice(name) => name.clone(),
        }
    }

    pub fn sharp_value(&self) -> String {
        match (&self.kind, &self.value) {
            (Kind::Float, Value::Number(text)) => format!("{text}f"),
            (_, Value::Number(text)) => text.clone(),
            (_, Value::Flag(flag)) => flag.to_string(),
            (_, Value::Text(text)) => text.clone(),
            (_, Value::Numbers(list)) => format!("new({}f)", list.join("f, ")),
            (Kind::Choice(name), Value::Choice(option)) => format!("{name}.{option}"),
            (Kind::Text, _) => "\"\"".into(),
            (Kind::Turn, _) => "Quaternion.Identity".into(),
            _ => "default".into(),
        }
    }
}

impl Part {
    pub fn has_text(&self) -> bool {
        self.fields.iter().any(|field| field.kind == Kind::Text)
    }

    pub fn rust_text(&self) -> String {
        let mut out = format!("pub struct {} {{\n", self.name);
        let mut values = Vec::new();
        for field in &self.fields {
            let _ = writeln!(out, "    pub {}: {},", field.name, field.rust_type());
            values.push(format!("{}: {}", field.name, field.rust_value()));
        }
        let mark = if self.shared { "resource" } else { "part" };
        if values.is_empty() {
            return format!("pub struct {0};\n::thrust_play::{mark}!({0});\n", self.name);
        }
        let _ = writeln!(
            out,
            "}}\n::thrust_play::{mark}!({} {{ {} }});",
            self.name,
            values.join(", ")
        );
        out
    }
}

fn block<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let whole = |rest: &&str| !rest.starts_with(|letter: char| letter.is_alphanumeric() || letter == '_');
    let mut found = text
        .match_indices(start)
        .map(|(at, start)| &text[at + start.len()..]);
    let rest = found.find(whole)?.trim_start().strip_prefix('{')?;
    let mut depth = 1;
    for (index, letter) in rest.char_indices() {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(&rest[..index]);
        }
    }
    None
}

fn rust_kind(text: &str, choices: &[Choice]) -> Option<Kind> {
    Some(match text {
        "f32" => Kind::Float,
        "i32" => Kind::Int,
        "u32" => Kind::Uint,
        "bool" => Kind::Bool,
        "String" => Kind::Text,
        "Vec2" => Kind::Vector(2),
        "Vec3" => Kind::Vector(3),
        "Vec4" => Kind::Vector(4),
        "Quat" => Kind::Turn,
        "Entity" => Kind::Entity { always: true },
        "Option<Entity>" => Kind::Entity { always: false },
        name => Kind::Choice(choices.iter().find(|choice| choice.name == name)?.name.clone()),
    })
}

pub fn rust_choices(text: &str, path: &str) -> Vec<Choice> {
    let starts = text.split("pub enum ").skip(1);
    let found = starts.filter_map(|rest| {
        let name: String = rest
            .chars()
            .take_while(|letter| letter.is_alphanumeric())
            .collect();
        let options: Vec<_> = pieces(block(text, &format!("pub enum {name}"))?)
            .into_iter()
            .map(str::to_owned)
            .collect();
        let simple = options
            .iter()
            .all(|option| option.chars().all(char::is_alphanumeric));
        simple.then(|| Choice {
            rust: format!("{path}::{name}"),
            sharp: name.clone(),
            name,
            foreign: true,
            options,
        })
    });
    found.collect()
}

pub fn fields_of_parts(text: &str) -> BTreeMap<String, Fields> {
    let choices = rust_choices(text, "");
    let told = |kind: &str| match rust_kind(kind, &choices) {
        Some(Kind::Float | Kind::Int | Kind::Uint) => Sort::Number,
        Some(Kind::Bool) => Sort::Flag,
        Some(Kind::Text | Kind::Choice(_)) => Sort::Text,
        Some(Kind::Vector(3)) => Sort::Vector,
        _ => Sort::Any,
    };
    let names = text.lines().filter_map(|line| line.strip_prefix("part!("));
    let names = names.map(|line| {
        let end = line.find(|letter: char| !letter.is_alphanumeric());
        &line[..end.unwrap_or(line.len())]
    });
    let all = names.map(|name| {
        let types = block(text, &format!("pub struct {name}")).unwrap_or_default();
        let fields = pieces(types).into_iter().filter_map(|piece| {
            let (own, kind) = piece.strip_prefix("pub ")?.split_once(':')?;
            Some((own.to_owned(), told(kind.trim())))
        });
        (name.to_owned(), fields.collect())
    });
    all.collect()
}

pub fn rust_parts(text: &str, path: &str, choices: &[Choice]) -> Vec<Part> {
    let mut parts = Vec::new();
    for (mark, shared) in [("part!(", false), ("resource!(", true)] {
        for line in text.lines().filter_map(|line| line.strip_prefix(mark)) {
            let name: String = line
                .chars()
                .take_while(|letter| letter.is_alphanumeric() || *letter == '_')
                .collect();
            let types = block(text, &format!("pub struct {name}")).unwrap_or_default();
            let values = block(text, &format!("{mark}{name}")).unwrap_or_default();
            let values: Vec<_> = pieces(values)
                .into_iter()
                .filter_map(|piece| piece.split_once(':'))
                .collect();
            let types = pieces(types);
            if types.iter().any(|piece| !piece.starts_with("pub ")) {
                continue;
            }
            let fields: Vec<_> = types
                .iter()
                .filter_map(|piece| {
                    let (own, kind) = piece.strip_prefix("pub ")?.split_once(':')?;
                    let kind = rust_kind(kind.trim(), choices)?;
                    let (_, given) = values.iter().find(|(name, _)| *name == own)?;
                    Some(Field {
                        name: own.to_owned(),
                        sharp: pascal(own),
                        value: value(&kind, given)?,
                        kind,
                    })
                })
                .collect();
            if fields.is_empty() && !types.is_empty() {
                continue;
            }
            parts.push(Part {
                rust: format!("{path}::{name}"),
                sharp: name.clone(),
                name,
                shared,
                foreign: true,
                built: false,
                fields,
            });
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_go_both_ways() {
        assert_eq!(
            (snake("MaxSpeed").as_str(), pascal("max_speed").as_str()),
            ("max_speed", "MaxSpeed")
        );
        assert_eq!(snake("speed"), "speed");
    }

    #[test]
    fn every_simple_engine_part_is_understood() {
        let text = include_str!("../../thrust-play/src/parts.rs");
        let choices = rust_choices(text, "::thrust_play");
        assert_eq!(choices[0].options.len(), 6);
        let parts = rust_parts(text, "::thrust_play", &choices);
        let names: Vec<_> = parts.iter().map(|part| part.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Thing", "Lasting", "Name", "Place", "Look", "Camera", "Lamp", "Baked", "Scan", "Screen",
                "Body", "Sound", "Clock", "Weather", "Picture", "Gravity", "Level"
            ]
        );
        let place = &parts[3];
        assert_eq!(place.fields[2].sharp_value(), "new(1f, 1f, 1f)");
        assert_eq!(parts[12].fields[0].value, Value::Number("0.016666668".into()));
    }

    #[test]
    fn a_name_that_begins_like_another_is_not_mixed_up() {
        let text = "pub struct Tracked {\n    pub far: f32,\n}\npart!(Tracked { far: 1.0 });\n\
                    pub struct Track {\n    pub time: f32,\n}\npart!(Track { time: 2.0 });\n";
        let parts = rust_parts(text, "own", &[]);
        let fields = |part: &Part| {
            part.fields
                .iter()
                .map(|field| field.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(parts.iter().map(fields).collect::<Vec<_>>(), [["far"], ["time"]]);
    }

    #[test]
    fn values_of_both_languages_mean_the_same() {
        let vector = Kind::Vector(3);
        assert_eq!(
            value(&vector, "new(0, 1.5f, 0)"),
            value(&vector, "Vec3::new(0, 1.5, 0)")
        );
        assert_eq!(value(&vector, "Vector3.UnitY"), value(&vector, "Vec3::Y"));
        assert_eq!(value(&Kind::Float, "2f"), Some(Value::Number("2".into())));
        assert_eq!(
            value(&Kind::Text, "\"a, b\""),
            Some(Value::Text("\"a, b\"".into()))
        );
        assert_eq!(value(&Kind::Float, "Speed()"), None);
    }
}

use crate::blocks::{self, Type, Variable};
use crate::sharp::Trouble;
use mlua::{Function, HookTriggers, Lua, LuaOptions, StdLib, Table, Value};
use std::fmt::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

const PRELUDE: &str = include_str!("../../thrust-play/src/lua/prelude.lua");
const PIECE: u32 = 100_000;
const PIECES: u32 = 100;
const KEYWORDS: [&str; 40] = [
    "as", "async", "await", "box", "const", "continue", "crate", "dyn", "enum", "extern", "fn", "gen",
    "impl", "let", "loop", "match", "memory", "mod", "move", "mut", "pub", "ref", "self", "static", "struct",
    "super", "trait", "try", "type", "typeof", "unsafe", "unsized", "use", "virtual", "where", "yield",
    "macro", "priv", "abstract", "override",
];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub is_part: bool,
    pub fields: Vec<(String, String, String)>,
    pub shared: Vec<Variable>,
    pub shape: String,
    pub starts: Vec<Start>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    Flag(bool),
    Number(f32),
    Text(String),
    Flat([f32; 2]),
    Space([f32; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub module: String,
    pub shape: String,
    pub part: Option<String>,
    pub fields: Vec<(String, Start)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loose {
    pub pages: Vec<Page>,
    pub shared: Vec<(String, Start)>,
}

fn plain(error: &mlua::Error) -> String {
    let text = match error {
        mlua::Error::CallbackError { cause, .. } => return plain(cause),
        mlua::Error::SyntaxError { message, .. } => message.clone(),
        mlua::Error::RuntimeError(text) => text.clone(),
        error => error.to_string(),
    };
    text.lines().next().unwrap_or_default().to_owned()
}

fn trouble(error: &mlua::Error) -> (String, Trouble) {
    let text = plain(error);
    let parts = text.split_once(':').and_then(|(name, rest)| {
        let (line, text) = rest.split_once(':')?;
        Some((name.to_owned(), line.parse().ok()?, text.trim().to_owned()))
    });
    match parts {
        Some((name, line, text)) => (name, Trouble { line, text }),
        None => (String::new(), Trouble { line: 1, text }),
    }
}

fn place_of(text: &str, name: &str) -> usize {
    let is_word = |letter: char| letter.is_alphanumeric() || letter == '_';
    let mut from = 0;
    while let Some(found) = text[from..].find(name) {
        let (start, end) = (from + found, from + found + name.len());
        let before = text[..start].chars().next_back();
        let rest = text[end..].trim_start_matches(['"', '\'', ']']).trim_start();
        let whole = !before.is_some_and(is_word) && rest.starts_with('=') && !rest.starts_with("==");
        if whole {
            return start;
        }
        from = end;
    }
    usize::MAX
}

fn line_of(text: &str, name: &str) -> usize {
    let place = place_of(text, name).min(text.len());
    let found = text[..place].matches('\n').count() + 1;
    if place == text.len() { 1 } else { found }
}

fn listed(table: &Table, text: &str) -> mlua::Result<Vec<(String, Value)>> {
    let mut list = table.pairs().collect::<mlua::Result<Vec<(String, Value)>>>()?;
    list.sort_by_key(|(name, _)| (place_of(text, name), name.clone()));
    Ok(list)
}

fn decimal(value: &Value) -> String {
    let value = value
        .as_f64()
        .or_else(|| value.as_i64().map(|value| value as f64));
    let value = value.filter(|value| value.is_finite()).unwrap_or(0.0);
    format!("{:?}", value as f32)
}

fn rust(value: &Value) -> mlua::Result<(String, String)> {
    Ok(match value {
        Value::Boolean(flag) => ("bool".into(), flag.to_string()),
        Value::String(text) => (
            "String".into(),
            format!("{:?}.to_owned()", text.to_string_lossy()),
        ),
        Value::Table(table) => {
            let mut axes = Vec::new();
            for key in ["x", "y", "z"] {
                match table.raw_get::<Value>(key)? {
                    Value::Nil => {}
                    value => axes.push(decimal(&value)),
                }
            }
            let kind = format!("::thrust_play::core::math::Vec{}", axes.len());
            let value = format!("{kind}::new({})", axes.join(", "));
            (kind, value)
        }
        value => ("f32".into(), decimal(value)),
    })
}

fn begun(value: &Value) -> mlua::Result<Start> {
    let number = |value: &Value| decimal(value).parse::<f32>().unwrap_or(0.0);
    Ok(match value {
        Value::Boolean(flag) => Start::Flag(*flag),
        Value::String(text) => Start::Text(text.to_string_lossy()),
        Value::Table(table) => {
            let axis = |key: &str| table.raw_get::<Value>(key).map(|value| number(&value));
            let (x, y) = (axis("x")?, axis("y")?);
            if table.raw_get::<Value>("z")?.is_nil() {
                Start::Flat([x, y])
            } else {
                Start::Space([x, y, axis("z")?])
            }
        }
        value => Start::Number(number(value)),
    })
}

fn variable(name: String, value: &Value) -> Variable {
    let (kind, start) = match value {
        Value::Boolean(flag) => (Type::Flag, flag.to_string()),
        Value::String(text) => (Type::Text, text.to_string_lossy()),
        value => (Type::Number, decimal(value)),
    };
    Variable {
        name,
        kind,
        start,
        shared: true,
    }
}

fn allowed(name: &str, text: &str, shared: bool) -> Result<(), Trouble> {
    let plain = name
        .chars()
        .all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
        && name.starts_with(|letter: char| letter.is_ascii_alphabetic());
    let why = if !plain {
        "has to be made of English letters, digits and `_`"
    } else if KEYWORDS.contains(&name) {
        "is taken, choose another name"
    } else if shared && blocks::field(name) != name {
        "has to be written in small letters"
    } else {
        return Ok(());
    };
    Err(Trouble {
        line: line_of(text, name),
        text: format!("the name `{name}` {why}"),
    })
}

fn sheet(tools: &Table, name: &str, text: &str) -> mlua::Result<Result<Sheet, Trouble>> {
    let file: Table = tools.get::<Function>("file")?.call(name)?;
    let mut sheet = Sheet {
        is_part: file.contains_key("own")?,
        shape: tools.get::<Function>("shape")?.call(name)?,
        ..Sheet::default()
    };
    if let Some(fields) = file.raw_get::<Option<Table>>("fields")? {
        for (name, value) in listed(&fields, text)? {
            if let Err(trouble) = allowed(&name, text, false) {
                return Ok(Err(trouble));
            }
            let (kind, start) = rust(&value)?;
            sheet.fields.push((name, kind, start));
            sheet.starts.push(begun(&value)?);
        }
    }
    for (name, value) in listed(&file.raw_get("shared")?, text)? {
        if let Err(trouble) = allowed(&name, text, true) {
            return Ok(Err(trouble));
        }
        sheet.shared.push(variable(name, &value));
    }
    Ok(Ok(sheet))
}

fn start() -> mlua::Result<(Lua, Table)> {
    let parts = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8;
    let lua = Lua::new_with(parts, LuaOptions::default())?;
    let count = AtomicU32::new(0);
    let often = HookTriggers::new().every_nth_instruction(PIECE);
    lua.set_hook(often, move |_, spot| {
        if count.fetch_add(1, Ordering::Relaxed) < PIECES {
            return Ok(mlua::VmState::Continue);
        }
        let name = spot.source().short_src.unwrap_or_default().into_owned();
        let line = spot.current_line().unwrap_or(1);
        Err(mlua::Error::runtime(format!("{name}:{line}: this never ends")))
    })?;
    let tools = lua.load(PRELUDE).set_name("=thrust").call(())?;
    Ok((lua, tools))
}

type Mistake = (usize, Trouble);

pub fn read(files: &[(&str, &str)]) -> Result<Vec<Sheet>, Mistake> {
    let whose = |(name, trouble): (String, Trouble), usual: usize| {
        let found = files.iter().position(|(own, _)| *own == name);
        (found.unwrap_or(usual), trouble)
    };
    let failed = |usual: usize| move |error: mlua::Error| whose(trouble(&error), usual);
    let (lua, tools) = start().map_err(failed(0))?;
    for (index, (name, text)) in files.iter().enumerate() {
        let add = || -> mlua::Result<()> {
            let place: Table = tools.get::<Function>("place")?.call(*name)?;
            let chunk = lua.load(*text).set_name(format!("={name}"));
            let run = chunk.set_environment(place).into_function()?;
            tools.get::<Function>("add")?.call((*name, run))
        };
        add().map_err(failed(index))?;
    }
    let mut sheets = Vec::new();
    for (index, (name, text)) in files.iter().enumerate() {
        let bring = || -> mlua::Result<Result<Sheet, Trouble>> {
            tools.get::<Function>("bring")?.call::<Value>(*name)?;
            sheet(&tools, name, text)
        };
        let sheet = bring().map_err(failed(index))?;
        sheets.push(sheet.map_err(|trouble| (index, trouble))?);
    }
    Ok(sheets)
}

pub fn actions() -> impl Iterator<Item = &'static str> {
    let text = PRELUDE
        .split_once("for name in ([[")
        .and_then(|(_, rest)| rest.split_once("]]"));
    text.map_or("", |(words, _)| words).split_whitespace()
}

pub fn module_of(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    crate::shapes::snake(&stem).replace(|letter: char| !letter.is_ascii_alphanumeric(), "_")
}

pub fn outline(files: &[(&Path, &str)]) -> Result<String, (usize, u32, String)> {
    let names: Vec<_> = files.iter().map(|(path, _)| module_of(path)).collect();
    let texts: Vec<_> = names
        .iter()
        .zip(files)
        .map(|(name, (_, text))| (name.as_str(), *text))
        .collect();
    let sheets = read(&texts).map_err(|(index, trouble)| (index, trouble.line as u32, trouble.text))?;
    let mut out = String::new();
    for (index, (name, sheet)) in names.iter().zip(&sheets).enumerate() {
        let _ = writeln!(
            out,
            "{name} {}\n{}{:?}",
            sheet.is_part,
            part(name, index, sheet),
            sheet.shared
        );
    }
    Ok(out)
}

fn shared_start(variable: &Variable) -> Start {
    match variable.kind {
        Type::Flag => Start::Flag(variable.start == "true"),
        Type::Number => Start::Number(variable.start.parse().unwrap_or(0.0)),
        Type::Text | Type::List => Start::Text(variable.start.clone()),
    }
}

pub fn loose(files: &[(&Path, &str)]) -> Result<Loose, (usize, u32, String)> {
    let names: Vec<_> = files.iter().map(|(path, _)| module_of(path)).collect();
    let texts = names.iter().zip(files);
    let texts: Vec<_> = texts.map(|(name, (_, text))| (name.as_str(), *text)).collect();
    let sheets = read(&texts).map_err(|(index, trouble)| (index, trouble.line as u32, trouble.text))?;
    let mut pages: Vec<Page> = Vec::new();
    let mut shared: Vec<(usize, &Variable)> = Vec::new();
    for (index, ((name, (path, _)), sheet)) in names.iter().zip(files).zip(&sheets).enumerate() {
        let mistake = |text: String| Err((index, 1, text));
        if pages.iter().any(|page| page.module == *name) {
            return mistake(format!("another script is named `{name}`"));
        }
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let part = sheet.is_part.then(|| blocks::part_name(&stem));
        if let Some(part) = &part
            && (crate::of_engine(part) || pages.iter().any(|page| page.part.as_ref() == Some(part)))
        {
            return mistake(format!("a part named `{part}` exists already"));
        }
        for variable in &sheet.shared {
            match shared.iter().find(|(_, known)| known.name == variable.name) {
                Some((_, known)) if known.kind != variable.kind => {
                    let (own, other) = (blocks::type_name(variable.kind), blocks::type_name(known.kind));
                    let name = &variable.name;
                    return mistake(format!(
                        "`{name}` is a {own} here and a {other} in another script"
                    ));
                }
                Some(_) => {}
                None => shared.push((index, variable)),
            }
        }
        let fields = sheet.fields.iter().zip(&sheet.starts);
        pages.push(Page {
            module: name.clone(),
            shape: sheet.shape.clone(),
            part,
            fields: fields
                .map(|((name, ..), start)| (name.clone(), start.clone()))
                .collect(),
        });
    }
    let shared = shared.into_iter();
    let shared = shared
        .map(|(_, variable)| (variable.name.clone(), shared_start(variable)))
        .collect();
    Ok(Loose { pages, shared })
}

pub fn rows(name: &str, fields: &[String]) -> String {
    let (mut give, mut take) = (String::new(), String::new());
    for field in fields {
        let _ = writeln!(
            give,
            "        ::thrust_play::lua::give(lua, row, {field:?}, &self.{field})?;"
        );
        let _ = writeln!(
            take,
            "        ::thrust_play::lua::take(row, {field:?}, &mut self.{field})?;"
        );
    }
    format!(
        "impl ::thrust_play::lua::Rows for {name} {{\n    fn give(&self, lua: &::thrust_play::lua::Lua, row: &::thrust_play::lua::Table) -> ::thrust_play::lua::Done<()> {{\n{give}        Ok(())\n    }}\n    fn take(&mut self, row: &::thrust_play::lua::Table) -> ::thrust_play::lua::Done<()> {{\n{take}        Ok(())\n    }}\n}}\n"
    )
}

pub fn part(name: &str, file: usize, sheet: &Sheet) -> String {
    let (mut types, mut values) = (String::new(), String::new());
    for (field, kind, start) in &sheet.fields {
        let _ = writeln!(types, "    pub {field}: {kind},");
        let _ = writeln!(values, "    {field}: {start},");
    }
    let memory = "::thrust_play::blocks::Memory";
    let fields: Vec<_> = sheet.fields.iter().map(|(name, ..)| name.clone()).collect();
    let rows = rows(name, &fields);
    format!(
        "pub struct {name} {{\n{types}    pub memory: {memory},\n}}\n::thrust_play::part!({name} {{\n{values}    memory: {memory}::default(),\n}});\n{rows}impl ::thrust_play::lua::Script for {name} {{\n    type Shared = super::everyone::Everyone;\n    const FILE: usize = {file};\n    const NAME: &'static str = {name:?};\n    fn memory(&mut self) -> &mut {memory} {{ &mut self.memory }}\n}}\npub fn run(mut commands: ::thrust_play::ecs::Commands) {{\n    commands.run(|world| ::thrust_play::lua::run::<{name}>(world, &super::LUA));\n}}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_keep_the_order_of_the_file_and_become_rust() {
        let text = "local limit = 3\nlocal tools = require \"tools\"\nlocal Door = part {\n    speed = 2,\n    open = false,\n    aim = vec(1, 2, 3),\n    color = \"re\\\"d\",\n}\nshared { coins = limit }\nfunction Door:update(delta)\n  self:move(delta, 0, 0)\nend";
        let sheets = read(&[("door", text), ("tools", "return { a = 1 }")]).unwrap();
        let names: Vec<_> = sheets[0].fields.iter().map(|(name, ..)| name.as_str()).collect();
        assert_eq!(names, ["speed", "open", "aim", "color"]);
        assert_eq!(sheets[0].shared[0].start, "3.0");
        assert!(sheets[0].is_part && !sheets[1].is_part);
        let code = part("Door", 0, &sheets[0]);
        assert!(code.contains("aim: ::thrust_play::core::math::Vec3::new(1.0, 2.0, 3.0)"));
        assert!(code.contains("\"re\\\"d\".to_owned()") && code.contains("lua::take(row, \"open\""));
        let order =
            "fields.aim vec3,fields.color text,fields.open flag,fields.speed number,shared.coins number";
        assert_eq!(sheets[0].shape, order);
    }

    #[test]
    fn mistakes_name_the_file_and_the_line() {
        let found = |text: &str| {
            let (file, trouble) = read(&[("tools", "return 1"), ("door", text)]).unwrap_err();
            (file, trouble.line, trouble.text)
        };
        let has = |text: &str, line: usize, words: &str| {
            let (file, at, said) = found(text);
            assert_eq!((file, at), (1, line), "{text}: {said}");
            assert!(said.contains(words), "{text}: {said}");
        };
        has("local a = part {\n  b = 1\n  c = 2 }", 3, "'}' expected");
        has("part {\n  move = 1 }", 1, "`move` is something a thing can do");
        has("part {\n  loop = 1 }", 2, "`loop` is taken");
        has("part {\n  speed = {} }", 1, "`speed` can be a number");
        has("shared {\n\n  Coins = 1 }", 3, "small letters");
        has("part {}\npart {}", 2, "only one part");
        has("while true do end", 1, "never ends");
        has("require \"door\"", 1, "circle");
        has("math.random()", 1, "only while the game runs");
        assert!(actions().any(|name| name == "walk_to"));
    }
}

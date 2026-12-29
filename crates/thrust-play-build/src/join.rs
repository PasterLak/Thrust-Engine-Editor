use crate::sharp::Trouble;
use crate::{Script, Source, blocks, fail, lua, of_engine};
use std::fmt::Write;
use std::{env, io};

const ALLOW: &str = "#[allow(warnings, clippy::all)]";

fn free_name(source: &Source, scripts: &[Script]) -> io::Result<String> {
    let mistake = |text: String| fail(source, &Trouble { line: 1, text });
    let file = source.path.file_stem().unwrap_or_default().to_string_lossy();
    let name = blocks::part_name(&file);
    if scripts.iter().any(|script| script.module == source.module) {
        return Err(mistake(format!("another script is named `{}`", source.module)));
    }
    let mut known = scripts.iter().flat_map(|script| {
        [&script.parts, &script.programs, &script.tables]
            .into_iter()
            .flatten()
    });
    if known.any(|known| *known == name) || of_engine(&name) {
        return Err(mistake(format!("a part named `{name}` exists already")));
    }
    Ok(name)
}

pub fn everyone(
    source: &Source,
    programs: &[blocks::Program],
    tables: bool,
    scripts: &mut Vec<Script>,
) -> io::Result<String> {
    let all: Vec<_> = programs.iter().collect();
    let shared = blocks::shared(&all).map_err(|text| fail(source, &Trouble { line: 1, text }))?;
    let mut names: Vec<_> = programs
        .iter()
        .flat_map(|program| &program.variables)
        .filter(|variable| variable.shared)
        .map(|variable| blocks::field(&variable.name))
        .collect();
    names.sort();
    names.dedup();
    let rows = if tables {
        lua::rows("Everyone", &names)
    } else {
        String::new()
    };
    scripts.push(Script {
        gives: Vec::new(),
        module: "everyone".into(),
        path: String::new(),
        home: "everyone".into(),
        programs: Vec::new(),
        tables: Vec::new(),
        parts: Vec::new(),
        resources: vec!["Everyone".into()],
        systems: Vec::new(),
    });
    Ok(format!("{ALLOW}\npub mod everyone {{\n{shared}{rows}}}\n"))
}

pub fn lua_scripts(
    sources: &[Source],
    sheets: &[lua::Sheet],
    scripts: &mut Vec<Script>,
) -> io::Result<String> {
    let live = env::var("PROFILE").is_ok_and(|profile| profile == "debug");
    let (mut out, mut files) = (String::new(), String::new());
    for (index, (source, sheet)) in sources.iter().zip(sheets).enumerate() {
        let file = crate::folder::shown(&source.path);
        let path = source.path.to_string_lossy();
        let spoken = source.path.extension().is_some_and(|end| end == "blocks");
        let text = if spoken {
            format!("{:?}", source.text)
        } else {
            format!("include_str!({path:?})")
        };
        let _ = writeln!(
            files,
            "    ::thrust_play::lua::File {{ name: {:?}, show: {:?}, path: {:?}, text: {text}, shape: {:?} }},",
            source.module,
            file,
            if live && !spoken { &*path } else { "" },
            sheet.shape
        );
        if !sheet.is_part {
            continue;
        }
        let name = free_name(source, scripts)?;
        let code = lua::part(&name, index, sheet);
        let _ = writeln!(out, "{ALLOW}\npub mod {} {{\n{code}}}", source.module);
        scripts.push(Script {
            gives: Vec::new(),
            module: source.module.clone(),
            path: String::new(),
            home: source.module.clone(),
            programs: Vec::new(),
            tables: vec![name],
            parts: Vec::new(),
            resources: Vec::new(),
            systems: vec!["run".into()],
        });
    }
    if scripts.iter().any(|script| !script.tables.is_empty()) {
        let _ = writeln!(
            out,
            "static LUA: ::thrust_play::lua::Kit = ::thrust_play::lua::Kit {{ files: &[\n{files}], types, copies: COPIES, live: {live} }};"
        );
    }
    Ok(out)
}

pub fn block_scripts(
    sources: &[Source],
    programs: &[blocks::Program],
    scripts: &mut Vec<Script>,
) -> io::Result<String> {
    let mut out = String::new();
    for (source, program) in sources.iter().zip(programs) {
        let name = free_name(source, scripts)?;
        let _ = writeln!(
            out,
            "{ALLOW}\npub mod {} {{\n{}}}",
            source.module,
            blocks::rust(&name, program)
        );
        scripts.push(Script {
            gives: Vec::new(),
            module: source.module.clone(),
            path: String::new(),
            home: source.module.clone(),
            programs: vec![name],
            tables: Vec::new(),
            parts: Vec::new(),
            resources: Vec::new(),
            systems: vec!["run".into()],
        });
    }
    Ok(out)
}

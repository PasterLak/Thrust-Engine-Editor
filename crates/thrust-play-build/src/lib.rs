pub mod blocks;
pub mod dotnet;
mod glue;
mod shapes;
mod sharp;

use glue::World;
use shapes::{Choice, Kind, Part, rust_choices, rust_parts};
use sharp::{Sheet, Trouble};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

struct Script {
    module: String,
    path: String,
    home: String,
    programs: Vec<String>,
    parts: Vec<String>,
    resources: Vec<String>,
    systems: Vec<String>,
}

fn word(text: &str) -> String {
    let letters = text.trim_start().chars();
    letters
        .take_while(|letter| letter.is_alphanumeric() || *letter == '_')
        .collect()
}

fn read(module: &str, path: &str, text: &str) -> Script {
    let named = |start: &str| -> Vec<String> {
        let lines = text.lines().filter_map(|line| line.strip_prefix(start));
        lines.map(word).filter(|name| !name.is_empty()).collect()
    };
    Script {
        module: module.into(),
        home: module.into(),
        programs: Vec::new(),
        path: path.replace('\\', "/"),
        parts: named("part!("),
        resources: named("resource!("),
        systems: named("pub fn "),
    }
}

fn write(scripts: &[Script]) -> String {
    let mut out = String::new();
    for script in scripts {
        if !script.path.is_empty() {
            let _ = writeln!(out, "#[path = {:?}]\npub mod {};", script.path, script.module);
        }
    }
    out.push_str("fn types(registry: &mut ::thrust_play::reflect::Registry) {\n");
    out.push_str("    ::thrust_play::engine_types(registry);\n");
    for script in scripts {
        for (kind, names) in [
            ("component", &script.parts),
            ("component", &script.programs),
            ("resource", &script.resources),
        ] {
            for name in names {
                let _ = writeln!(out, "    registry.{kind}::<{}::{name}>();", script.module);
            }
        }
    }
    out.push_str("}\nfn systems(builder: &mut ::thrust_play::ecs::ScheduleBuilder) {\n    let order = [\n");
    let mut count = 0;
    for script in scripts {
        for name in &script.systems {
            let _ = writeln!(out, "        builder.add({}::{name}),", script.home);
            count += 1;
        }
    }
    out.push_str("    ];\n");
    out.push_str(if count == 0 {
        "    let _: [::thrust_play::ecs::SystemId; 0] = order;\n    let _ = builder;\n"
    } else {
        "    builder.chain(&order);\n"
    });
    out.push_str(
        "}\nfn start(world: &mut ::thrust_play::ecs::World) -> ::thrust_play::reflect::Result<()> {\n",
    );
    out.push_str("    ::thrust_play::begin(world)?;\n");
    for script in scripts {
        for name in &script.resources {
            let _ = writeln!(
                out,
                "    world.insert_resource({}::{name}::default());",
                script.module
            );
        }
    }
    out.push_str("    Ok(())\n}\n");
    if scripts.iter().any(|script| !script.programs.is_empty()) {
        out.push_str("const COPIES: &[::thrust_play::blocks::CopyPart] = &[\n");
        for script in scripts {
            for (how, names) in [("part", &script.parts), ("program", &script.programs)] {
                for name in names {
                    let _ = writeln!(
                        out,
                        "    ::thrust_play::blocks::copy_{how}::<{}::{name}>,",
                        script.module
                    );
                }
            }
        }
        out.push_str("];\n");
    }
    out.push_str("pub const PROJECT: ::thrust_play::reload::Project = ::thrust_play::reload::Project { types, systems, start };\n");
    out
}

struct Source {
    module: String,
    path: PathBuf,
    text: String,
}

fn fail(source: &Source, trouble: &Trouble) -> io::Error {
    let (path, line) = (source.path.display(), trouble.line);
    eprintln!("{path}({line},1): error THRUST: {}", trouble.text);
    io::Error::other("a script has a mistake")
}

fn module(source: &Source, sheet: &Sheet, choices: &[Choice]) -> String {
    let mut out = format!("pub mod {} {{\n", source.module);
    let held = |choice: &&Choice| {
        let mut fields = sheet.parts.iter().flat_map(|part| &part.fields);
        let own = sheet.choices.iter().any(|own| own.name == choice.name);
        !own && fields.any(|field| field.kind == Kind::Choice(choice.name.clone()))
    };
    for choice in choices.iter().filter(held) {
        let from = if choice.rust.starts_with("::") {
            ""
        } else {
            "super::"
        };
        let _ = writeln!(out, "use {from}{};", choice.rust);
    }
    for choice in &sheet.choices {
        let (name, options) = (&choice.name, choice.options.join(", "));
        let _ = writeln!(
            out,
            "#[derive(Clone, Copy, PartialEq, Eq, Debug)]\npub enum {name} {{ {options} }}\n::thrust_play::reflect::reflect!(enum {name} {{ {options} }});"
        );
    }
    for part in &sheet.parts {
        out.push_str(&part.rust_text());
    }
    out.push_str("}\n");
    out
}

fn sharp(sources: &[Source], scripts: &mut Vec<Script>, folder: &Path, target: &Path) -> io::Result<String> {
    let engine = concat!(
        include_str!("../../thrust-play/src/parts.rs"),
        include_str!("../../thrust-play/src/actor.rs"),
        include_str!("../../thrust-play/src/saves.rs"),
        include_str!("../../thrust-play/src/land.rs"),
        include_str!("../../thrust-play/src/walker.rs"),
        include_str!("../../thrust-play/src/effect.rs"),
        include_str!("../../thrust-play/src/person.rs"),
        include_str!("../../thrust-play/src/flat.rs"),
        include_str!("../../thrust-play/src/ui.rs"),
        include_str!("../../thrust-play/src/track.rs")
    );
    let path = "::thrust_play";
    let mut choices = rust_choices(engine, path);
    let mut parts = rust_parts(engine, path, &choices);
    for script in scripts.iter().filter(|script| !script.path.is_empty()) {
        let text = fs::read_to_string(&script.path)?;
        let own = rust_choices(&text, &script.module);
        choices.extend(own);
        parts.extend(rust_parts(&text, &script.module, &choices));
    }
    for source in sources {
        let own = sharp::choices(&source.text).map_err(|trouble| fail(source, &trouble))?;
        choices.extend(own.into_iter().map(|choice| Choice {
            rust: format!("{}::{}", source.module, choice.name),
            ..choice
        }));
    }
    let mut out = String::new();
    let mut sheets = Vec::new();
    for source in sources {
        let mistake = |text: String| fail(source, &Trouble { line: 1, text });
        if scripts.iter().any(|script| script.module == source.module) {
            return Err(mistake(format!("another script is named `{}`", source.module)));
        }
        let sheet = sharp::read(&source.text, &choices).map_err(|trouble| fail(source, &trouble))?;
        for part in &sheet.parts {
            if parts.iter().any(|known| known.name == part.name) {
                return Err(mistake(format!("a part named `{}` exists already", part.name)));
            }
            parts.push(Part {
                rust: format!("{}::{}", source.module, part.name),
                ..part.clone()
            });
        }
        out.push_str(&module(source, &sheet, &choices));
        sheets.push(sheet);
    }
    let mut world = World {
        parts: &parts,
        choices: &choices,
        runs: Vec::new(),
        places: Vec::new(),
        live: env::var("PROFILE").is_ok_and(|profile| profile == "debug"),
    };
    for (source, sheet) in sources.iter().zip(&sheets) {
        let names = |shared: bool| {
            let own = sheet.parts.iter().filter(move |part| part.shared == shared);
            own.map(|part| part.name.clone()).collect()
        };
        let mut systems = Vec::new();
        for run in &sheet.runs {
            if let Some((name, why)) = run.missing(&world) {
                let text = format!("`{name}` {why}");
                return Err(fail(source, &Trouble { line: run.line, text }));
            }
            let method = run.call.rsplit('.').next().unwrap_or_default();
            let name = format!("{}_{}_{}", source.module, shapes::snake(method), world.runs.len());
            world.runs.push((name.clone(), run));
            let file = source.path.file_name().unwrap_or_default().to_string_lossy();
            world.places.push(format!("scripts/{file}:{}", run.line));
            systems.push(name);
        }
        scripts.push(Script {
            module: source.module.clone(),
            path: String::new(),
            home: "sharp".into(),
            programs: Vec::new(),
            parts: names(false),
            resources: names(true),
            systems,
        });
    }
    let dotnet = dotnet::find().ok_or_else(|| {
        let text = "C# scripts need the .NET SDK 8 or newer: https://dotnet.microsoft.com/download";
        fail(
            &sources[0],
            &Trouble {
                line: 1,
                text: text.into(),
            },
        )
    })?;
    let (glue, library) = (target.join("Glue.cs"), target.join("Thrust.cs"));
    fs::write(&glue, world.sharp())?;
    fs::write(&library, include_str!("csharp/Thrust.cs"))?;
    let files = sources
        .iter()
        .map(|source| source.path.clone())
        .chain([glue, library]);
    let name = dotnet.compile(&files.collect::<Vec<_>>(), folder, target, world.live)?;
    let config = target.join("game.runtimeconfig.json");
    fs::write(&config, dotnet.config())?;
    out.push_str(&world.rust());
    let _ = writeln!(
        out,
        "const SHARP_NAME: &str = {name:?};\nconst SHARP_CODE: &[u8] = include_bytes!({:?});",
        target.join("Scripts.dll")
    );
    let _ = writeln!(
        out,
        "#[cfg(debug_assertions)]\nconst SHARP_ROOT: &str = {:?};\n#[cfg(debug_assertions)]\nconst SHARP_CONFIG: &str = {config:?};",
        dotnet.root
    );
    Ok(out)
}

fn block_scripts(sources: &[Source], scripts: &mut Vec<Script>) -> io::Result<String> {
    let mut programs = Vec::new();
    for source in sources {
        let mistake = |text: String| fail(source, &Trouble { line: 1, text });
        programs.push(blocks::Program::read(&source.text).map_err(mistake)?);
    }
    let shared = blocks::shared(&programs.iter().collect::<Vec<_>>());
    let shared = shared.map_err(|text| fail(&sources[0], &Trouble { line: 1, text }))?;
    let allow = "#[allow(warnings, clippy::all)]";
    let mut out = format!("{allow}\npub mod everyone {{\n{shared}}}\n");
    scripts.push(Script {
        module: "everyone".into(),
        path: String::new(),
        home: "everyone".into(),
        programs: Vec::new(),
        parts: Vec::new(),
        resources: vec!["Everyone".into()],
        systems: Vec::new(),
    });
    for (source, program) in sources.iter().zip(&programs) {
        let mistake = |text: String| fail(source, &Trouble { line: 1, text });
        let file = source.path.file_stem().unwrap_or_default().to_string_lossy();
        let name = blocks::part_name(&file);
        if scripts.iter().any(|script| script.module == source.module) {
            return Err(mistake(format!("another script is named `{}`", source.module)));
        }
        let engine = concat!(
            include_str!("../../thrust-play/src/parts.rs"),
            include_str!("../../thrust-play/src/actor.rs"),
            include_str!("../../thrust-play/src/saves.rs"),
            include_str!("../../thrust-play/src/land.rs"),
            include_str!("../../thrust-play/src/walker.rs"),
            include_str!("../../thrust-play/src/effect.rs"),
            include_str!("../../thrust-play/src/person.rs"),
            include_str!("../../thrust-play/src/flat.rs"),
            include_str!("../../thrust-play/src/ui.rs"),
            include_str!("../../thrust-play/src/track.rs")
        );
        let mut known = scripts
            .iter()
            .flat_map(|script| script.parts.iter().chain(&script.programs));
        if known.any(|known| *known == name) || engine.contains(&format!("pub struct {name} {{")) {
            return Err(mistake(format!("a part named `{name}` exists already")));
        }
        let _ = writeln!(
            out,
            "{allow}\npub mod {} {{\n{}}}",
            source.module,
            blocks::rust(&name, program)
        );
        scripts.push(Script {
            module: source.module.clone(),
            path: String::new(),
            home: source.module.clone(),
            programs: vec![name],
            parts: Vec::new(),
            resources: Vec::new(),
            systems: vec!["run".into()],
        });
    }
    Ok(out)
}

pub fn scan(folder: &str) -> io::Result<()> {
    let root = env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let folder = fs::canonicalize(Path::new(&root).join(folder))?;
    let folder = PathBuf::from(folder.to_string_lossy().trim_start_matches(r"\\?\"));
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut files: Vec<_> = fs::read_dir(&folder)?.collect::<io::Result<_>>()?;
    files.sort_by_key(fs::DirEntry::file_name);
    let (mut scripts, mut sources) = (Vec::new(), Vec::new());
    let mut visual = Vec::new();
    for file in files {
        let path = file.path();
        let name = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let end = path.extension().and_then(|end| end.to_str()).unwrap_or_default();
        if !matches!(end, "rs" | "cs" | "blocks") {
            continue;
        }
        println!("cargo::rerun-if-changed={}", path.display());
        let text = fs::read_to_string(&path)?;
        if end == "rs" {
            scripts.push(read(name, &path.to_string_lossy(), &text));
        } else {
            let text = text.trim_start_matches('\u{feff}').to_owned();
            let list = if end == "cs" { &mut sources } else { &mut visual };
            list.push(Source {
                module: shapes::snake(name).replace(|letter: char| !letter.is_ascii_alphanumeric(), "_"),
                path,
                text,
            });
        }
    }
    let target = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());
    let mut out = String::new();
    if !visual.is_empty() {
        out.push_str(&block_scripts(&visual, &mut scripts)?);
    }
    if !sources.is_empty() {
        out.push_str(&sharp(&sources, &mut scripts, &folder, &target)?);
    }
    if !visual.is_empty() || !sources.is_empty() {
        scripts.sort_by(|one, other| one.module.cmp(&other.module));
    }
    out.insert_str(0, &write(&scripts));
    fs::write(target.join("scripts.rs"), out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_parts_resources_and_public_systems() {
        let text = "part!(Spin { speed: 1.0 });\nresource!(Score { points: 0 });\npub fn run(a: Res<Clock>) {\n    pub fn inner() {}\n}\nfn helper() {}\n";
        let script = read("spin", "C:\\a\\spin.rs", text);
        assert_eq!(script.parts, ["Spin"]);
        assert_eq!(script.resources, ["Score"]);
        assert_eq!(script.systems, ["run"]);
        let code = write(&[script]);
        assert!(code.contains("builder.add(spin::run)") && code.contains("\"C:/a/spin.rs\""));
    }

    #[test]
    fn every_recipe_compiles_together_with_the_library() {
        if dotnet::find().is_none() {
            eprintln!("no .NET here, skipped");
            return;
        }
        let target = env::temp_dir().join(format!("thrust-sharp-{}", std::process::id()));
        fs::create_dir_all(&target).unwrap();
        let recipes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/scripts");
        let mut sources = Vec::new();
        for (index, name) in ["part", "mover", "trigger", "spawner", "door"].iter().enumerate() {
            let text = fs::read_to_string(recipes.join(format!("{name}.cs"))).unwrap();
            sources.push((
                format!("Own{index}"),
                text.replace("@KIND@", &format!("Own{index}")),
            ));
        }
        let wide = include_str!("csharp/wide.cs").to_owned();
        sources.push(("Wide".into(), wide));
        let sources = sources.into_iter().map(|(name, text)| {
            let path = target.join(format!("{name}.cs"));
            fs::write(&path, &text).unwrap();
            Source {
                module: shapes::snake(&name),
                path,
                text,
            }
        });
        let sources: Vec<_> = sources.collect();
        let mut scripts = Vec::new();
        let code = sharp(&sources, &mut scripts, &target, &target).unwrap();
        assert_eq!(scripts.len(), 6);
        assert!(code.contains("fn wide_everything_5") && target.join("Scripts.dll").is_file());
        fs::remove_dir_all(target).unwrap();
    }

    #[test]
    fn a_program_survives_a_file_and_becomes_rust() {
        let mut program = blocks::Program::default();
        for kind in blocks::KINDS {
            let mut stack = vec![blocks::Block::new(kind)];
            if kind.form != blocks::Form::Event {
                stack.insert(0, blocks::Block::new(&blocks::KINDS[0]));
            }
            program.stacks.push(blocks::Stack {
                at: [10.0, 20.0],
                blocks: stack,
            });
        }
        assert_eq!(blocks::Program::read(&program.show()).unwrap(), program);
        let code = blocks::rust("Cat", &program);
        assert!(code.contains("part!(Cat") && !code.contains("{0}"));
        assert!(blocks::Program::read("{\"stacks\":[{\"blocks\":[{\"is\":\"fly\"}]}]}").is_err());
        assert_eq!(
            [
                blocks::field("My Score!"),
                blocks::field("9 lives"),
                blocks::field("loop")
            ],
            ["my_score_", "v_9_lives", "loop_"]
        );
        assert_eq!(blocks::part_name("space cat"), "SpaceCat");
    }
}

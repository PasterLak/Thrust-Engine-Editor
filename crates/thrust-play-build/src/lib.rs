pub mod blocks;
pub mod commands;
pub mod dotnet;
pub mod folder;
pub mod gives;
mod glue;
mod join;
pub mod loose;
pub mod lua;
mod offers;
#[path = "../../thrust-play/src/places.rs"]
pub mod places;
#[path = "../../thrust-play/src/lua"]
pub mod script {
    pub mod bounds;
    pub mod flows;
    pub mod lexer;
    pub mod names;
    pub mod print;
    pub mod thrust;
    pub mod tongues;
    pub mod tree;
}
pub use script::tongues;
#[cfg(test)]
mod parity;
mod shapes;
mod sharp;
pub mod told;

use glue::World;
use join::{block_scripts, everyone, lua_scripts};
use shapes::{Choice, Kind, Part, rust_choices, rust_parts};
use sharp::{Sheet, Trouble};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs, io};
use tongues::Way;

const ENGINE: &str = concat!(
    include_str!("../../thrust-play/src/parts.rs"),
    include_str!("../../thrust-play/src/actor.rs"),
    include_str!("../../thrust-play/src/saves.rs"),
    include_str!("../../thrust-play/src/land.rs"),
    include_str!("../../thrust-play/src/walker.rs"),
    include_str!("../../thrust-play/src/minds.rs"),
    include_str!("../../thrust-play/src/gadgets.rs"),
    include_str!("../../thrust-play/src/outline.rs"),
    include_str!("../../thrust-play/src/studio.rs"),
    include_str!("../../thrust-play/src/wide.rs"),
    include_str!("../../thrust-play/src/effect.rs"),
    include_str!("../../thrust-play/src/plume.rs"),
    include_str!("../../thrust-play/src/marks.rs"),
    include_str!("../../thrust-play/src/board.rs"),
    include_str!("../../thrust-play/src/bones.rs"),
    include_str!("../../thrust-play/src/fingers.rs"),
    include_str!("../../thrust-play/src/grasp.rs"),
    include_str!("../../thrust-play/src/stream.rs"),
    include_str!("../../thrust-play/src/photo.rs"),
    include_str!("../../thrust-play/src/cloth.rs"),
    include_str!("../../thrust-play/src/character.rs"),
    include_str!("../../thrust-play/src/flat.rs"),
    include_str!("../../thrust-play/src/thumb.rs"),
    include_str!("../../thrust-play/src/handset.rs"),
    include_str!("../../thrust-play/src/polygon.rs"),
    include_str!("../../thrust-play/src/ui.rs"),
    include_str!("../../thrust-play/src/tracked.rs"),
    include_str!("../../thrust-play/src/joint.rs"),
    include_str!("../../thrust-play/src/shatters.rs"),
    include_str!("../../thrust-play/src/multiplayer.rs"),
    include_str!("../../thrust-play/src/collider.rs"),
    include_str!("../../thrust-play/src/car.rs"),
    include_str!("../../thrust-play/src/layout.rs"),
    include_str!("../../thrust-play/src/signals.rs"),
    include_str!("../../thrust-play/src/passages.rs"),
    include_str!("../../thrust-play/src/acoustics.rs"),
    include_str!("../../thrust-play/src/soundtrack.rs"),
    include_str!("../../thrust-play/src/track.rs")
);

pub fn engine_fields() -> std::collections::BTreeMap<String, script::thrust::base::Fields> {
    shapes::fields_of_parts(ENGINE)
}

struct Script {
    module: String,
    path: String,
    home: String,
    programs: Vec<String>,
    tables: Vec<String>,
    parts: Vec<String>,
    resources: Vec<String>,
    systems: Vec<String>,
    gives: Vec<gives::Give>,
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
    let (mut systems, mut given) = (Vec::new(), Vec::new());
    for (name, own) in gives::rust(text) {
        match own {
            gives::Own::System => systems.push(name),
            gives::Own::Give(own) => given.push(own),
            gives::Own::Helper => {}
        }
    }
    Script {
        module: module.into(),
        home: module.into(),
        programs: Vec::new(),
        tables: Vec::new(),
        path: path.replace('\\', "/"),
        parts: named("part!("),
        resources: named("resource!("),
        systems,
        gives: given,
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
    out.push_str("    ::thrust_play::seek::learn(types);\n    ::thrust_play::lua::offer(OFFERS);\n    ::thrust_play::engine_types(registry);\n");
    for script in scripts {
        for (kind, names) in [
            ("component", &script.parts),
            ("component", &script.programs),
            ("component", &script.tables),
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
    let copied = |script: &Script| !script.programs.is_empty() || !script.tables.is_empty();
    if scripts.iter().any(copied) {
        out.push_str("const COPIES: &[::thrust_play::blocks::CopyPart] = &[\n");
        for script in scripts {
            for (how, names) in [
                ("blocks::copy_part", &script.parts),
                ("blocks::copy_program", &script.programs),
                ("lua::copy", &script.tables),
            ] {
                for name in names {
                    let _ = writeln!(out, "    ::thrust_play::{how}::<{}::{name}>,", script.module);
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

fn simple(shared: &str) -> String {
    shared.replace("::thrust_play::", "")
}

fn sharp(
    sources: &[Source],
    scripts: &mut Vec<Script>,
    shared: &str,
    [folder, target]: [&Path; 2],
) -> io::Result<(String, Vec<(String, gives::Give)>)> {
    let path = "::thrust_play";
    let mut choices = rust_choices(ENGINE, path);
    let mut parts = rust_parts(ENGINE, path, &choices);
    for script in scripts.iter().filter(|script| !script.path.is_empty()) {
        let text = fs::read_to_string(&script.path)?;
        let own = rust_choices(&text, &script.module);
        choices.extend(own);
        parts.extend(rust_parts(&text, &script.module, &choices));
    }
    parts.extend(rust_parts(&simple(shared), "everyone", &choices));
    for source in sources {
        let own = sharp::choices(&source.text).map_err(|trouble| fail(source, &trouble))?;
        if let Some(trouble) = own.iter().find_map(|choice| chosen(&choice.name, &source.text)) {
            return Err(fail(source, &trouble));
        }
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
        gives: Vec::new(),
        live: env::var("PROFILE").is_ok_and(|profile| profile == "debug"),
    };
    for (source, sheet) in sources.iter().zip(&sheets) {
        let names = |shared: bool| {
            let own = sheet.parts.iter().filter(move |part| part.shared == shared);
            own.map(|part| part.name.clone()).collect()
        };
        for give in &sheet.gives {
            let place = format!("{}:{}", folder::shown(&source.path), give.line);
            world.gives.push((source.module.clone(), give, place));
        }
        let mut systems = Vec::new();
        for run in &sheet.runs {
            if let Some((name, why)) = run.missing(&world) {
                let text = format!("`{name}` {why}");
                return Err(fail(source, &Trouble { line: run.line, text }));
            }
            let method = run.call.rsplit('.').next().unwrap_or_default();
            let name = format!("{}_{}_{}", source.module, shapes::snake(method), world.runs.len());
            world.runs.push((name.clone(), run));
            let file = folder::shown(&source.path);
            world.places.push(format!("{file}:{}", run.line));
            systems.push(name);
        }
        scripts.push(Script {
            module: source.module.clone(),
            path: String::new(),
            home: "sharp".into(),
            programs: Vec::new(),
            tables: Vec::new(),
            parts: names(false),
            resources: names(true),
            systems,
            gives: Vec::new(),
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
    let text = concat!(include_str!("csharp/Thrust.cs"), include_str!("csharp/Me.cs"));
    fs::write(&library, text)?;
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
    let given = world.gives.into_iter();
    let given = given.map(|(module, give, _)| (module, give.clone())).collect();
    Ok((out, given))
}

pub fn of_engine(name: &str) -> bool {
    ["part!(", "resource!("].iter().any(|mark| {
        ENGINE.lines().any(|line| {
            let rest = line.strip_prefix(mark).and_then(|rest| rest.strip_prefix(name));
            rest.is_some_and(|rest| {
                !rest.starts_with(|letter: char| letter.is_alphanumeric() || letter == '_')
            })
        })
    })
}

fn chosen(name: &str, text: &str) -> Option<Trouble> {
    let known = rust_choices(ENGINE, "")
        .into_iter()
        .any(|choice| choice.name == name);
    let start = format!("enum {name}");
    let line = text.lines().position(|line| line.contains(&start));
    known.then(|| Trouble {
        line: line.unwrap_or(0) + 1,
        text: format!("the engine has an enum named `{name}` already, choose another name"),
    })
}

fn taken(part: &str, text: &str) -> Option<Trouble> {
    if !of_engine(part) {
        return None;
    }
    let own = format!("part!({part}");
    let line = text.lines().position(|line| line.starts_with(&own));
    Some(Trouble {
        line: line.unwrap_or(0) + 1,
        text: format!("the engine has a part named `{part}` already, choose another name"),
    })
}

pub fn scan(folder: &str) -> io::Result<()> {
    let root = env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let above = Path::new(folder).parent().unwrap_or(Path::new(""));
    let above = fs::canonicalize(Path::new(&root).join(above))?;
    let above = PathBuf::from(above.to_string_lossy().trim_start_matches(r"\\?\"));
    let folder = above.join(Path::new(folder).file_name().unwrap_or_default());
    println!("cargo::rerun-if-changed={}", above.join("thrust.json").display());
    for place in folder::watched(&above) {
        println!("cargo::rerun-if-changed={}", place.display());
    }
    if let Some(root) = folder.parent() {
        let packs = blocks::packs::folder(root);
        if packs.is_dir() {
            println!("cargo::rerun-if-changed={}", packs.display());
        }
        if let Some(wrong) = blocks::packs::load(root).into_iter().next() {
            let source = Source {
                module: String::new(),
                path: wrong.path,
                text: String::new(),
            };
            let (line, text) = (wrong.line, wrong.text);
            return Err(fail(&source, &Trouble { line, text }));
        }
    }
    let files = folder.parent().map(folder::all).unwrap_or_default();
    if let Some((index, text)) = folder::repeated(files.iter().map(PathBuf::as_path)) {
        let source = Source {
            module: String::new(),
            path: files[index].clone(),
            text: String::new(),
        };
        return Err(fail(&source, &Trouble { line: 1, text }));
    }
    let (mut scripts, mut sources) = (Vec::new(), Vec::new());
    let (mut visual, mut tables) = (Vec::new(), Vec::new());
    for path in files {
        let name = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let way = tongues::of(&path).map(|tongue| &tongue.way);
        println!("cargo::rerun-if-changed={}", path.display());
        let text = fs::read_to_string(&path)?;
        if matches!(way, Some(Way::Rust)) {
            let script = read(name, &path.to_string_lossy(), &text);
            if let Some(trouble) = script.parts.iter().find_map(|part| taken(part, &text)) {
                let module = name.to_owned();
                return Err(fail(&Source { module, path, text }, &trouble));
            }
            scripts.push(script);
        } else {
            let text = text.trim_start_matches('\u{feff}').to_owned();
            let spoken = loose::speak(&path, &text).map_err(|text| {
                let module = name.to_owned();
                let source = Source {
                    module,
                    path: path.clone(),
                    text: String::new(),
                };
                fail(&source, &Trouble { line: 1, text })
            })?;
            let list = match way {
                Some(Way::Sharp) => &mut sources,
                Some(Way::Blocks) if spoken.is_none() => &mut visual,
                _ => &mut tables,
            };
            let text = spoken.unwrap_or(text);
            list.push(Source {
                module: lua::module_of(&path),
                path,
                text,
            });
        }
    }
    let target = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());
    let (mut out, mut shared) = (String::new(), String::new());
    let mut offered = Vec::new();
    let own = scripts.iter().flat_map(|script| {
        script
            .gives
            .iter()
            .map(|give| (script.module.clone(), give.clone()))
    });
    let own: Vec<_> = own.collect();
    let mut outer: Vec<_> = own
        .iter()
        .map(|(module, give)| (module.clone(), give.name.clone(), give.inputs.len()))
        .collect();
    for source in &sources {
        let given = sharp::gives(&source.text).map_err(|trouble| fail(source, &trouble))?;
        outer.extend(
            given
                .into_iter()
                .map(|give| (source.module.clone(), give.name, give.inputs.len())),
        );
    }
    if let Some(first) = visual.first().or(tables.first()) {
        let mut programs = Vec::new();
        for source in &visual {
            let mistake = |text: String| fail(source, &Trouble { line: 1, text });
            programs.push(blocks::Program::read(&source.text).map_err(mistake)?);
        }
        let mut tales = Vec::new();
        for source in &tables {
            let tale = if tongues::is_blocks(&source.path) {
                told::tell(Path::new(""), &source.text)
            } else {
                told::tell(&source.path, &source.text)
            };
            tales.push(tale.map_err(|trouble| fail(source, &trouble))?);
        }
        let texts = tables.iter().zip(&tales);
        let texts: Vec<_> = texts
            .map(|(source, tale)| (source.module.as_str(), &*tale.text))
            .collect();
        let sheets = lua::read(&texts).map_err(|(index, trouble)| fail(&tables[index], &trouble))?;
        let own = programs.len();
        programs.extend(sheets.iter().map(|sheet| blocks::Program {
            variables: sheet.shared.clone(),
            ..blocks::Program::default()
        }));
        let known = programs.iter().flat_map(|program| &program.variables);
        let known = known.filter(|own| own.shared).map(|own| blocks::field(&own.name));
        let known: Vec<_> = known.collect();
        for (source, tale) in tables.iter().zip(&tales) {
            if let Some(trouble) = told::missing(&tale.wanted, &known) {
                return Err(fail(source, &trouble));
            }
        }
        let paths = tables.iter().map(|source| source.path.as_path());
        let told: Vec<_> = paths.zip(&tales).collect();
        let trouble = told::foreign(&told).or_else(|| told::lost_call(&told, &outer));
        if let Some((index, trouble)) = trouble {
            return Err(fail(&tables[index], &trouble));
        }
        shared = everyone(first, &programs, !tables.is_empty(), &mut scripts)?;
        out.push_str(&shared);
        out.push_str(&block_scripts(&visual, &programs[..own], &mut scripts)?);
        out.push_str(&lua_scripts(&tables, &sheets, &mut scripts)?);
    }
    if !sources.is_empty() {
        let (text, given) = sharp(&sources, &mut scripts, &shared, [&folder, &target])?;
        out.push_str(&text);
        offered = given;
    }
    if !visual.is_empty() || !tables.is_empty() || !sources.is_empty() {
        scripts.sort_by(|one, other| one.module.cmp(&other.module));
    }
    out.insert_str(0, &write(&scripts));
    out.push_str(&gives::write(&own, &offered));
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
    fn sharp_scripts_see_the_shared_variables() {
        let shared = "\npub mod everyone {\npub struct Everyone {\n    pub sparks: f32,\n    pub names: Vec<String>,\n    pub won: bool,\n}\n::thrust_play::resource!(Everyone {\n    sparks: 3.0,\n    names: ::thrust_play::blocks::list(\"\"),\n    won: false,\n});\n}\n";
        let parts = rust_parts(&simple(shared), "everyone", &[]);
        let names: Vec<_> = parts[0].fields.iter().map(|field| field.sharp.as_str()).collect();
        assert!(parts[0].shared && parts[0].rust == "everyone::Everyone");
        assert_eq!(names, ["Sparks", "Won"]);
        assert!(
            rust_parts(
                &simple("pub struct Everyone;\n::thrust_play::resource!(Everyone);\n"),
                "everyone",
                &[]
            )
            .len()
                < 2
        );
    }

    #[test]
    fn a_part_cannot_take_a_name_of_the_engine() {
        let text = "pub struct Walker;\npart!(Walker { speed: 1.0 });\n";
        assert_eq!(taken("Walker", text).unwrap().line, 2);
        assert!(taken("Runner", text).is_none() && of_engine("Clock") && !of_engine("Spark"));
        let folders = ["../../templates", "../../tests/templates"];
        let folders = folders.map(|folder| Path::new(env!("CARGO_MANIFEST_DIR")).join(folder));
        for template in folders.iter().flat_map(|folder| fs::read_dir(folder).unwrap()) {
            for file in folder::all(&template.unwrap().path()) {
                let text = fs::read_to_string(file).unwrap();
                assert!(
                    read("own", "", &text)
                        .parts
                        .iter()
                        .all(|part| taken(part, &text).is_none())
                );
            }
        }
    }

    #[test]
    fn an_enum_cannot_take_a_name_of_the_engine() {
        let text = "using Thrust;\npublic enum Side { Near, Far }\n";
        assert_eq!(chosen("Side", text).unwrap().line, 2);
        assert!(chosen("Mood", text).is_none());
    }

    #[test]
    fn every_part_of_the_engine_is_known_here() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../thrust-play/src");
        for file in fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.is_file() {
                let text = fs::read_to_string(&path).unwrap();
                for part in read("own", "", &text).parts {
                    assert!(of_engine(&part), "{part} of {}", path.display());
                }
            }
        }
        let choices = rust_choices(ENGINE, "own");
        let parts = rust_parts(ENGINE, "own", &choices);
        for (name, field) in [
            ("Joint", "motor"),
            ("Car", "drive"),
            ("Wheel", "grip"),
            ("Rows", "flow"),
        ] {
            let part = parts.iter().find(|part| part.name == name).unwrap();
            assert!(part.fields.iter().any(|own| own.name == field), "{name}.{field}");
        }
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
        let (code, _) = sharp(&sources, &mut scripts, "", [&target, &target]).unwrap();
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

use crate::gives::{Give, Kind as Told};
use crate::shapes::{Choice, Field, Kind, Part};
use crate::sharp::{Input, Run};
use std::fmt::Write;

pub struct World<'a> {
    pub parts: &'a [Part],
    pub choices: &'a [Choice],
    pub runs: Vec<(String, &'a Run)>,
    pub places: Vec<String>,
    pub gives: Vec<(String, &'a Give, String)>,
    pub live: bool,
}

fn row_type(field: &Field) -> String {
    match &field.kind {
        Kind::Float => "f32".into(),
        Kind::Int => "i32".into(),
        Kind::Uint | Kind::Choice(_) => "u32".into(),
        Kind::Bool => "u8".into(),
        Kind::Text => "sharp_host::Words".into(),
        Kind::Vector(count) => format!("[f32; {count}]"),
        Kind::Turn => "[f32; 4]".into(),
        Kind::Entity { .. } => "u64".into(),
    }
}

impl World<'_> {
    fn choice(&self, name: &str) -> Option<&Choice> {
        self.choices.iter().find(|choice| choice.name == name)
    }

    pub fn part(&self, name: &str) -> Option<&Part> {
        let name = name.rsplit('.').next().unwrap_or(name);
        self.parts.iter().find(|part| part.name == name)
    }

    fn row(&self, out: &mut String, part: &Part) {
        let (name, rust) = (&part.name, &part.rust);
        let _ = write!(
            out,
            "#[repr(C)]\n#[derive(Clone, PartialEq)]\nstruct Row{name} {{ "
        );
        for field in &part.fields {
            let _ = write!(out, "{}: {}, ", field.name, row_type(field));
        }
        let _ = write!(
            out,
            "}}\nimpl Row{name} {{\n    fn of(part: &{rust}) -> Self {{\n        Self {{ "
        );
        for field in &part.fields {
            let own = format!("part.{}", field.name);
            let value = match &field.kind {
                Kind::Bool => format!("u8::from({own})"),
                Kind::Text => format!("sharp_host::Words::of(&{own})"),
                Kind::Vector(_) | Kind::Turn => format!("{own}.to_array()"),
                Kind::Entity { always: true } => format!("{own}.to_bits()"),
                Kind::Entity { always: false } => {
                    format!("{own}.map_or(0, ::thrust_play::ecs::Entity::to_bits)")
                }
                Kind::Choice(_) => format!("{own} as u32"),
                _ => own,
            };
            let _ = write!(out, "{}: {value}, ", field.name);
        }
        let _ = writeln!(out, "}}\n    }}\n    fn give(&self, part: &mut {rust}) {{");
        for field in &part.fields {
            let name = &field.name;
            let _ = match &field.kind {
                Kind::Bool => writeln!(out, "        part.{name} = self.{name} != 0;"),
                Kind::Text => writeln!(out, "        self.{name}.give(&mut part.{name});"),
                Kind::Vector(_) => writeln!(out, "        part.{name} = self.{name}.into();"),
                Kind::Turn => writeln!(
                    out,
                    "        part.{name} = ::thrust_play::core::math::Quat::from_array(self.{name});"
                ),
                Kind::Entity { always: true } => writeln!(
                    out,
                    "        if let Some(entity) = ::thrust_play::ecs::Entity::from_bits(self.{name}) {{ part.{name} = entity; }}"
                ),
                Kind::Entity { always: false } => writeln!(
                    out,
                    "        part.{name} = ::thrust_play::ecs::Entity::from_bits(self.{name});"
                ),
                Kind::Choice(kind) => {
                    let choice = self.choice(kind);
                    let options = choice.map(|choice| choice.options.as_slice()).unwrap_or_default();
                    let path = choice.map_or("", |choice| &choice.rust);
                    let arms = options.iter().enumerate();
                    let arms = arms.map(|(index, option)| format!("{index} => {path}::{option}, "));
                    writeln!(
                        out,
                        "        part.{name} = match self.{name} {{ {}_ => return }};",
                        arms.collect::<String>()
                    )
                }
                _ => writeln!(out, "        part.{name} = self.{name};"),
            };
        }
        out.push_str("        let _ = part;\n    }\n}\n");
    }

    fn rust_run(&self, out: &mut String, index: usize, name: &str, run: &Run) {
        let own: Vec<_> = run
            .inputs
            .iter()
            .enumerate()
            .filter_map(|(place, input)| match input {
                Input::Own { part, writes } => Some((place, self.part(part)?, *writes)),
                _ => None,
            })
            .collect();
        let query: Vec<_> = own.iter().filter(|(_, part, _)| !part.shared).collect();
        let filters = run.with.iter().map(|part| ("With", part));
        let filters = filters.chain(run.without.iter().map(|part| ("Without", part)));
        let here = (!run.with.iter().any(|part| part == "Elsewhere"))
            .then_some("::thrust_play::ecs::Without<::thrust_play::Elsewhere>, ".to_owned());
        let filters: String = here
            .into_iter()
            .chain(filters.filter_map(|(kind, part)| {
                Some(format!("::thrust_play::ecs::{kind}<{}>, ", self.part(part)?.rust))
            }))
            .collect();
        let _ = writeln!(
            out,
            "fn {name}(world: &mut ::thrust_play::ecs::World) -> ::thrust_play::core::Result<()> {{\n    let (mut columns, mut counts) = (Vec::<*mut ::std::ffi::c_void>::new(), Vec::<usize>::new());\n    let mut entities = Vec::<u64>::new();"
        );
        for (place, part, _) in &query {
            let _ = writeln!(out, "    let mut rows{place} = Vec::<Row{}>::new();", part.name);
        }
        if run.is_each(self) {
            let types: String = query
                .iter()
                .map(|(_, part, _)| format!(", &{}", part.rust))
                .collect();
            let names: String = query.iter().map(|(place, ..)| format!(", part{place}")).collect();
            let _ = write!(
                out,
                "    world.query::<(::thrust_play::ecs::Entity{types},), ({filters})>()?.on(world)?.each(|(entity{names},)| {{\n        entities.push(entity.to_bits());\n"
            );
            for (place, part, _) in &query {
                let _ = writeln!(
                    out,
                    "        rows{place}.push(Row{}::of(part{place}));",
                    part.name
                );
            }
            out.push_str("    });\n    if entities.is_empty() {\n        return Ok(());\n    }\n");
        }
        out.push_str("    columns.push(entities.as_mut_ptr().cast());\n    counts.push(entities.len());\n");
        for (place, input) in run.inputs.iter().enumerate() {
            let rows = match input {
                Input::Own { part, .. } => {
                    let Some(part) = self.part(part) else { continue };
                    if part.shared {
                        let _ = writeln!(
                            out,
                            "    if world.resource::<{0}>().is_none() {{ world.insert_resource({0}::default()); }}\n    let Some(row) = world.resource::<{0}>().map(|part| Row{1}::of(&part)) else {{ return Ok(()) }};\n    let mut rows{place} = vec![row];",
                            part.rust, part.name
                        );
                    }
                    format!("rows{place}")
                }
                Input::All { part } => {
                    let Some(part) = self.part(part) else { continue };
                    let _ = writeln!(
                        out,
                        "    let (mut own{place}, mut rows{place}) = (Vec::<u64>::new(), Vec::<Row{0}>::new());\n    world.query::<(::thrust_play::ecs::Entity, &{1}), ()>()?.on(world)?.each(|(entity, part)| {{\n        own{place}.push(entity.to_bits());\n        rows{place}.push(Row{0}::of(part));\n    }});\n    columns.push(own{place}.as_mut_ptr().cast());\n    counts.push(own{place}.len());",
                        part.name, part.rust
                    );
                    format!("rows{place}")
                }
                Input::Touches => {
                    let _ = writeln!(
                        out,
                        "    let mut rows{place}: Vec<SharpTouch> = world.resource::<::thrust_play::Touches>().map(|touches| touches.list.iter().map(|touch| SharpTouch {{ first: touch.first.to_bits(), second: touch.second.to_bits(), speed: touch.speed }}).collect()).unwrap_or_default();"
                    );
                    format!("rows{place}")
                }
                Input::Controls => {
                    let _ = writeln!(
                        out,
                        "    let mut rows{place} = vec![world.resource::<::thrust_play::Controls>().map(|controls| SharpControls::of(&controls)).unwrap_or_default()];"
                    );
                    format!("rows{place}")
                }
                Input::Entity | Input::Game => continue,
            };
            let _ = writeln!(
                out,
                "    columns.push({rows}.as_mut_ptr().cast());\n    counts.push({rows}.len());"
            );
        }
        for (place, _, _) in own.iter().filter(|(.., writes)| *writes) {
            let _ = writeln!(out, "    let before{place} = rows{place}.clone();");
        }
        let _ = writeln!(
            out,
            "    sharp_host::call({index}, world, &columns, &counts, sharp_get, |world| {{"
        );
        for (place, part, _) in own.iter().filter(|(.., writes)| *writes) {
            let _ = if part.shared {
                writeln!(
                    out,
                    "        if rows{place} != before{place} && let Some(mut part) = world.resource_mut::<{}>() {{\n            rows{place}[0].give(&mut part);\n        }}",
                    part.rust
                )
            } else {
                writeln!(
                    out,
                    "        for ((row, before), entity) in rows{place}.iter().zip(&before{place}).zip(&entities) {{\n            if row != before\n                && let Some(entity) = ::thrust_play::ecs::Entity::from_bits(*entity)\n                && let Some(mut part) = world.get_mut::<{}>(entity)\n            {{\n                row.give(&mut part);\n            }}\n        }}",
                    part.rust
                )
            };
        }
        out.push_str("        let _ = world;\n    })\n}\n");
    }

    pub fn rust(&self) -> String {
        let mut out = String::from(include_str!("csharp/host.rs"));
        let (runs, offers) = (self.runs.len(), self.gives.len());
        let _ = writeln!(
            out,
            "const SHARP_RUNS: usize = {};\n#[allow(dead_code)]\nconst SHARP_OFFERS: usize = {offers};",
            runs + offers
        );
        out.push_str(include_str!("csharp/rows.rs"));
        out.push_str("#[allow(dead_code, unused)]\nmod sharp {\nuse super::*;\n");
        for part in self.parts {
            self.row(&mut out, part);
        }
        for (index, (name, run)) in self.runs.iter().enumerate() {
            out.push_str("pub ");
            self.rust_run(&mut out, index, name, run);
        }
        out.push_str("pub extern \"C\" fn sharp_get(world: *mut ::std::ffi::c_void, part: u32, entity: u64, out: *mut ::std::ffi::c_void) -> i32 {\n    if part == u32::MAX - 1 { return sharp_host::asked(world, out, |world, text| sharp_rule(world, entity, text)) }\n    if part == u32::MAX - 2 { return sharp_host::brief(world, entity, out) }\n    let world = sharp_host::world(world);\n    if part == u32::MAX { return sharp_heard(world, entity) }\n    let Some(entity) = ::thrust_play::ecs::Entity::from_bits(entity) else { return 0 };\n    match part {\n");
        let own = || self.parts.iter().enumerate().filter(|(_, part)| !part.shared);
        for (index, part) in own() {
            let _ = writeln!(
                out,
                "        {index} => world.get::<{}>(entity).map_or(0, |part| sharp_host::put(Row{}::of(part), out)),",
                part.rust, part.name
            );
        }
        out.push_str("        _ => 0,\n    }\n}\npub fn give(world: &mut ::thrust_play::ecs::World, entity: ::thrust_play::ecs::Entity, part: u32, data: &[u8]) -> ::thrust_play::core::Result<()> {\n    match part {\n");
        for (index, part) in own() {
            let _ = writeln!(
                out,
                "        {index} => {{\n            let row = sharp_host::row::<Row{1}>(data)?;\n            if let Some(mut part) = world.get_mut::<{0}>(entity) {{\n                row.give(&mut part);\n                return Ok(());\n            }}\n            let mut part = {0}::default();\n            row.give(&mut part);\n            world.insert(entity, part)\n        }}",
                part.rust, part.name
            );
        }
        out.push_str("        _ => Ok(()),\n    }\n}\npub fn take(world: &mut ::thrust_play::ecs::World, entity: ::thrust_play::ecs::Entity, part: u32) -> ::thrust_play::core::Result<()> {\n    match part {\n");
        for (index, part) in own() {
            let _ = writeln!(out, "        {index} => world.remove::<{}>(entity),", part.rust);
        }
        out.push_str("        _ => Ok(()),\n    }\n}\n}\n");
        out
    }

    fn sharp_part(&self, out: &mut String, part: &Part) {
        let (space, name) = part.sharp.rsplit_once('.').unwrap_or(("", &part.sharp));
        let space = space.trim_start_matches("global::");
        let name = name.trim_start_matches("global::");
        let space = if part.rust.starts_with("::thrust_play") {
            "Thrust"
        } else {
            space
        };
        let mut body = String::new();
        if part.foreign {
            for field in &part.fields {
                let _ = write!(
                    body,
                    "public {} {} = {}; ",
                    field.sharp_type(),
                    field.sharp,
                    field.sharp_value()
                );
            }
        }
        if !part.built {
            let texts = part
                .fields
                .iter()
                .filter(|field| field.kind == Kind::Text && !part.foreign);
            let texts: String = texts
                .map(|field| format!("{0} ??= \"\"; ", field.sharp))
                .collect();
            let _ = write!(body, "public {name}() {{ {texts}}} ");
        }
        let text = format!("public partial struct {name} {{ {body}}}\n");
        if space.is_empty() {
            out.push_str(&text);
        } else {
            let _ = writeln!(out, "namespace {space} {{ {text}}}");
        }
    }

    fn sharp_row(&self, out: &mut String, part: &Part) {
        let (name, sharp) = (&part.name, &part.sharp);
        let _ = write!(
            out,
            "[System.Runtime.InteropServices.StructLayout(System.Runtime.InteropServices.LayoutKind.Sequential)]\nunsafe struct Row{name} {{ "
        );
        let (mut read, mut write) = (String::new(), String::new());
        for field in &part.fields {
            let own = &field.sharp;
            if field.kind == Kind::Text {
                let _ = write!(out, "public Words {own}; ");
                let _ = write!(read, "{own} = {own}.Text(), ");
                let _ = write!(
                    write,
                    "if ((part.{own} ?? \"\") != {own}.Text()) {own} = Words.Keep(part.{own}); "
                );
            } else {
                let kind = match &field.kind {
                    Kind::Choice(name) => self.choice(name).map(|choice| choice.sharp.clone()),
                    _ => None,
                };
                let _ = write!(
                    out,
                    "public {} {own}; ",
                    kind.unwrap_or_else(|| field.sharp_type())
                );
                let _ = write!(read, "{own} = {own}, ");
                let _ = write!(write, "{own} = part.{own}; ");
            }
        }
        let _ = writeln!(
            out,
            "public readonly {sharp} Read() => new() {{ {read}}}; public void Write(in {sharp} part) {{ {write}}} }}"
        );
    }

    fn sharp_run(&self, out: &mut String, index: usize, run: &Run) {
        let each = run.is_each(self);
        let (mut before, mut after, mut given) = (String::new(), String::new(), Vec::new());
        let mut column = 1;
        for (place, input) in run.inputs.iter().enumerate() {
            let own = column;
            column += match input {
                Input::Entity | Input::Game => 0,
                Input::All { .. } => 2,
                _ => 1,
            };
            given.push(match input {
                Input::Entity => "((Entity*)column[0])[i]".into(),
                Input::Game => "game".into(),
                Input::Touches => format!("new Touches(column[{own}], count[{own}])"),
                Input::Controls => format!("in *(Controls*)column[{own}]"),
                Input::All { part } => {
                    let sharp = self.part(part).map_or("", |part| &part.sharp);
                    format!("new All<{sharp}>(column[{own}], column[{}], count[{own}])", own + 1)
                }
                Input::Own { part, writes } => {
                    let Some(part) = self.part(part) else { continue };
                    let way = if *writes { "ref" } else { "in" };
                    let at = if part.shared { "0" } else { "i" };
                    if part.has_text() {
                        let _ = write!(before, "var row{place} = (Row{}*)column[{own}] + {at}; var own{place} = row{place}->Read(); ", part.name);
                        if *writes {
                            let _ = write!(after, "row{place}->Write(own{place}); ");
                        }
                        format!("{way} own{place}")
                    } else {
                        format!("{way} (({}*)column[{own}])[{at}]", part.sharp)
                    }
                }
            });
        }
        let types = run.inputs.iter().zip(&given).filter_map(|(input, given)| {
            Some(match input {
                Input::Entity => "Entity".into(),
                Input::Game => "Game".into(),
                Input::Touches => "Touches".into(),
                Input::Controls => "in Controls".into(),
                Input::All { part } => format!("All<{}>", self.part(part)?.sharp),
                Input::Own { part, .. } => format!("{} {}", given.split(' ').next()?, self.part(part)?.sharp),
            })
        });
        let types: String = types.map(|kind| format!("{kind}, ")).collect();
        let call = if self.live {
            let _ = writeln!(out, "static delegate*<{types}void> run{index} = &{};", run.call);
            format!("run{index}")
        } else {
            run.call.clone()
        };
        let _ = writeln!(
            out,
            "[System.Runtime.InteropServices.UnmanagedCallersOnly] static void Run{index}(Call* call) {{ try {{ var game = Begin(call); var column = call->Columns; var count = call->Counts;"
        );
        let start = if each {
            "for (nuint i = 0; i < count[0]; i++) "
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "{start}{{ {before}{}({}); {after}}} }} catch (Exception error) {{ Fail(call, error, {:?}); }} End(call); }}",
            call,
            given.join(", "),
            self.places[index]
        );
    }

    pub fn sharp(&self) -> String {
        let mut out = String::from(
            "global using System;\nglobal using System.Collections.Generic;\nglobal using System.Linq;\nglobal using System.Numerics;\nglobal using Thrust;\n",
        );
        for choice in self.choices.iter().filter(|choice| choice.foreign) {
            let text = format!("public enum {} {{ {} }}", choice.name, choice.options.join(", "));
            if choice.rust.starts_with("::thrust_play") {
                let _ = writeln!(out, "namespace Thrust {{ {text} }}");
            } else {
                let _ = writeln!(out, "{text}");
            }
        }
        for part in self.parts {
            self.sharp_part(&mut out, part);
        }
        out.push_str("namespace Thrust {\n");
        for part in self.parts.iter().filter(|part| part.has_text()) {
            self.sharp_row(&mut out, part);
        }
        let (mut maker, mut game, mut taken) = (String::new(), String::new(), String::new());
        for (index, part) in self.parts.iter().enumerate().filter(|(_, part)| !part.shared) {
            let (name, sharp) = (&part.name, &part.sharp);
            let (row, read) = if part.has_text() {
                (format!("Row{name}"), "row.Read()")
            } else {
                (sharp.clone(), "row")
            };
            let make = if part.has_text() {
                format!("{row} row = default; row.Write(part);")
            } else {
                format!("{row} row = part;")
            };
            let _ = writeln!(
                maker,
                "public unsafe Maker With(in {sharp} part) {{ {make} Bridge.Put(Bridge.WithPart, {index}, slot, &row, sizeof({row})); return this; }}"
            );
            let _ = writeln!(
                game,
                "public unsafe void Give(Entity entity, in {sharp} part) {{ {make} Bridge.Put(Bridge.GivePart, {index}, entity.Bits, &row, sizeof({row})); }}"
            );
            let _ = writeln!(
                game,
                "public unsafe bool Get(Entity entity, out {sharp} part) {{ {row} row; if (Bridge.Now->Get(Bridge.Now->World, {index}, entity.Bits, &row) == 0) {{ part = new(); return false; }} part = {read}; return true; }}"
            );
            let _ = write!(
                taken,
                "if (typeof(T) == typeof({sharp})) {{ Bridge.Put(Bridge.TakePart, {index}, entity.Bits, null, 0); return; }} "
            );
        }
        let _ = writeln!(
            out,
            "public readonly partial struct Maker {{ {maker} }}\npublic sealed partial class Game {{ {game} public unsafe void Take<T>(Entity entity) where T : struct {{ {taken} throw new ArgumentException($\"{{typeof(T).Name}} is not a part\"); }} }}\nstatic unsafe partial class Bridge {{"
        );
        for (index, (_, run)) in self.runs.iter().enumerate() {
            self.sharp_run(&mut out, index, run);
        }
        for (place, (_, give, at)) in self.gives.iter().enumerate() {
            sharp_give(&mut out, self.runs.len() + place, give, at);
        }
        out.push_str(
            "[System.Runtime.InteropServices.UnmanagedCallersOnly] public static void Table(nint* table) {\n",
        );
        for index in 0..self.runs.len() + self.gives.len() {
            let _ = writeln!(
                out,
                "table[{index}] = (nint)(delegate* unmanaged<Call*, void>)&Run{index};"
            );
        }
        out.push_str("}\n}\n}\n");
        out
    }
}

fn sharp_give(out: &mut String, index: usize, give: &Give, at: &str) {
    let mut given = Vec::new();
    if give.me {
        given.push("game.Me(new Entity((ulong)call->Counts[1]))".to_owned());
    }
    for (place, kind) in give.inputs.iter().enumerate() {
        let own = format!("given[{place}]");
        given.push(match kind {
            Told::Float => format!("Number({own})"),
            Told::Int(kind) => format!("({kind})Number({own})"),
            Told::Flag => format!("Flag({own})"),
            Told::Text | Told::Words => own,
            Told::Spot => format!("Spot({own})"),
            Told::List => format!("List({own})"),
        });
    }
    let call = format!("{}({})", give.call, given.join(", "));
    let call = if give.output.is_some() {
        format!("Reply({call})")
    } else {
        call
    };
    let _ = writeln!(
        out,
        "[System.Runtime.InteropServices.UnmanagedCallersOnly] static void Run{index}(Call* call) {{ try {{ var game = Begin(call); var given = Given(call); {call}; }} catch (Exception error) {{ Fail(call, error, {at:?}); }} End(call); }}"
    );
}

impl Run {
    fn is_each(&self, world: &World) -> bool {
        self.inputs.iter().any(|input| match input {
            Input::Entity => true,
            Input::Own { part, .. } => world.part(part).is_some_and(|part| !part.shared),
            _ => false,
        })
    }

    pub fn missing<'a>(&'a self, world: &World) -> Option<(&'a str, &'static str)> {
        let named = self.inputs.iter().filter_map(|input| match input {
            Input::Own { part, .. } => Some((part.as_str(), false)),
            Input::All { part } => Some((part.as_str(), true)),
            _ => None,
        });
        let filters = self
            .with
            .iter()
            .chain(&self.without)
            .map(|part| (part.as_str(), false));
        named
            .chain(filters)
            .find_map(|(name, all)| match world.part(name) {
                None => Some((name, "is not a part that C# can use")),
                Some(part) if all && part.has_text() => Some((name, "holds text, so All<> cannot take it")),
                Some(part) if all && part.shared => Some((name, "is shared, take it with `in`")),
                _ => None,
            })
    }
}

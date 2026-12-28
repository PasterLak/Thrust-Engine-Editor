#[cfg(feature = "live")]
mod change;
mod play;
mod works;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use thrust_core::{Error, Result};
use thrust_ecs::{Schedule, World};
use thrust_jobs::Jobs;
use thrust_play::core::math::{Vec2, Vec3};
use thrust_play::lua::slots::{self, Cell, Fields, MOST, Outline, SlotPart, Work};
use thrust_play::lua::{File, Kit};
use thrust_play_build::blocks::packs;
use thrust_play_build::loose;
use thrust_play_build::lua::Start;
use thrust_reflect::Registry;

type Stamps = Vec<(PathBuf, Option<SystemTime>)>;

pub struct Loose {
    #[cfg(feature = "live")]
    watch: change::Watch,
    schedule: Schedule,
    types: Registry,
}

fn stamped(files: impl Iterator<Item = PathBuf>) -> Stamps {
    let time = |path: &Path| std::fs::metadata(path).and_then(|about| about.modified());
    files
        .map(|path| {
            let time = time(&path).ok();
            (path, time)
        })
        .collect()
}

fn root(folder: &Path) -> &Path {
    folder.parent().unwrap_or(folder)
}

fn learn(folder: &Path) -> Result<()> {
    match packs::load(root(folder)).first() {
        None => Ok(()),
        Some(wrong) => {
            let name = wrong.path.file_name().unwrap_or_default().to_string_lossy();
            let text = format!("assets/blocks/{name}:{}: {}", wrong.line, wrong.text);
            Err(Error::new("script.error", text))
        }
    }
}

fn stamps(folder: &Path) -> Stamps {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let files = files.map(|file| file.path()).filter(|path| loose::runs(path));
    let mut all = stamped(files);
    all.sort();
    all
}

fn lasting(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn cell(start: &Start) -> Cell {
    match start {
        Start::Flag(flag) => Cell::Flag(*flag),
        Start::Number(number) => Cell::Number(*number),
        Start::Text(text) => Cell::Text(text.clone()),
        Start::Flat(place) => Cell::Flat(Vec2::from(*place)),
        Start::Space(place) => Cell::Space(Vec3::from(*place)),
        Start::List(list) => Cell::List(list.clone()),
    }
}

fn fields(own: &[(String, Start)]) -> Fields {
    own.iter()
        .map(|(name, start)| (lasting(name), cell(start)))
        .collect()
}

fn read(stamps: &Stamps) -> Result<(loose::Loose, Vec<String>)> {
    let mut texts = Vec::new();
    for (path, _) in stamps {
        let text = std::fs::read_to_string(path).map_err(Error::wrap("script.file", path.display()))?;
        texts.push(text.trim_start_matches('\u{feff}').to_owned());
    }
    let files: Vec<_> = stamps
        .iter()
        .zip(&texts)
        .map(|((path, _), text)| (path.as_path(), text.as_str()))
        .collect();
    let known = loose::read(&files).map_err(|(index, line, text)| {
        let name = stamps.get(index).and_then(|(path, _)| path.file_name());
        let name = name.unwrap_or_default().to_string_lossy();
        Error::new("script.error", format!("scripts/{name}:{line}: {text}"))
    })?;
    let count = known.pages.iter().filter(|page| page.part.is_some()).count();
    if count > MOST {
        let text = format!("{count} parts, only {MOST} run without a build");
        return Err(Error::new("script.many", text));
    }
    Ok((known, texts))
}

fn wear(known: &loose::Loose, stamps: &Stamps, texts: &[String], live: bool) {
    let shared: Vec<_> = known.shared.iter().map(|(name, _)| name.clone()).collect();
    let (mut files, mut parts) = (Vec::new(), Vec::new());
    let mut pages: Vec<_> = known.pages.iter().zip(stamps.iter().zip(texts)).collect();
    pages.sort_by_key(|(page, _)| &page.module);
    for (page, ((path, _), text)) in pages {
        let work = if let Some(program) = &page.program {
            Work::Blocks(Arc::new(play::Player::new(program, &shared)))
        } else {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            files.push(File {
                name: lasting(&page.module),
                show: lasting(&format!("scripts/{name}")),
                path: match page.lua {
                    Some(_) => "",
                    None => lasting(&path.to_string_lossy()),
                },
                text: lasting(page.lua.as_deref().unwrap_or(text)),
                shape: lasting(&page.shape),
            });
            Work::Lua(files.len() - 1)
        };
        if let Some(part) = &page.part {
            parts.push(SlotPart {
                name: lasting(part),
                work,
                fields: fields(&page.fields),
            });
        }
    }
    let kit = Kit {
        files: files.leak(),
        types: slots::types,
        copies: slots::copies(parts.len()),
        live,
    };
    slots::wear(Outline {
        parts,
        shared: fields(&known.shared),
        kit: Box::leak(Box::new(kit)),
    });
}

fn plan(world: &mut World) -> Result<(Schedule, Registry)> {
    let mut types = Registry::default();
    (slots::PROJECT.types)(&mut types);
    let mut builder = thrust_ecs::ScheduleBuilder::new();
    (slots::PROJECT.systems)(&mut builder);
    Ok((builder.build(world)?, types))
}

impl Loose {
    pub fn open(folder: &Path, world: &mut World, live: bool) -> Result<Self> {
        learn(folder)?;
        let stamps = stamps(folder);
        let (known, texts) = read(&stamps)?;
        wear(&known, &stamps, &texts, live);
        (slots::PROJECT.start)(world)?;
        let (schedule, types) = plan(world)?;
        Ok(Self {
            #[cfg(feature = "live")]
            watch: change::Watch::new(folder, stamps, known),
            schedule,
            types,
        })
    }

    pub fn types(&self) -> &Registry {
        &self.types
    }

    pub fn run(&mut self, world: &mut World, jobs: &Jobs) -> Result<()> {
        self.schedule.run(world, jobs)
    }
}

#[cfg(test)]
#[cfg(feature = "live")]
mod tests {
    use crate::scene;
    use crate::session::Session;
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    static TURN: Mutex<()> = Mutex::new(());

    fn project(name: &str, scripts: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("thrust-loose-{name}-{}", std::process::id()));
        std::fs::create_dir_all(root.join("scripts")).unwrap();
        for (file, text) in scripts {
            std::fs::write(root.join("scripts").join(file), text).unwrap();
        }
        root
    }

    fn part(session: &mut Session, id: u32, name: &str) -> Value {
        let (world, registry) = session.parts();
        let entity = scene::find(world, id).unwrap();
        scene::parts_of(world, registry, entity)[name].take()
    }

    fn steps(session: &mut Session, count: u32) {
        for _ in 0..count {
            session.step().unwrap();
        }
    }

    #[test]
    fn one_program_runs_different_lua_projects_without_a_library() {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let first = project(
            "first",
            &[
                (
                    "rise.lua",
                    "local Rise = part { speed = 60, aim = vec(1, 2, 3), label = \"up\" }\nshared { score = 5 }\nfunction Rise:update(delta)\n  self.y = self.y + self.speed * delta\n  shared.score = shared.score + 1\nend",
                ),
                (
                    "count.lua",
                    "local Count = part { ticks = 0, on = false }\nfunction Count:update()\n  self.ticks = self.ticks + 1\n  self.on = true\nend",
                ),
            ],
        );
        let mut session = Session::live(Path::new(""), &first).unwrap();
        let catalogue = scene::catalogue(session.parts().1).to_string();
        assert!(catalogue.contains("\"Rise\"") && catalogue.contains("aim: ") && !catalogue.contains("Slot"));
        let place = json!({ "position": [0.0, 0.0, 0.0] });
        let things = json!({ "things": [
            { "id": 1, "parts": { "Place": place, "Rise": { "speed": 30.0 } } },
            { "id": 2, "parts": { "Place": place, "Rise": {}, "Count": {} } },
        ]});
        assert!(session.load(&things).unwrap().is_empty());
        steps(&mut session, 10);
        let height = |session: &mut Session, id| part(session, id, "Place")["position"][1].as_f64().unwrap();
        assert!((height(&mut session, 1) - 5.0).abs() < 0.01);
        assert!((height(&mut session, 2) - 10.0).abs() < 0.01);
        assert_eq!(part(&mut session, 2, "Count")["ticks"], 10.0);
        let (world, registry) = session.parts();
        assert_eq!(scene::resources(world, registry)["Everyone"]["score"], 25.0);
        session.rewind(6).unwrap();
        assert_eq!(part(&mut session, 2, "Count")["ticks"], 6.0);
        assert_eq!(part(&mut session, 1, "Rise")["label"], "up");

        std::fs::write(
            first.join("scripts/count.lua"),
            "local Count = part { ticks = 0, more = 7 }\nfunction Count:update()\n  self.ticks = self.ticks + self.more\nend",
        )
        .unwrap();
        std::fs::write(first.join("scripts/extra.lua"), "local Extra = part { size = 2 }").unwrap();
        std::fs::remove_file(first.join("scripts/rise.lua")).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let news = session.poll().unwrap().unwrap();
        assert_eq!(news["removed"], json!(["Rise"]));
        assert_eq!(part(&mut session, 2, "Count")["ticks"], 6.0);
        steps(&mut session, 1);
        assert_eq!(part(&mut session, 2, "Count")["ticks"], 13.0);
        assert!(part(&mut session, 1, "Rise").is_null());
        assert!(
            scene::catalogue(session.parts().1)
                .to_string()
                .contains("\"Extra\"")
        );
        drop(session);

        let second = project(
            "second",
            &[(
                "turn.lua",
                "local Turn = part { flag = true }\nfunction Turn:update()\n  self.flag = not self.flag\nend",
            )],
        );
        let mut session = Session::live(Path::new(""), &second).unwrap();
        let things = json!({ "things": [{ "id": 1, "parts": { "Place": place, "Turn": {} } }] });
        assert!(session.load(&things).unwrap().is_empty());
        steps(&mut session, 3);
        assert_eq!(part(&mut session, 1, "Turn")["flag"], false);
        let wrong = json!({ "things": [{ "id": 1, "parts": { "Rise": {} } }] });
        assert_eq!(session.load(&wrong).unwrap(), ["Rise: no part is called Rise"]);
        for root in [first, second] {
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn blocks_and_lua_share_variables_and_change_without_a_build() {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let steps_of = |more: &str| {
            json!({
                "variables": [
                    { "name": "My List", "kind": "list", "start": "a, b" },
                    { "name": "n", "kind": "number", "start": "0" },
                    { "name": "Score", "kind": "number", "start": "1", "shared": true },
                ],
                "stacks": [
                    { "blocks": [
                        { "is": "when_start" },
                        { "is": "repeat", "slots": ["3"], "arms": [[{ "is": "do", "slots": ["up"] }]] },
                        { "is": "list_add", "slots": [{ "is": "variable", "slots": ["n"] }, "My List"] },
                    ]},
                    { "blocks": [
                        { "is": "define", "slots": ["up"] },
                        { "is": "change", "slots": ["n", more] },
                        { "is": "change", "slots": ["Score", "1"] },
                    ]},
                ],
            })
            .to_string()
        };
        let lua = "local Tick = part {}\nshared { score = 1 }\nfunction Tick:start()\n  shared.score = shared.score + 10\nend";
        let root = project("blocks", &[("climb.blocks", &steps_of("2")), ("tick.lua", lua)]);
        let mut session = Session::live(Path::new(""), &root).unwrap();
        let place = json!({ "position": [0.0, 0.0, 0.0] });
        let things = json!({ "things": [{ "id": 1, "parts": { "Place": place, "Climb": {}, "Tick": {} } }] });
        assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
        steps(&mut session, 10);
        let climb = part(&mut session, 1, "Climb");
        assert_eq!(climb["my_list"], json!(["a", "b", "6"]));
        assert_eq!(climb["n"], 6.0);
        let (world, registry) = session.parts();
        assert_eq!(scene::resources(world, registry)["Everyone"]["score"], 14.0);

        std::fs::write(root.join("scripts/climb.blocks"), steps_of("5")).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(session.poll().unwrap().is_some());
        steps(&mut session, 10);
        assert_eq!(part(&mut session, 1, "Climb")["n"], 21.0);
        drop(session);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn blocks_and_lua_ask_the_same_rules() {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let program = json!({
            "variables": [
                { "name": "opened", "kind": "number", "start": "0" },
                { "name": "who", "kind": "text", "start": "" },
            ],
            "stacks": [{ "blocks": [
                { "is": "when_true", "slots": [{ "is": "is_true", "slots": ["can_open(me, red_door)"] }] },
                { "is": "change", "slots": ["opened", "1"] },
                { "is": "set", "slots": ["who", { "is": "find_fact", "slots": ["can_open(Who, red_door)"] }] },
                { "is": "change_fact", "slots": ["stage(quest, 2)"] },
            ]}],
        });
        let lua = "local Finder = part { ticks = 0, stage = 0, seen = 0 }\nfunction Finder:update()\n  self.ticks = self.ticks + 1\n  if self.ticks == 5 then self:know(\"has_key\", \"Big Player\", \"Red Key\") end\n  self.stage = tonumber(self:find_fact(\"stage(quest, Now)\")) or 0\n  self.seen = #self:find_facts(\"late(Who)\")\nend";
        let root = project(
            "rules",
            &[("hero.blocks", &program.to_string()), ("finder.lua", lua)],
        );
        std::fs::create_dir_all(root.join("rules")).unwrap();
        let rules = |late: u32| {
            format!(
                "can_open(P, D) :- has_key(P, K), fits(K, D).\nfits(red_key, red_door).\nlate(X) :- finder_ticks(X, T), T > {late}.\n"
            )
        };
        std::fs::write(root.join("rules/doors.rules"), rules(8)).unwrap();
        let mut session = Session::live(Path::new(""), &root).unwrap();
        let named = |name: &str| json!({ "text": name });
        let things = json!({ "things": [
            { "id": 1, "parts": { "Name": named("Big Player"), "Hero": {} } },
            { "id": 2, "parts": { "Name": named("Finder"), "Finder": {} } },
        ]});
        assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
        steps(&mut session, 7);
        let hero = part(&mut session, 1, "Hero");
        assert_eq!(
            (&hero["opened"], &hero["who"]),
            (&json!(1.0), &json!("Big Player"))
        );
        assert_eq!(part(&mut session, 2, "Finder")["seen"], 0.0);
        steps(&mut session, 5);
        let finder = part(&mut session, 2, "Finder");
        assert_eq!((&finder["stage"], &finder["seen"]), (&json!(2.0), &json!(1.0)));

        session.rewind(0).unwrap();
        steps(&mut session, 1);
        let known = |session: &mut Session| {
            let (world, registry) = session.parts();
            scene::resources(world, registry)["Rulebook"]["known"].clone()
        };
        assert_eq!(known(&mut session), json!([]));
        steps(&mut session, 4);
        assert_eq!(
            known(&mut session),
            json!(["has_key(big_player, red_key)", "stage(quest, 2)"])
        );
        assert_eq!(part(&mut session, 1, "Hero")["opened"], 1.0);

        std::fs::write(root.join("rules/doors.rules"), "late(X :-").unwrap();
        std::thread::sleep(Duration::from_millis(300));
        session.poll().unwrap();
        steps(&mut session, 8);
        assert_eq!(part(&mut session, 2, "Finder")["seen"], 1.0);
        std::fs::write(root.join("rules/doors.rules"), rules(1000)).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        session.poll().unwrap();
        steps(&mut session, 1);
        assert_eq!(part(&mut session, 2, "Finder")["seen"], 0.0);
        drop(session);
        std::fs::remove_dir_all(root).unwrap();
    }

    fn values(value: &Value, out: &mut Vec<f64>) {
        match value {
            Value::Number(number) => out.push(number.as_f64().unwrap()),
            Value::Bool(flag) => out.push(f64::from(u8::from(*flag))),
            Value::Array(list) => list.iter().for_each(|own| values(own, out)),
            Value::Object(fields) => {
                let own = fields.iter().filter(|(name, _)| *name != "memory");
                own.for_each(|(_, own)| values(own, out));
            }
            _ => {}
        }
    }

    fn lived(root: &Path, scene: &Value, back: bool) -> Vec<Vec<f64>> {
        let mut session = Session::live(Path::new(""), root).unwrap();
        assert_eq!(session.load(scene).unwrap(), Vec::<String>::new());
        let mut seen = Vec::new();
        for step in 0..240 {
            steps(&mut session, 1);
            if back && step == 200 {
                session.rewind(150).unwrap();
                steps(&mut session, 51);
            }
            if step % 20 == 0 || step == 239 {
                let mut own = Vec::new();
                for id in scene["things"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|own| own["id"].as_u64())
                {
                    let (world, registry) = session.parts();
                    let Some(entity) = scene::find(world, id as u32) else {
                        own.push(-1.0);
                        continue;
                    };
                    values(&scene::parts_of(world, registry, entity), &mut own);
                }
                seen.push(own);
            }
        }
        seen
    }

    #[test]
    fn blocks_and_their_lua_do_the_same() {
        use thrust_play_build::blocks::{Program, part_name, to_lua::to_lua};
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for template in ["templates/jumper", "tests/templates/blocks"] {
            let scene = std::fs::read_to_string(root.join(template).join("scenes/main.scene.json")).unwrap();
            let scene: Value = serde_json::from_str(&scene).unwrap();
            let folder = std::fs::read_dir(root.join(template).join("scripts")).unwrap();
            let (mut old, mut new) = (Vec::new(), Vec::new());
            for file in folder.flatten().map(|file| file.path()) {
                let (name, text) = (
                    file.file_stem().unwrap().to_string_lossy().into_owned(),
                    std::fs::read_to_string(&file).unwrap(),
                );
                let end = file.extension().unwrap().to_string_lossy().into_owned();
                let told = if end == "blocks" {
                    let told = to_lua(&part_name(&name), &Program::read(&text).unwrap());
                    assert!(told.renamed.is_empty());
                    (format!("{name}.lua"), told.text)
                } else {
                    (format!("{name}.{end}"), text.clone())
                };
                old.push((format!("{name}.{end}"), text));
                new.push(told);
            }
            let made = |name: &str, all: &[(String, String)]| {
                let all: Vec<_> = all
                    .iter()
                    .map(|(name, text)| (name.as_str(), text.as_str()))
                    .collect();
                project(name, &all)
            };
            let roots = [made("same-blocks", &old), made("same-lua", &new)];
            let before = lived(&roots[0], &scene, false);
            for back in [false, true] {
                let after = lived(&roots[1], &scene, back);
                for (place, (one, other)) in before.iter().zip(&after).enumerate() {
                    assert_eq!(one.len(), other.len(), "{template} {place}");
                    let far = one
                        .iter()
                        .zip(other)
                        .map(|(a, b)| (a - b).abs())
                        .fold(0.0, f64::max);
                    assert!(
                        far < 0.02,
                        "{template}: {far} after {place} looks, rewound: {back}"
                    );
                }
                assert!(before[0] != before[before.len() - 1]);
            }
            roots
                .iter()
                .for_each(|root| std::fs::remove_dir_all(root).unwrap());
        }
    }

    #[test]
    fn a_block_from_a_file_runs_waits_and_changes() {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let block = |by: u32| {
            format!(
                "local Grow = block {{ words = \"grow {{times}} times {{how}} {{on}}\", times = 1, how = \"\", on = true }}
function Grow:run(times, how, on)
    for _ = 1, times do
        if how == \"well done\" and on == false then self.n = self.n + {by} end
        wait(0.05)
    end
end"
            )
        };
        let program = json!({
            "variables": [{ "name": "n", "kind": "number", "start": "0" }],
            "stacks": [{ "blocks": [
                { "is": "when_start" },
                { "is": "own:grow", "slots": ["3", "well done", "no"] },
                { "is": "change", "slots": ["n", "100"] },
            ]}],
        });
        let root = project("packs", &[("climb.blocks", &program.to_string())]);
        assert!(Session::live(Path::new(""), &root).is_err());
        std::fs::create_dir_all(root.join("assets/blocks")).unwrap();
        let file = root.join("assets/blocks/grow.block");
        let place = json!({ "position": [0.0, 0.0, 0.0] });
        let things = json!({ "things": [{ "id": 1, "parts": { "Place": place, "Climb": {} } }] });
        std::fs::write(&file, block(1)).unwrap();
        let mut session = Session::live(Path::new(""), &root).unwrap();
        assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
        steps(&mut session, 1);
        assert_eq!(part(&mut session, 1, "Climb")["n"], 1.0);
        steps(&mut session, 30);
        assert_eq!(part(&mut session, 1, "Climb")["n"], 103.0);
        std::fs::write(&file, block(10)).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(session.poll().unwrap().is_some());
        assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
        steps(&mut session, 40);
        assert_eq!(part(&mut session, 1, "Climb")["n"], 130.0);
        drop(session);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_piece_of_lua_among_blocks_runs() {
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let program = json!({
            "variables": [
                { "name": "n", "kind": "number", "start": "1" },
                { "name": "m", "kind": "number", "start": "0" },
            ],
            "stacks": [{ "blocks": [
                { "is": "when_start" },
                { "is": "repeat", "slots": ["3"], "arms": [[{ "is": "change", "slots": ["n", { "is": "lua_number", "slots": ["2 ^ 3"] }] }]] },
                { "is": "lua", "slots": ["local far = 5 self.n = self.n * far"] },
            ]}, { "blocks": [
                { "is": "when_step" },
                { "is": "set", "slots": ["m", { "is": "lua_number", "slots": ["7"] }] },
            ]}],
        });
        let root = project("piece", &[("climb.blocks", &program.to_string())]);
        let mut session = Session::live(Path::new(""), &root).unwrap();
        let things = json!({ "things": [{ "id": 1, "parts": { "Place": {}, "Climb": {} } }] });
        assert_eq!(session.load(&things).unwrap(), Vec::<String>::new());
        steps(&mut session, 5);
        assert_eq!(part(&mut session, 1, "Climb")["n"], 125.0);
        assert_eq!(part(&mut session, 1, "Climb")["m"], 7.0);
        let text = program.to_string().replace("\"7\"", "\"9\"");
        std::fs::write(root.join("scripts/climb.blocks"), text).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(session.poll().unwrap().is_some());
        steps(&mut session, 5);
        assert_eq!(part(&mut session, 1, "Climb")["m"], 9.0);
        drop(session);
        std::fs::remove_dir_all(root).unwrap();
    }
}

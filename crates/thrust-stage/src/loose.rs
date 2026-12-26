use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use thrust_core::{Error, Result};
use thrust_ecs::{Entity, Schedule, World};
use thrust_jobs::Jobs;
use thrust_play::core::math::{Vec2, Vec3};
use thrust_play::lua::slots::{self, Cell, Fields, MOST, Outline, SlotPart, find_part, is_loose, part_name};
use thrust_play::lua::{File, Kit};
use thrust_play_build::lua::{self, Start};
use thrust_reflect::{Registry, Value};
use thrust_reload::Reload;

const LOOK: Duration = Duration::from_millis(250);

type Stamps = Vec<(PathBuf, Option<SystemTime>)>;

pub struct Loose {
    folder: PathBuf,
    stamps: Stamps,
    looked: Instant,
    known: lua::Loose,
    schedule: Schedule,
    types: Registry,
    number: u32,
}

struct Kept {
    parts: Vec<(Entity, &'static str, Value)>,
    shared: Option<Value>,
}

fn stamps(folder: &Path) -> Stamps {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let files = files.filter(|file| file.path().extension().is_some_and(|end| end == "lua"));
    let mut all: Stamps = files
        .map(|file| {
            let time = file.metadata().and_then(|about| about.modified()).ok();
            (file.path(), time)
        })
        .collect();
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
    }
}

fn fields(own: &[(String, Start)]) -> Fields {
    own.iter()
        .map(|(name, start)| (lasting(name), cell(start)))
        .collect()
}

fn read(stamps: &Stamps) -> Result<(lua::Loose, Vec<String>)> {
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
    let known = lua::loose(&files).map_err(|(index, line, text)| {
        let name = stamps.get(index).and_then(|(path, _)| path.file_name());
        let name = name.unwrap_or_default().to_string_lossy();
        Error::new("script.error", format!("scripts/{name}:{line}: {text}"))
    })?;
    let count = known.pages.iter().filter(|page| page.part.is_some()).count();
    if count > MOST {
        let text = format!("{count} Lua parts, only {MOST} run without a build");
        return Err(Error::new("script.many", text));
    }
    Ok((known, texts))
}

fn wear(known: &lua::Loose, stamps: &Stamps, texts: &[String]) {
    let mut files = Vec::new();
    let mut parts = Vec::new();
    for (index, ((page, (path, _)), text)) in known.pages.iter().zip(stamps).zip(texts).enumerate() {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        files.push(File {
            name: lasting(&page.module),
            show: lasting(&format!("scripts/{name}")),
            path: lasting(&path.to_string_lossy()),
            text: lasting(text),
            shape: lasting(&page.shape),
        });
        if let Some(part) = &page.part {
            parts.push(SlotPart {
                name: lasting(part),
                file: index,
                fields: fields(&page.fields),
            });
        }
    }
    parts.sort_by_key(|part| files[part.file].name);
    let kit = Kit {
        files: files.leak(),
        types: slots::types,
        copies: slots::copies(parts.len()),
        live: true,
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
    pub fn open(folder: &Path, world: &mut World) -> Result<Self> {
        let stamps = stamps(folder);
        let (known, texts) = read(&stamps)?;
        wear(&known, &stamps, &texts);
        (slots::PROJECT.start)(world)?;
        let (schedule, types) = plan(world)?;
        Ok(Self {
            folder: folder.to_owned(),
            stamps,
            looked: Instant::now(),
            known,
            schedule,
            types,
            number: 0,
        })
    }

    pub fn types(&self) -> &Registry {
        &self.types
    }

    pub fn run(&mut self, world: &mut World, jobs: &Jobs) -> Result<()> {
        self.schedule.run(world, jobs)
    }

    fn take_out(&self, world: &mut World) -> Result<Kept> {
        let entities: Vec<_> = world.entities().collect();
        let mut parts = Vec::new();
        for kind in self.types.components().iter().filter(|kind| is_loose(kind.path)) {
            for entity in &entities {
                if let Some(value) = (kind.pick)(world, *entity, &[]) {
                    parts.push((*entity, part_name(kind), value));
                    (kind.remove)(world, *entity)?;
                }
            }
        }
        let mut shared = self.types.resources().iter();
        let shared = shared.find(|kind| is_loose(kind.path));
        Ok(Kept {
            parts,
            shared: shared.and_then(|kind| (kind.pick)(world, &[])),
        })
    }

    fn put_back(&self, world: &mut World, kept: Kept) -> Result<()> {
        let known: Vec<_> = self.types.components().iter().map(part_name).collect();
        for (entity, name, value) in kept.parts {
            if known.contains(&name) {
                let kind = find_part(&self.types, name)?;
                (kind.patch)(world, entity, &(kind.adapt)(&value)?)?;
            }
        }
        world.insert_resource(slots::Everyone::default());
        let mut shared = self.types.resources().iter();
        if let (Some(kind), Some(value)) = (shared.find(|kind| is_loose(kind.path)), kept.shared) {
            (kind.patch)(world, &(kind.adapt)(&value)?)?;
        }
        Ok(())
    }

    pub fn poll(&mut self, world: &mut World) -> Result<Option<Reload>> {
        if self.looked.elapsed() < LOOK {
            return Ok(None);
        }
        self.looked = Instant::now();
        let now = stamps(&self.folder);
        if now == self.stamps {
            return Ok(None);
        }
        let Ok((known, texts)) = read(&now) else {
            return Ok(None);
        };
        self.stamps = now;
        if known == self.known {
            return Ok(None);
        }
        let old: Vec<_> = self.types.components().iter().map(part_name).collect();
        let kept = self.take_out(world)?;
        wear(&known, &self.stamps, &texts);
        self.known = known;
        (self.schedule, self.types) = plan(world)?;
        self.put_back(world, kept)?;
        self.number += 1;
        let new: Vec<_> = self.types.components().iter().map(part_name).collect();
        let loose = |name: &&&'static str| {
            self.known
                .pages
                .iter()
                .any(|page| page.part.as_deref() == Some(**name))
        };
        Ok(Some(Reload {
            number: self.number,
            migrated: new.iter().filter(loose).copied().collect(),
            removed: old.into_iter().filter(|name| !new.contains(name)).collect(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use crate::scene;
    use crate::session::Session;
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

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
}

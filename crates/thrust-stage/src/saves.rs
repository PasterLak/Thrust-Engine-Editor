use crate::keys::{read_binds, write_binds};
use crate::scene;
use crate::session::Session;
use crate::settings::read;
use crate::widgets::all;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use thrust_core::{Error, Result};
use thrust_play::{Bind, Binds, Level, Menu, Mix, Saves, slot};

const VERSION: u64 = 1;
const START: &str = "save-";
const END: &str = ".json";
const MEMORY: &str = "memory.json";
const PASSING: [&str; 7] = ["Answers", "Controls", "Level", "Mix", "Radio", "Saves", "Touches"];

#[derive(Default)]
pub struct Shelf {
    folder: PathBuf,
    memory: Option<Saves>,
    mix: Option<Mix>,
    keys: Vec<Bind>,
    keeps_mix: bool,
}

fn write(path: &Path, value: &Value) -> Result<()> {
    let wrap = || Error::wrap("game.save", path.display().to_string());
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(wrap())?;
    }
    let fresh = path.with_extension("new");
    std::fs::write(&fresh, value.to_string()).map_err(wrap())?;
    std::fs::rename(&fresh, path).map_err(wrap())
}

pub fn home(game: &str) -> Option<PathBuf> {
    let set = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let base = if cfg!(windows) {
        set("APPDATA")
    } else if cfg!(target_os = "macos") {
        set("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        set("XDG_DATA_HOME").or_else(|| set("HOME").map(|home| home.join(".local/share")))
    };
    base.map(|base| base.join(slot(game)).join("saves"))
}

impl Shelf {
    pub fn new(folder: PathBuf, keeps_mix: bool) -> Self {
        Self {
            folder,
            memory: None,
            mix: None,
            keys: Vec::new(),
            keeps_mix,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{START}{name}{END}"))
    }

    fn slots(&self) -> Vec<String> {
        let files = std::fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let names = files.filter_map(|file| {
            let name = file.file_name().into_string().ok()?;
            Some(name.strip_prefix(START)?.strip_suffix(END)?.to_owned())
        });
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    }

    fn remembered(&mut self) -> Saves {
        let value = read(&self.folder.join(MEMORY)).unwrap_or_default();
        let known = value.get("known").and_then(Value::as_object);
        let known = known.into_iter().flatten();
        let words = known.filter_map(|(name, words)| Some((name.clone(), words.as_str()?.to_owned())));
        let (names, words) = words.unzip();
        self.keys = read_binds(value.get("keys"));
        let level = |name: &str| Some(value.get("mix")?.get(name)?.as_f64()? as f32);
        if let (Some(volume), Some(music), Some(effects)) =
            (level("volume"), level("music"), level("effects"))
        {
            self.mix = Some(Mix {
                volume,
                music,
                effects,
            });
        }
        Saves {
            slots: self.slots(),
            names,
            words,
            ..Saves::default()
        }
    }

    fn write_memory(&self, saves: &Saves, mix: Option<Mix>) -> Result<()> {
        let known = saves.names.iter().zip(&saves.words);
        let known: Map<_, _> = known.map(|(name, words)| (name.clone(), json!(words))).collect();
        let mix = mix.map(|mix| json!({ "volume": mix.volume, "music": mix.music, "effects": mix.effects }));
        write(
            &self.folder.join(MEMORY),
            &json!({ "known": known, "mix": mix, "keys": write_binds(&self.keys) }),
        )
    }
}

impl Session {
    pub(crate) fn unpack(&mut self) {
        let saves = match self.shelf.memory.take() {
            Some(saves) => saves,
            None => {
                let saves = self.shelf.remembered();
                if self.shelf.keeps_mix
                    && let Some(mix) = self.shelf.mix
                {
                    self.world.insert_resource(mix);
                }
                if self.shelf.keeps_mix
                    && let Some(mut binds) = self.world.resource_mut::<Binds>()
                {
                    binds.recall(&self.shelf.keys);
                }
                saves
            }
        };
        self.world.insert_resource(saves);
    }

    pub(crate) fn pack(&mut self) {
        self.shelf.memory = self.world.resource::<Saves>().cloned();
    }

    fn picture(&mut self) -> Value {
        let name = self.world.resource::<Level>().map(|level| level.name.clone());
        let (world, registry) = self.parts();
        let mut things = Vec::new();
        for entity in world.entities() {
            let thing = world.get::<thrust_play::Thing>(entity);
            let (id, parent) = thing.map_or((0, 0), |thing| (thing.id, thing.parent));
            things.push(
                json!({ "id": id, "parent": parent, "parts": scene::parts_of(world, registry, entity) }),
            );
        }
        let mut world = scene::resources(world, registry);
        if let Value::Object(world) = &mut world {
            world.retain(|name, _| !PASSING.contains(&name.as_str()));
        }
        json!({ "version": VERSION, "scene": name, "world": world, "things": things })
    }

    fn close_menus(&mut self) -> Result<()> {
        for entity in all::<Menu>(&mut self.world)? {
            if let Some(mut menu) = self.world.get_mut::<Menu>(entity) {
                menu.open = false;
            }
        }
        Ok(())
    }

    pub(crate) fn keep_saves(&mut self) -> Result<Option<(String, Vec<String>)>> {
        let mix = self.world.resource::<Mix>().copied();
        let Some(mut saves) = self.world.resource_mut::<Saves>() else {
            return Ok(None);
        };
        let (save, load) = (std::mem::take(&mut saves.save), std::mem::take(&mut saves.load));
        let fresh = std::mem::take(&mut saves.fresh);
        let known = fresh.then(|| saves.clone());
        let turned = self.shelf.keeps_mix && mix != self.shelf.mix.or(Some(Mix::default()));
        let rebound = self.world.resource_mut::<Binds>().and_then(|mut binds| {
            let fresh = std::mem::take(&mut binds.fresh) && self.shelf.keeps_mix;
            fresh.then(|| binds.changed())
        });
        let bound = rebound.map(|keys| self.shelf.keys = keys).is_some();
        let held = self
            .world
            .resource::<thrust_play::Controls>()
            .is_some_and(|controls| controls.held(thrust_play::Button::Click));
        if fresh || bound || (turned && !held) {
            let known = known.or_else(|| self.world.resource::<Saves>().cloned());
            let kept = if self.shelf.keeps_mix { mix } else { None };
            self.shelf.write_memory(&known.unwrap_or_default(), kept)?;
            self.shelf.mix = kept;
        }
        if !save.is_empty() {
            let picture = self.picture();
            write(&self.shelf.path(&save), &picture)?;
            let slots = self.shelf.slots();
            if let Some(mut saves) = self.world.resource_mut::<Saves>() {
                saves.slots = slots;
            }
        }
        if load.is_empty() || !self.shelf.path(&load).is_file() {
            return Ok(None);
        }
        let picture = read(&self.shelf.path(&load))?;
        if picture.get("version").and_then(Value::as_u64) != Some(VERSION) {
            return Err(Error::new(
                "game.save",
                format!("{load} was saved by another version"),
            ));
        }
        let name = picture.get("scene").and_then(Value::as_str).unwrap_or_default();
        let problems = self.enter(&picture, name)?;
        self.close_menus()?;
        Ok(Some((name.to_owned(), problems)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memories_and_slots_come_back_from_the_disk() {
        let folder = std::env::temp_dir().join(format!("thrust-saves-{}", std::process::id()));
        let shelf = Shelf::new(folder.clone(), true);
        let mut saves = Saves::default();
        saves.remember("best", "12");
        let mix = Mix {
            volume: 0.5,
            ..Mix::default()
        };
        shelf.write_memory(&saves, Some(mix)).unwrap();
        write(&shelf.path("two"), &json!({ "version": VERSION })).unwrap();
        write(&shelf.path("one"), &json!({ "version": VERSION })).unwrap();
        let mut again = Shelf::new(folder.clone(), true);
        let known = again.remembered();
        assert_eq!((known.number("best"), again.mix), (12.0, Some(mix)));
        assert!(known.slots == ["one", "two"] && known.has("one") && !known.has("three"));
        std::fs::remove_dir_all(folder).unwrap();
    }
}

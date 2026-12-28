use super::*;
use crate::home::{read, write};
use crate::links::{Link, Source, count_changes, gather, renew, roots};
use crate::project::slug_of;
use std::path::Path;
use thrust_core::Error;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bond {
    Push,
    Pull,
    Free,
    All,
}

fn show(name: &str, things: &[Thing]) -> String {
    let list: Vec<_> = things.iter().map(Thing::show).collect();
    format!("{:#}\n", json!({ "version": 1, "name": name, "things": list }))
}

fn read_prefab(path: &Path) -> Result<Vec<Thing>> {
    let value = read(path)?;
    let things = value.get("things").and_then(Value::as_array);
    let things = things.into_iter().flatten().map(|thing| Thing {
        id: number(thing, "id") as u32,
        parent: number(thing, "parent") as u32,
        parts: thing
            .get("parts")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
        link: None,
        order: Vec::new(),
    });
    let things: Vec<_> = things.collect();
    if things.is_empty() {
        return Err(Error::new(
            "editor.prefab",
            format!("{} is empty", path.display()),
        ));
    }
    Ok(things)
}

pub(super) fn own_name(folder: &Path, path: &Path) -> String {
    let inner = path.strip_prefix(folder).unwrap_or(path);
    let inner = if inner.is_absolute() {
        Path::new(inner.file_name().unwrap_or_default())
    } else {
        inner
    };
    inner.with_extension("").to_string_lossy().replace('\\', "/")
}

impl Work {
    pub fn put_prefab(&mut self, path: &Path, at: Option<Vec3>) {
        let mut things = match read_prefab(path) {
            Ok(things) => things,
            Err(error) => return self.tell(error.message, Mood::Bad),
        };
        let name = own_name(&self.project.root.join("prefabs"), path);
        let at = at.unwrap_or_else(|| self.spot());
        if things.iter().filter(|thing| thing.parent == 0).count() == 1 {
            for thing in &mut things {
                thing.link = Some(Link {
                    prefab: name.clone(),
                    id: thing.id,
                    top: thing.parent == 0,
                });
            }
        }
        self.put(&things, at);
    }

    pub fn save_prefab(&mut self) {
        if self.tops().len() > 1 {
            self.arrange(crate::arrange::Order::Group);
        }
        let mut things = self.lifted();
        let first = things.iter().find(|thing| thing.parent == 0);
        let Some((name, place)) = first.map(|thing| (thing.name().to_owned(), thing.parts.get("Place")))
        else {
            return;
        };
        let middle = place.map_or(Vec3::ZERO, |place| local_of(place)[0]) * Vec3::new(1.0, 0.0, 1.0);
        for thing in things.iter_mut().filter(|thing| thing.parent == 0) {
            if let Some(place) = thing.parts.get_mut("Place") {
                place["position"] = triple(local_of(place)[0] - middle);
            }
        }
        let folder = self.project.root.join("prefabs");
        let slug = slug_of(&name);
        let mut names = std::iter::once(slug.clone()).chain((2..).map(|number| format!("{slug}_{number}")));
        let path = names.find_map(|name| {
            let path = folder.join(format!("{name}.json"));
            (!path.exists()).then_some(path)
        });
        let text = show(&name, &things);
        let Some(path) = path else { return };
        match write(&path, text.as_bytes()) {
            Ok(()) => {
                let ids: Vec<_> = things.iter().map(|thing| thing.id).collect();
                let root = things
                    .iter()
                    .find(|thing| thing.parent == 0)
                    .map_or(0, |thing| thing.id);
                let own = path.file_stem().unwrap_or_default().to_string_lossy();
                self.link_all(&ids, root, &own);
                let text = format!("{}: {name}", self.t("prefab.saved"));
                self.tell(text, Mood::Good);
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    fn prefab_path(&self, name: &str) -> PathBuf {
        self.project.root.join("prefabs").join(format!("{name}.json"))
    }

    fn source(&mut self, name: &str) -> Option<Arc<Vec<Thing>>> {
        if let Some(known) = self.sources.get(name) {
            return known.clone();
        }
        let things = read_prefab(&self.prefab_path(name)).ok().map(Arc::new);
        self.sources.insert(name.to_owned(), things.clone());
        things
    }

    pub fn bond_of(&self, id: u32) -> Option<(u32, String)> {
        let name = &self.document.state.find(id)?.link.as_ref()?.prefab;
        let mut next = id;
        for _ in 0..32 {
            let thing = self.document.state.find(next)?;
            if let Some(link) = thing.link.as_ref()
                && link.top
                && link.prefab == *name
            {
                return Some((next, name.clone()));
            }
            next = thing.parent;
        }
        None
    }

    pub fn bond_changes(&mut self) -> Option<(String, Option<usize>)> {
        let (root, name) = self.bond_of(self.selection)?;
        let key = (self.document.edition, root);
        if self.counted.0 != key || self.counted.1.is_none() {
            let source = self.source(&name);
            let count = source.map(|source| count_changes(&self.document.state, root, &name, &source));
            self.counted = (key, Some(count));
        }
        Some((name, self.counted.1.flatten()))
    }

    pub fn link_all(&mut self, ids: &[u32], root: u32, name: &str) {
        let merge = format!("link {}", self.document.changes);
        self.edit(&merge, |state| {
            for id in ids {
                let link = Link {
                    prefab: name.to_owned(),
                    id: *id,
                    top: *id == root,
                };
                state.change(*id, |thing| thing.link = Some(link));
            }
        });
    }

    pub fn bond(&mut self, bond: Bond) {
        let Some((root, name)) = self.bond_of(self.selection) else {
            return;
        };
        let outcome = match bond {
            Bond::Push => self.push_bond(root, &name),
            Bond::Pull => {
                self.pull_bond(root, &name);
                Ok(())
            }
            Bond::Free => {
                let family = self.document.state.family(root);
                self.edit("", |state| {
                    for id in family {
                        state.change(id, |thing| {
                            if thing.link.as_ref().is_some_and(|link| link.prefab == name) {
                                thing.link = None;
                            }
                        });
                    }
                });
                Ok(())
            }
            Bond::All => {
                let mut all = roots(&self.document.state, &name);
                all.retain(|id| *id != root);
                all.insert(0, root);
                self.choose(all);
                Ok(())
            }
        };
        if let Err(error) = outcome {
            self.tell(error.message, Mood::Bad);
        }
    }

    fn pull_bond(&mut self, root: u32, name: &str) {
        let Some(new) = self.source(name) else {
            let text = format!("{}: {name}", self.t("bond.missing"));
            return self.tell(text, Mood::Bad);
        };
        let source = Source {
            name,
            old: &new,
            new: &new,
        };
        let mut state = self.document.state.clone();
        renew(&mut state, root, &source, true, &mut || self.document.fresh_id());
        self.edit("", |own| own.things = state.things);
        if self.selected().is_none() {
            self.select(root);
        }
    }

    fn push_bond(&mut self, root: u32, name: &str) -> Result<()> {
        let old = self.source(name).unwrap_or_default();
        let (new, ids) = gather(&self.document.state, root, name, &old);
        let title = new.first().map_or(name, Thing::name).to_owned();
        self.calm()?;
        write(&self.prefab_path(name), show(&title, &new).as_bytes())?;
        let source = Source {
            name,
            old: &old,
            new: &new,
        };
        let mut state = self.document.state.clone();
        for (id, own) in ids {
            state.change(id, |thing| {
                thing.link = Some(Link {
                    prefab: name.to_owned(),
                    id: own,
                    top: id == root,
                });
            });
        }
        let mut count = 0;
        for other in roots(&state, name).into_iter().filter(|id| *id != root) {
            renew(&mut state, other, &source, false, &mut || {
                self.document.fresh_id()
            });
            count += 1;
        }
        self.edit("", |own| own.things = state.things);
        let scenes = self.scenes.iter().filter(|scene| **scene != self.scene);
        let paths: Vec<_> = scenes.map(|scene| self.project.scene_path(scene)).collect();
        for path in paths {
            count += renew_file(&path, &source)?;
        }
        self.sources.insert(name.to_owned(), Some(Arc::new(new)));
        self.counted.1 = None;
        let text = format!("{}: {name}  ·  {count}", self.t("bond.pushed"));
        self.tell(text, Mood::Good);
        Ok(())
    }

    pub(super) fn relink(&mut self, old: &str, new: &str) -> Result<()> {
        self.document.relink(old, new);
        self.calm()?;
        self.sources.clear();
        self.counted.1 = None;
        let scenes = self.scenes.iter().filter(|scene| **scene != self.scene);
        for path in scenes.map(|scene| self.project.scene_path(scene)) {
            let Ok(mut state) = Document::open(&path).map(|document| document.state) else {
                continue;
            };
            if state.relink(old, new) {
                write(&path, format!("{:#}\n", state.show()).as_bytes())?;
            }
        }
        Ok(())
    }
}

fn renew_file(path: &Path, source: &Source) -> Result<usize> {
    if !path.is_file() {
        return Ok(0);
    }
    let mut document = Document::open(path)?;
    let mut state = document.state.clone();
    let found = roots(&state, source.name);
    for root in &found {
        renew(&mut state, *root, source, false, &mut || document.fresh_id());
    }
    if !found.is_empty() {
        write(path, format!("{:#}\n", state.show()).as_bytes())?;
    }
    Ok(found.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefab_in_a_folder_keeps_the_folder_in_its_name() {
        let folder = Path::new("game").join("prefabs");
        let name = |path: &str| own_name(&folder, &folder.join(path));
        assert_eq!(name("lamp.json"), "lamp");
        assert_eq!(name("world/street_lamp.json"), "world/street_lamp");
    }
}

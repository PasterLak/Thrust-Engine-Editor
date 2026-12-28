use super::*;
use crate::document::text_of;
use crate::home::{read, write};
use crate::links::{Link, Source, count_changes, gather, members, renew, roots};
use crate::project::{PREFABS, slug_of};
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use thrust_core::Error;
use thrust_play::copies::{self, Prefabs};

pub(super) type Fetched = Receiver<Option<Arc<Vec<Thing>>>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bond {
    Push,
    Pull,
    Free,
    All,
    Open,
    Bare,
}

fn list_of(things: &[Value]) -> Result<Vec<Thing>> {
    let state = State::read(&json!({ "version": 1, "things": things }))?;
    Ok(state.things.iter().map(|thing| Thing::clone(thing)).collect())
}

fn show(root: &Path, name: &str, things: &[Thing]) -> String {
    let list: Vec<_> = things.iter().map(Thing::show).collect();
    let list = Prefabs::new(root).fold(&list);
    format!("{:#}\n", json!({ "version": 1, "name": name, "things": list }))
}

fn read_prefab(root: &Path, name: &str) -> Result<Vec<Thing>> {
    let mut prefabs = Prefabs::new(root);
    let things = prefabs.get(name).ok_or_else(|| {
        let path = prefabs.path(name);
        Error::new("editor.prefab", format!("{} is empty or damaged", path.display()))
    });
    list_of(&things?)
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
        let name = own_name(&self.project.root.join("prefabs"), path);
        if self.would_loop(&name) {
            let text = self.t("prefab.loop");
            return self.tell(text, Mood::Bad);
        }
        let mut things = match read_prefab(&self.project.root, &name) {
            Ok(things) => things,
            Err(error) => return self.tell(error.message, Mood::Bad),
        };
        let at = at.unwrap_or_else(|| self.spot());
        for thing in &mut things {
            thing.link = Some(Link::new(&name, thing.id, thing.parent == 0));
        }
        self.put(&things, at);
    }

    pub fn is_prefab_open(&self) -> bool {
        self.scene.starts_with(PREFABS)
    }

    fn would_loop(&self, name: &str) -> bool {
        let own = self.scene.strip_prefix(PREFABS);
        own.is_some_and(|own| Prefabs::new(&self.project.root).holds(name, own))
    }

    pub(super) fn keep_one_root(&mut self, before: &State) -> Vec<Value> {
        let roots = |state: &State| -> Vec<u32> {
            let things = state.things.iter().filter(|thing| thing.parent == 0);
            things.map(|thing| thing.id).collect()
        };
        let (old, new) = (roots(before), roots(&self.document.state));
        let Some(root) = old
            .first()
            .filter(|root| new.contains(root))
            .or(new.first())
            .copied()
        else {
            return Vec::new();
        };
        let loose: Vec<_> = new.into_iter().filter(|id| *id != root).collect();
        if loose.is_empty() {
            return Vec::new();
        }
        let above = self.still(root);
        let places: Vec<_> = loose
            .into_iter()
            .map(|id| (id, crate::edits::place_in(&above, &self.still(id))))
            .collect();
        self.document.amend(|state| {
            for (id, place) in places {
                state.change(id, |thing| {
                    thing.parent = root;
                    if thing.parts.contains_key("Place") {
                        thing.parts.insert("Place".into(), place);
                    }
                });
            }
        })
    }

    pub fn is_bared(&self, id: u32) -> bool {
        self.bond_of(id)
            .is_some_and(|(root, _)| self.bared.contains(&root))
    }

    pub fn prefab_scene(&self, path: &Path) -> String {
        let name = own_name(&self.project.root.join("prefabs"), path);
        format!("{PREFABS}{name}")
    }

    pub fn open_prefab(&mut self, name: &str) {
        if !self.prefab_path(name).is_file() {
            let text = format!("{}: {name}", self.t("bond.missing"));
            return self.tell(text, Mood::Bad);
        }
        self.open_scene(&format!("{PREFABS}{name}"));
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
        let folder = self.prefab_folder();
        let slug = slug_of(&name);
        let mut names = std::iter::once(slug.clone()).chain((2..).map(|number| format!("{slug}_{number}")));
        let path = names.find_map(|name| {
            let path = folder.join(format!("{name}.json"));
            (!path.exists()).then_some(path)
        });
        let text = show(&self.project.root, &name, &things);
        let Some(path) = path else { return };
        match write(&path, text.as_bytes()) {
            Ok(()) => {
                let ids: Vec<_> = things.iter().map(|thing| thing.id).collect();
                let root = things
                    .iter()
                    .find(|thing| thing.parent == 0)
                    .map_or(0, |thing| thing.id);
                let own = own_name(&self.project.root.join("prefabs"), &path);
                self.link_all(&ids, root, &own);
                let text = format!("{}: {name}", self.t("prefab.saved"));
                self.tell(text, Mood::Good);
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    fn prefab_folder(&self) -> PathBuf {
        let root = self.project.root.join("prefabs");
        match self.folder.strip_prefix(PREFABS) {
            Some(inner) => root.join(inner),
            None => root,
        }
    }

    fn prefab_path(&self, name: &str) -> PathBuf {
        self.project.root.join("prefabs").join(format!("{name}.json"))
    }

    fn source(&mut self, name: &str) -> Option<Arc<Vec<Thing>>> {
        if let Some(known) = self.sources.get(name) {
            return known.clone();
        }
        let things = read_prefab(&self.project.root, name).ok().map(Arc::new);
        self.sources.insert(name.to_owned(), things.clone());
        things
    }

    pub(super) fn forget_sources(&mut self) {
        self.sources.clear();
        self.fetching = None;
    }

    fn seek_source(&mut self, name: &str) {
        if self.fetching.as_ref().is_some_and(|(wanted, _)| wanted == name) {
            return;
        }
        let (tell, news) = channel();
        let (root, wanted) = (self.project.root.clone(), name.to_owned());
        std::thread::spawn(move || {
            let _ = tell.send(read_prefab(&root, &wanted).ok().map(Arc::new));
        });
        self.fetching = Some((name.to_owned(), news));
    }

    pub fn is_fetching(&self) -> bool {
        self.fetching.is_some()
    }

    pub(super) fn poll_sources(&mut self) -> bool {
        let Some((name, news)) = &self.fetching else {
            return false;
        };
        match news.try_recv() {
            Ok(things) => {
                self.sources.insert(name.clone(), things);
                self.fetching = None;
            }
            Err(TryRecvError::Disconnected) => {
                self.sources.insert(name.clone(), None);
                self.fetching = None;
            }
            Err(TryRecvError::Empty) => return false,
        }
        true
    }

    pub fn bond_of(&self, id: u32) -> Option<(u32, String)> {
        let mut next = id;
        for _ in 0..32 {
            let thing = self.document.state.find(next)?;
            if let Some(link) = thing.link.as_ref().filter(|link| link.top) {
                return Some((next, link.prefab.clone()));
            }
            next = thing.parent;
        }
        None
    }

    pub fn bond_changes(&mut self) -> Option<(String, Option<usize>)> {
        let (root, name) = self.bond_of(self.selection)?;
        let key = (self.document.edition, root);
        if self.counted.0 != key || self.counted.1.is_none() {
            if !self.sources.contains_key(&name) {
                self.seek_source(&name);
                return Some((name, Some(0)));
            }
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
                let link = Link::new(name, *id, *id == root);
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
                self.free_bond(root, &name);
                Ok(())
            }
            Bond::Open => {
                self.open_prefab(&name);
                Ok(())
            }
            Bond::Bare => {
                if !self.bared.remove(&root) {
                    self.bared.insert(root);
                    self.folded.remove(&root);
                }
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

    fn free_bond(&mut self, root: u32, name: &str) {
        let source = self.source(name).unwrap_or_default();
        let members = members(&self.document.state, root, name);
        let inner: HashMap<u32, Option<Link>> = source
            .iter()
            .filter_map(|thing| Some((*members.get(&thing.id)?, thing.link.clone())))
            .collect();
        self.edit("", |state| {
            for id in members.into_values() {
                let link = inner.get(&id).cloned().flatten();
                state.change(id, |thing| thing.link = link);
            }
        });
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
        let mut prefabs = Prefabs::new(&self.project.root);
        let mut inner = new.iter().filter_map(|thing| thing.link.as_ref());
        if inner.any(|link| prefabs.holds(&link.prefab, name)) {
            return Err(Error::new("editor.prefab", self.t("prefab.loop")));
        }
        let title = new.first().map_or(name, Thing::name).to_owned();
        self.calm()?;
        write(
            &self.prefab_path(name),
            show(&self.project.root, &title, &new).as_bytes(),
        )?;
        let source = Source {
            name,
            old: &old,
            new: &new,
        };
        let mut state = self.document.state.clone();
        for (id, own) in ids {
            state.change(id, |thing| {
                thing.link = Some(Link::new(name, own, id == root));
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
        self.fetching = None;
        self.sources.insert(name.to_owned(), Some(Arc::new(new)));
        self.counted.1 = None;
        let text = format!("{}: {name}  ·  {count}", self.t("bond.pushed"));
        self.tell(text, Mood::Good);
        Ok(())
    }

    pub(super) fn relink(&mut self, old: &str, new: &str) -> Result<()> {
        self.document.relink(old, new);
        self.calm()?;
        self.forget_sources();
        self.counted.1 = None;
        let scenes = self.scenes.iter().filter(|scene| **scene != self.scene);
        let scenes = scenes.map(|scene| self.project.scene_path(scene));
        for path in scenes
            .chain(self.prefabs.iter().cloned())
            .filter(|path| path.is_file())
        {
            let Ok(mut value) = read(&path) else { continue };
            if copies::rename(&mut value, old, new) {
                write(&path, format!("{value:#}\n").as_bytes())?;
            }
        }
        if self.scene == format!("{PREFABS}{old}") {
            self.stay_at(&format!("{PREFABS}{new}"))?;
        }
        Ok(())
    }
}

fn renew_file(path: &Path, source: &Source) -> Result<usize> {
    if !path.is_file() {
        return Ok(0);
    }
    let raw = read(path)?;
    let own = |thing: &Value, name: &str| thing.get(name).and_then(Value::as_str) == Some(source.name);
    let things = raw.get("things").and_then(Value::as_array);
    let mut things = things.into_iter().flatten();
    if !things.any(|thing| thing.get("link").is_some_and(|link| own(link, "prefab"))) {
        let things = raw.get("things").and_then(Value::as_array);
        return Ok(things
            .into_iter()
            .flatten()
            .filter(|thing| own(thing, "copy"))
            .count());
    }
    let mut document = Document::open(path)?;
    let mut state = document.state.clone();
    let found = roots(&state, source.name);
    for root in &found {
        renew(&mut state, *root, source, false, &mut || document.fresh_id());
    }
    write(path, text_of(path, &state).as_bytes())?;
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

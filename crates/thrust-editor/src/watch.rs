use crate::ranges::Ranges;
use crate::remarks::{self, Remarks};
use crate::tongue::Tongue;
use crate::work::{Materials, Work};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use thrust_core::{Error, Result};
use thrust_play::places::{Census, Found, HOMES, Places};

const PAUSE: Duration = Duration::from_millis(200);
const LONGEST: Duration = Duration::from_secs(2);
const CALM: u32 = 20;
const DEEPEST: usize = 12;

type Stamps = BTreeMap<PathBuf, (SystemTime, u64)>;

pub type Scripts = Vec<(PathBuf, Vec<String>)>;

#[derive(Default)]
pub struct Changes {
    pub scripts: Option<(Scripts, Remarks, Ranges)>,
    pub shaders: Option<Vec<PathBuf>>,
    pub rules: Option<Vec<PathBuf>>,
    pub checks: Option<Vec<PathBuf>>,
    pub minds: Option<Vec<PathBuf>>,
    pub assets: Option<Vec<String>>,
    pub folders: Option<Vec<String>>,
    pub touched: Vec<String>,
    pub prefabs: Option<Vec<PathBuf>>,
    pub scenes: Option<Vec<String>>,
    pub materials: Option<Vec<PathBuf>>,
    pub known: Option<Materials>,
    pub settings: bool,
}

impl Changes {
    fn is_news(&self) -> bool {
        let texts = [&self.shaders, &self.rules, &self.checks, &self.minds];
        let files = [&self.prefabs, &self.materials];
        let names = [&self.assets, &self.scenes, &self.folders];
        self.settings
            || self.scripts.is_some()
            || texts.into_iter().chain(files).any(Option::is_some)
            || names.into_iter().any(Option::is_some)
    }
}

fn look(folder: &Path, depth: usize, found: &mut Stamps) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        if let Ok(data) = folder.metadata()
            && let Ok(time) = data.modified()
        {
            found.insert(folder.to_owned(), (time, data.len()));
        }
        return;
    };
    for entry in entries.flatten() {
        let Ok(data) = entry.metadata() else { continue };
        if data.is_dir() {
            if depth < DEEPEST {
                look(&entry.path(), depth + 1, found);
            }
        } else if let Ok(time) = data.modified() {
            found.insert(entry.path(), (time, data.len()));
        }
    }
}

fn stamps(folder: &Path) -> Stamps {
    let mut found = Stamps::new();
    look(folder, 0, &mut found);
    found
}

fn marked(files: &[PathBuf]) -> (Scripts, Remarks, Ranges) {
    let mut ranges = Ranges::default();
    let mut remarks = Remarks::new();
    let known = files.iter().filter(|path| Tongue::known(path));
    let mut parts = |path: &PathBuf| {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let parts = Tongue::of(path).parts(path, &text);
        remarks::gather(path, &text, &parts, &mut remarks);
        crate::ranges::gather(path, &text, &parts, &mut ranges);
        parts
    };
    let scripts = known.map(|path| (path.clone(), parts(path))).collect();
    (scripts, remarks, ranges)
}

struct Folder {
    path: PathBuf,
    told: Stamps,
    seen: Stamps,
    first: bool,
}

impl Folder {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            told: Stamps::new(),
            seen: Stamps::new(),
            first: true,
        }
    }

    fn poll(&mut self) -> Option<&Stamps> {
        let now = stamps(&self.path);
        let settled = now == self.seen;
        self.seen = now;
        if !self.first && (!settled || self.seen == self.told) {
            return None;
        }
        self.first = false;
        self.told = self.seen.clone();
        Some(&self.told)
    }
}

pub fn watch_code(root: &Path) -> Result<Receiver<()>> {
    let (tell, changes) = channel();
    let names = ["src", "crates", "examples", "tests", "assets", "Cargo.toml"];
    let mut folders: Vec<_> = names.iter().map(|name| Folder::new(root.join(name))).collect();
    folders.iter_mut().for_each(|folder| {
        folder.poll();
    });
    let work = move || {
        loop {
            thread::sleep(PAUSE);
            let changed = folders
                .iter_mut()
                .filter_map(|folder| folder.poll().map(|_| ()))
                .count();
            if changed > 0 && tell.send(()).is_err() {
                break;
            }
        }
    };
    thread::Builder::new()
        .name("watch".into())
        .spawn(work)
        .map_err(Error::wrap("editor.thread", "watch"))?;
    Ok(changes)
}

struct Shelf {
    root: PathBuf,
    places: Places,
    known: Places,
    seen: Census,
    told: Census,
    first: bool,
}

type Kinds<'c> = BTreeMap<&'c Path, &'c Found>;

fn by_path<'c>(census: &'c Census, kind: &str) -> Kinds<'c> {
    census.of(kind).map(|file| (file.path.as_path(), file)).collect()
}

impl Shelf {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            places: Places::of(root),
            known: Places::of(root),
            seen: Census::default(),
            told: Census::default(),
            first: true,
        }
    }

    fn paths(&self, kind: &str) -> Vec<PathBuf> {
        self.told.of(kind).map(|file| file.path.clone()).collect()
    }

    fn poll(&mut self) -> Changes {
        let mut changes = Changes::default();
        let places = Places::of(&self.root);
        let now = places.census();
        let settled = now == self.seen && places == self.places;
        (self.seen, self.places) = (now, places);
        let same = self.seen == self.told && self.places == self.known;
        if !self.first && (!settled || same) {
            return changes;
        }
        self.first |= self.places != self.known;
        self.known = self.places.clone();
        let old = std::mem::replace(&mut self.told, self.seen.clone());
        if self.first || old.folders != self.told.folders {
            changes.folders = Some(self.told.folders.clone());
        }
        let news: Vec<_> = HOMES
            .into_iter()
            .filter_map(|kind| {
                let (old, new) = (by_path(&old, kind), by_path(&self.told, kind));
                let fresh = new.iter().filter(|(path, file)| old.get(*path) != Some(*file));
                let gone = old.iter().filter(|(path, _)| !new.contains_key(*path));
                let touched: Vec<_> = fresh.chain(gone).map(|(path, _)| (*path).to_owned()).collect();
                (self.first || !touched.is_empty()).then_some((kind, touched))
            })
            .collect();
        self.first = false;
        let ids = |files: &[PathBuf]| -> Vec<String> {
            let ids = files.iter().map(|path| self.places.id("assets", path));
            ids.collect()
        };
        for (kind, touched) in news {
            let files = self.paths(kind);
            match kind {
                "scripts" => changes.scripts = Some(marked(&files)),
                "shaders" => changes.shaders = Some(files),
                "rules" => changes.rules = Some(files),
                "checks" => changes.checks = Some(files),
                "minds" => changes.minds = Some(files),
                "materials" => changes.materials = Some(files),
                "assets" => {
                    changes.assets = Some(ids(&files));
                    changes.touched = ids(&touched);
                }
                "prefabs" => changes.prefabs = Some(files),
                _ => {
                    let names = files.iter().map(|path| self.places.scene_name(path));
                    changes.scenes = Some(names.collect());
                }
            }
        }
        changes
    }
}

pub fn watch(root: &Path) -> Result<Receiver<Changes>> {
    let (tell, changes) = channel();
    let home = root.to_owned();
    let mut shelf = Shelf::new(root);
    let mut settings = Folder::new(root.join("thrust.json"));
    settings.poll();
    let work = move || {
        loop {
            let began = Instant::now();
            let mut changes = shelf.poll();
            let files = [&changes.materials, &changes.prefabs];
            if changes.scenes.is_some() || files.into_iter().any(Option::is_some) {
                changes.known = Some(Work::materials_of(&home));
            }
            changes.settings = settings.poll().is_some();
            if changes.is_news() && tell.send(changes).is_err() {
                break;
            }
            thread::sleep((began.elapsed() * CALM).clamp(PAUSE, LONGEST));
        }
    };
    thread::Builder::new()
        .name("watch".into())
        .spawn(work)
        .map_err(Error::wrap("editor.thread", "watch"))?;
    Ok(changes)
}

use crate::project::{SCENE_END, scene_name};
use crate::tongue::Tongue;
use crate::work::{Materials, Work};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use thrust_core::{Error, Result};

const PAUSE: Duration = Duration::from_millis(200);
const LONGEST: Duration = Duration::from_secs(2);
const CALM: u32 = 20;
const DEEPEST: usize = 12;
const FOLDER: (SystemTime, u64) = (UNIX_EPOCH, u64::MAX);

type Stamps = BTreeMap<PathBuf, (SystemTime, u64)>;

pub struct Changes {
    pub scripts: Option<Vec<(PathBuf, Vec<String>)>>,
    pub shaders: Option<Vec<PathBuf>>,
    pub rules: Option<Vec<PathBuf>>,
    pub minds: Option<Vec<PathBuf>>,
    pub assets: Option<Vec<String>>,
    pub folders: Vec<String>,
    pub touched: Vec<String>,
    pub prefabs: Option<Vec<PathBuf>>,
    pub scenes: Option<Vec<String>>,
    pub materials: Option<Materials>,
    pub settings: bool,
}

fn look(folder: &Path, depth: usize, folders: bool, found: &mut Stamps) {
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
            if folders {
                found.insert(entry.path(), FOLDER);
            }
            if depth < DEEPEST {
                look(&entry.path(), depth + 1, folders, found);
            }
        } else if let Ok(time) = data.modified() {
            found.insert(entry.path(), (time, data.len()));
        }
    }
}

fn stamps(folder: &Path, folders: bool) -> Stamps {
    let mut found = Stamps::new();
    look(folder, 0, folders, &mut found);
    found
}

fn marked(files: &Stamps) -> Vec<(PathBuf, Vec<String>)> {
    let known = files.keys().filter(|path| Tongue::known(path));
    let parts = |path: &PathBuf| {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        Tongue::of(path).parts(path, &text)
    };
    known.map(|path| (path.clone(), parts(path))).collect()
}

struct Folder {
    path: PathBuf,
    told: Stamps,
    seen: Stamps,
    first: bool,
    folders: bool,
    touched: Vec<PathBuf>,
}

impl Folder {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            told: Stamps::new(),
            seen: Stamps::new(),
            first: true,
            folders: false,
            touched: Vec::new(),
        }
    }

    fn poll(&mut self) -> Option<&Stamps> {
        let now = stamps(&self.path, self.folders);
        let settled = now == self.seen;
        self.seen = now;
        if !self.first && (!settled || self.seen == self.told) {
            return None;
        }
        self.first = false;
        let differs = |(path, stamp): &(&PathBuf, &(SystemTime, u64))| self.told.get(*path) != Some(*stamp);
        let gone = self
            .told
            .iter()
            .filter(|(path, _)| !self.seen.contains_key(*path));
        let fresh = self.seen.iter().filter(differs);
        let files = fresh.chain(gone).filter(|(_, stamp)| **stamp != FOLDER);
        self.touched = files.map(|(path, _)| path.clone()).collect();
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

pub fn watch(root: &Path) -> Result<Receiver<Changes>> {
    let (tell, changes) = channel();
    let (home, assets_root) = (root.to_owned(), root.join("assets"));
    let mut scripts = Folder::new(root.join("scripts"));
    let mut shaders = Folder::new(root.join("shaders"));
    let mut rules = Folder::new(root.join("rules"));
    let mut minds = Folder::new(root.join("minds"));
    let mut assets = Folder::new(assets_root.clone());
    assets.folders = true;
    let mut prefabs = Folder::new(root.join("prefabs"));
    let mut scenes = Folder::new(root.join("scenes"));
    let mut materials = Folder::new(root.join("materials"));
    let mut settings = Folder::new(root.join("thrust.json"));
    settings.poll();
    let work = move || {
        loop {
            let began = Instant::now();
            let scripts = scripts.poll().map(marked);
            let shaders: Option<Vec<_>> = shaders.poll().map(|files| files.keys().cloned().collect());
            let rules: Option<Vec<_>> = rules.poll().map(|files| files.keys().cloned().collect());
            let minds: Option<Vec<_>> = minds.poll().map(|files| files.keys().cloned().collect());
            let short = |path: &PathBuf| {
                let name = path.strip_prefix(&assets_root).ok()?;
                Some(name.to_string_lossy().replace('\\', "/"))
            };
            let lists = assets.poll().map(|files| {
                let (folders, files): (Vec<_>, Vec<_>) =
                    files.iter().partition(|(_, stamp)| **stamp == FOLDER);
                [files, folders].map(|list| list.into_iter().filter_map(|(path, _)| short(path)).collect())
            });
            let (names, folders): (Option<Vec<_>>, Vec<_>) = match lists {
                Some([names, folders]) => (Some(names), folders),
                None => (None, Vec::new()),
            };
            let touched = if names.is_some() {
                assets.touched.iter().filter_map(short).collect()
            } else {
                Vec::new()
            };
            let prefabs = prefabs.poll().map(|files| {
                let files = files
                    .keys()
                    .filter(|path| path.extension().is_some_and(|end| end == "json"));
                files.cloned().collect()
            });
            let scenes = scenes.poll().map(|files| {
                let paths = files
                    .keys()
                    .filter(|path| path.to_string_lossy().ends_with(SCENE_END));
                paths.map(|path| scene_name(path)).collect()
            });
            let materials = materials.poll().is_some() || scenes.is_some();
            let materials = materials.then(|| Work::materials_of(&home));
            let settings = settings.poll().is_some();
            let news = materials.is_some()
                || settings
                || scripts.is_some()
                || shaders.is_some()
                || rules.is_some()
                || minds.is_some()
                || names.is_some()
                || prefabs.is_some()
                || scenes.is_some();
            let changes = Changes {
                scripts,
                shaders,
                rules,
                minds,
                assets: names,
                folders,
                touched,
                prefabs,
                scenes,
                materials,
                settings,
            };
            if news && tell.send(changes).is_err() {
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

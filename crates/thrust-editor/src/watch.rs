use crate::project::{SCENE_END, scene_name};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, SystemTime};
use thrust_core::{Error, Result};

const PAUSE: Duration = Duration::from_millis(200);
const DEEPEST: usize = 12;

type Stamps = BTreeMap<PathBuf, (SystemTime, u64)>;

pub struct Changes {
    pub scripts: Option<Vec<PathBuf>>,
    pub assets: Option<Vec<String>>,
    pub touched: Vec<String>,
    pub prefabs: Option<Vec<PathBuf>>,
    pub scenes: Option<Vec<String>>,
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

struct Folder {
    path: PathBuf,
    told: Stamps,
    seen: Stamps,
    first: bool,
    touched: Vec<PathBuf>,
}

impl Folder {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            told: Stamps::new(),
            seen: Stamps::new(),
            first: true,
            touched: Vec::new(),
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
        let differs = |(path, stamp): &(&PathBuf, &(SystemTime, u64))| self.told.get(*path) != Some(*stamp);
        let gone = self.told.keys().filter(|path| !self.seen.contains_key(*path));
        let fresh = self.seen.iter().filter(differs).map(|(path, _)| path);
        self.touched = fresh.chain(gone).cloned().collect();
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
    let assets_root = root.join("assets");
    let mut scripts = Folder::new(root.join("scripts"));
    let mut assets = Folder::new(assets_root.clone());
    let mut prefabs = Folder::new(root.join("prefabs"));
    let mut scenes = Folder::new(root.join("scenes"));
    let work = move || {
        loop {
            let scripts = scripts.poll().map(|files| files.keys().cloned().collect());
            let short = |path: &PathBuf| {
                let name = path.strip_prefix(&assets_root).ok()?;
                Some(name.to_string_lossy().replace('\\', "/"))
            };
            let names: Option<Vec<_>> = assets
                .poll()
                .map(|files| files.keys().filter_map(short).collect());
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
            let news = scripts.is_some() || names.is_some() || prefabs.is_some() || scenes.is_some();
            let changes = Changes {
                scripts,
                assets: names,
                touched,
                prefabs,
                scenes,
            };
            if news && tell.send(changes).is_err() {
                break;
            }
            thread::sleep(PAUSE);
        }
    };
    thread::Builder::new()
        .name("watch".into())
        .spawn(work)
        .map_err(Error::wrap("editor.thread", "watch"))?;
    Ok(changes)
}

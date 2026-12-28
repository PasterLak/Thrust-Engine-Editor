use crate::project::{FOLDERS, SCENE_END, scene_name};
use crate::remarks::{self, Remarks};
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

pub type Scripts = Vec<(PathBuf, Vec<String>)>;

#[derive(Default)]
pub struct Changes {
    pub scripts: Option<(Scripts, Remarks)>,
    pub shaders: Option<Vec<PathBuf>>,
    pub rules: Option<Vec<PathBuf>>,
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
        let texts = [&self.shaders, &self.rules, &self.minds];
        let files = [&self.prefabs, &self.materials];
        let names = [&self.assets, &self.scenes, &self.folders];
        self.settings
            || self.scripts.is_some()
            || texts.into_iter().chain(files).any(Option::is_some)
            || names.into_iter().any(Option::is_some)
    }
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

fn marked(files: &[PathBuf]) -> (Scripts, Remarks) {
    let mut remarks = Remarks::new();
    let known = files.iter().filter(|path| Tongue::known(path));
    let mut parts = |path: &PathBuf| {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let parts = Tongue::of(path).parts(path, &text);
        remarks::gather(path, &text, &parts, &mut remarks);
        parts
    };
    let scripts = known.map(|path| (path.clone(), parts(path))).collect();
    (scripts, remarks)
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

struct Shelf {
    root: PathBuf,
    kinds: Vec<(&'static str, Folder)>,
}

impl Shelf {
    fn new(root: &Path) -> Self {
        let kind = |name: &'static str| {
            let mut folder = Folder::new(root.join(name));
            folder.folders = true;
            (name, folder)
        };
        Self {
            root: root.to_owned(),
            kinds: FOLDERS.into_iter().map(kind).collect(),
        }
    }

    fn poll(&mut self) -> Vec<(&'static str, Vec<PathBuf>, Vec<PathBuf>)> {
        let mut news = Vec::new();
        for (name, folder) in &mut self.kinds {
            let files = folder.poll().map(|files| {
                let files = files.iter().filter(|(_, stamp)| **stamp != FOLDER);
                files.map(|(path, _)| path.clone()).collect::<Vec<_>>()
            });
            if let Some(mut files) = files {
                files.retain(|path| *path != folder.path);
                news.push((*name, files, folder.touched.clone()));
            }
        }
        news
    }

    fn folders(&self) -> Vec<String> {
        let mut found = Vec::new();
        for (name, folder) in &self.kinds {
            if folder.path.is_dir() {
                found.push((*name).to_owned());
            }
            let inner = folder.told.iter().filter(|(_, stamp)| **stamp == FOLDER);
            let inner = inner.filter_map(|(path, _)| short(&self.root, path));
            found.extend(inner);
        }
        found
    }
}

fn short(root: &Path, path: &Path) -> Option<String> {
    let name = path.strip_prefix(root).ok()?;
    Some(name.to_string_lossy().replace('\\', "/"))
}

pub fn watch(root: &Path) -> Result<Receiver<Changes>> {
    let (tell, changes) = channel();
    let (home, assets_root) = (root.to_owned(), root.join("assets"));
    let mut shelf = Shelf::new(root);
    let mut settings = Folder::new(root.join("thrust.json"));
    settings.poll();
    let work = move || {
        let mut known = Vec::new();
        loop {
            let began = Instant::now();
            let mut changes = Changes::default();
            for (name, files, touched) in shelf.poll() {
                let list = |files: &[PathBuf]| -> Vec<String> {
                    let names = files.iter().filter_map(|path| short(&assets_root, path));
                    names.collect()
                };
                match name {
                    "scripts" => changes.scripts = Some(marked(&files)),
                    "shaders" => changes.shaders = Some(files),
                    "rules" => changes.rules = Some(files),
                    "minds" => changes.minds = Some(files),
                    "materials" => changes.materials = Some(files),
                    "assets" => {
                        changes.assets = Some(list(&files));
                        changes.touched = list(&touched);
                    }
                    "prefabs" => {
                        let own = |path: &PathBuf| path.extension().is_some_and(|end| end == "json");
                        changes.prefabs = Some(files.into_iter().filter(own).collect());
                    }
                    _ => {
                        let own = files
                            .iter()
                            .filter(|path| path.to_string_lossy().ends_with(SCENE_END));
                        changes.scenes = Some(own.map(|path| scene_name(path)).collect());
                    }
                }
            }
            if changes.materials.is_some() || changes.scenes.is_some() {
                changes.known = Some(Work::materials_of(&home));
            }
            changes.settings = settings.poll().is_some();
            let folders = shelf.folders();
            if folders != known {
                known.clone_from(&folders);
                changes.folders = Some(folders);
            }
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

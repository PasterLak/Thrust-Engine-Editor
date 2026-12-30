#[cfg(test)]
mod tests;

use crate::document::{Document, State};
use crate::home::{read, write_through};
use crate::project::{material_path, read_materials};
use crate::saver::same;
use crate::words::{Language, find};
use serde_json::{Map, Value, json};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::SystemTime;
use thrust_core::Fnv;
use thrust_wire::text;

const EVERY: f64 = 2.0;
const SLOTS: usize = 8;

pub type Pages = Vec<(PathBuf, String)>;

pub struct Draft {
    pub scene: Option<(String, PathBuf, State)>,
    pub pages: Pages,
}

#[derive(Default)]
pub struct Kept {
    pub scene: Option<(String, State)>,
    pub materials: Map<String, Value>,
    pub pages: Pages,
}

enum Order {
    Write(Box<Draft>),
    Clear,
    Aside,
}

enum News {
    Ready(Option<Kept>),
    Failed(String),
}

pub struct Journal {
    orders: Option<Sender<Order>>,
    news: Receiver<News>,
    thread: Option<JoinHandle<()>>,
    ready: bool,
    kept: Option<Kept>,
    told: Option<u64>,
    since: Option<f64>,
    last: f64,
}

struct Slot {
    file: PathBuf,
    _lock: File,
}

pub fn folder() -> PathBuf {
    crate::home::folder().join("journal")
}

fn time_of(path: &Path) -> SystemTime {
    let time = path.metadata().and_then(|data| data.modified());
    time.unwrap_or(SystemTime::UNIX_EPOCH)
}

impl Slot {
    fn take(folder: &Path, root: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(folder)?;
        let name = root.file_name().unwrap_or_default().to_string_lossy();
        let real = root.canonicalize().unwrap_or_else(|_| root.to_owned());
        let hash = Fnv::default().write(real.to_string_lossy().as_bytes()).finish();
        let mut first = None;
        for number in 1..=SLOTS {
            let file = folder.join(format!("{name}-{hash:016x}-{number}.json"));
            let lock = File::create(file.with_extension("lock"))?;
            match lock.try_lock() {
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => continue,
                Err(TryLockError::Error(error)) => return Err(error),
            }
            let slot = Self { file, _lock: lock };
            if slot.file.is_file() {
                return Ok(slot);
            }
            first.get_or_insert(slot);
        }
        first.ok_or_else(|| std::io::Error::other("the project is open too many times"))
    }

    fn aside(&self) -> std::io::Result<()> {
        let folder = self.file.with_file_name("old");
        std::fs::create_dir_all(&folder)?;
        std::fs::rename(&self.file, folder.join(self.file.file_name().unwrap_or_default()))
    }

    fn find(&self, root: &Path) -> Option<Kept> {
        if !self.file.is_file() {
            return None;
        }
        let Ok(value) = read(&self.file) else {
            let _ = self.aside();
            return None;
        };
        let (kept, late) = sift(root, &value, time_of(&self.file));
        let _ = match (&kept, late) {
            (Some(_), _) => Ok(()),
            (None, true) => self.aside(),
            (None, false) => std::fs::remove_file(&self.file),
        };
        kept
    }

    fn obey(&self, order: Order) -> thrust_core::Result<()> {
        let done = match order {
            Order::Write(draft) => {
                return write_through(&self.file, format!("{}\n", show(&draft)).as_bytes());
            }
            Order::Clear if self.file.is_file() => std::fs::remove_file(&self.file),
            Order::Aside if self.file.is_file() => self.aside(),
            _ => Ok(()),
        };
        done.map_err(thrust_core::Error::wrap("editor.journal", self.file.display()))
    }
}

fn show(draft: &Draft) -> Value {
    let pages = draft.pages.iter();
    let pages: Vec<_> = pages
        .map(|(path, text)| json!({ "file": path, "text": text }))
        .collect();
    let scene = draft.scene.as_ref();
    json!({
        "scene": scene.map(|(name, file, state)| json!({
            "name": name, "file": file, "state": state.show(), "materials": *state.materials,
        })),
        "pages": pages,
    })
}

fn sift(root: &Path, value: &Value, time: SystemTime) -> (Option<Kept>, bool) {
    let (mut kept, mut late) = (Kept::default(), false);
    let mut fits = |path: &Path| {
        let old = time_of(path) > time;
        late |= old;
        !old
    };
    if let Some(scene) = value.get("scene").filter(|scene| scene.is_object()) {
        let path = PathBuf::from(text(scene, "file"));
        let own = scene.get("state").unwrap_or(&Value::Null);
        let known = Document::open(&path).ok().map(|document| document.state.show());
        if known.is_none_or(|known| !same(&known, own))
            && fits(&path)
            && let Ok(state) = State::read(own)
        {
            kept.scene = Some((text(scene, "name").to_owned(), state));
        }
        let (known, _) = read_materials(root);
        let known: Map<_, _> = known.into_iter().collect();
        let own = scene.get("materials").and_then(Value::as_object);
        for (name, value) in own.into_iter().flatten() {
            let whole = |known: &Value| crate::edits::merged(crate::work::blank_material(), known);
            let is_same = |known: &Value| same(known, value) || same(&whole(known), value);
            if !known.get(name).is_some_and(is_same) && fits(&material_path(root, name)) {
                kept.materials.insert(name.clone(), value.clone());
            }
        }
    }
    let pages = value.get("pages").and_then(Value::as_array);
    for page in pages.into_iter().flatten() {
        let (path, own) = (PathBuf::from(text(page, "file")), text(page, "text"));
        let known = std::fs::read(&path).unwrap_or_default();
        let known = String::from_utf8_lossy(&known).replace("\r\n", "\n");
        if known != own && fits(&path) {
            kept.pages.push((path, own.to_owned()));
        }
    }
    let some = kept.scene.is_some() || !kept.materials.is_empty() || !kept.pages.is_empty();
    (some.then_some(kept), late)
}

fn work(folder: &Path, root: &Path, orders: &Receiver<Order>, news: &Sender<News>) {
    let slot = match Slot::take(folder, root) {
        Ok(slot) => slot,
        Err(error) => {
            let _ = news.send(News::Failed(format!("{}: {error}", folder.display())));
            return;
        }
    };
    let _ = news.send(News::Ready(slot.find(root)));
    let mut failed = false;
    while let Ok(first) = orders.recv() {
        let mut last = None;
        for order in std::iter::once(first).chain(orders.try_iter()) {
            if matches!(order, Order::Aside) {
                let _ = slot.obey(order);
                last = None;
            } else {
                last = Some(order);
            }
        }
        let outcome = last.map_or(Ok(()), |order| slot.obey(order));
        if let Err(error) = &outcome
            && !failed
        {
            let _ = news.send(News::Failed(error.message.clone()));
        }
        failed = outcome.is_err();
    }
}

impl Kept {
    pub fn describe(&self, language: Language) -> String {
        let t = |key: &'static str| find(language, key).unwrap_or(key);
        let mut lines = vec![t("journal.text").to_owned()];
        let mut line = |key, names: Vec<String>| {
            if !names.is_empty() {
                lines.push(format!("{}: {}", t(key), names.join(", ")));
            }
        };
        let scene = self.scene.iter().map(|(name, _)| name.clone());
        line("things", scene.collect());
        line("drawer.materials", self.materials.keys().cloned().collect());
        let pages = self.pages.iter().filter_map(|(path, _)| path.file_name());
        let pages = pages.map(|name| name.to_string_lossy().into_owned());
        line("drawer.scripts", pages.collect());
        lines.join("\n")
    }
}

impl Journal {
    pub fn new(root: &Path) -> Self {
        Self::inside(folder(), root)
    }

    pub fn inside(folder: PathBuf, root: &Path) -> Self {
        let (orders, waiting) = channel();
        let (tell, news) = channel();
        let root = root.to_owned();
        let work = move || work(&folder, &root, &waiting, &tell);
        let thread = thread::Builder::new().name("journal".into()).spawn(work);
        Self {
            orders: Some(orders),
            news,
            thread: thread.ok(),
            ready: false,
            kept: None,
            told: None,
            since: None,
            last: 0.0,
        }
    }

    fn order(&self, order: Order) {
        if let Some(orders) = &self.orders {
            let _ = orders.send(order);
        }
    }

    fn hear(&mut self, news: News) -> Option<String> {
        match news {
            News::Ready(kept) => {
                (self.ready, self.kept) = (true, kept);
                None
            }
            News::Failed(text) => Some(text),
        }
    }

    pub fn poll(&mut self) -> Option<String> {
        let news = self.news.try_recv().ok()?;
        self.hear(news)
    }

    pub fn found(&self) -> Option<&Kept> {
        self.kept.as_ref()
    }

    pub fn is_written(&self) -> bool {
        self.told.is_some()
    }

    pub fn is_due(&mut self, now: f64, mark: Option<u64>) -> bool {
        if !self.ready || self.kept.is_some() {
            return false;
        }
        let Some(mark) = mark else {
            self.since = None;
            if self.told.take().is_some() {
                self.order(Order::Clear);
            }
            return false;
        };
        let since = *self.since.get_or_insert(now);
        let due = self.told != Some(mark) && now - since.max(self.last) >= EVERY;
        if due {
            (self.told, self.last) = (Some(mark), now);
        }
        due
    }

    pub fn write(&self, draft: Draft) {
        self.order(Order::Write(Box::new(draft)));
    }

    pub fn take(&mut self) -> Option<Kept> {
        let kept = self.kept.take();
        if kept.is_some() {
            self.told = Some(0);
        }
        kept
    }

    pub fn forget(&mut self) {
        (self.kept, self.told) = (None, None);
        self.order(Order::Clear);
    }

    pub fn put_aside(&mut self) {
        self.told = None;
        self.order(Order::Aside);
    }

    pub fn finish(&mut self, draft: Option<Draft>) {
        while !self.ready
            && let Ok(news) = self.news.recv()
        {
            self.hear(news);
        }
        match draft {
            Some(draft) => {
                if self.kept.take().is_some() {
                    self.order(Order::Aside);
                }
                self.order(Order::Write(Box::new(draft)));
            }
            None if self.kept.is_none() => self.order(Order::Clear),
            None => {}
        }
    }
}

impl Drop for Journal {
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

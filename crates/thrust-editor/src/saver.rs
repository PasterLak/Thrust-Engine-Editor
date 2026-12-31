use crate::document::State;
use crate::edits::merged;
use crate::home::{read, write_through};
use crate::project::material_path;
use crate::work::blank_material;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use thrust_core::{Error, Fnv, Result};

type Materials = Arc<Map<String, Value>>;

enum Order {
    Save(u64, State, bool),
    Answer(Sender<()>),
}

pub enum Outcome {
    Kept(u64),
    Failed(Error),
    Outside,
}

pub struct Saver {
    orders: Option<Sender<Order>>,
    pub done: Receiver<Outcome>,
    thread: Option<JoinHandle<()>>,
    path: PathBuf,
    seen: Arc<Mutex<u64>>,
}

struct Desk {
    path: PathBuf,
    root: PathBuf,
    known: Materials,
    seen: Arc<Mutex<u64>>,
}

pub fn same(one: &Value, two: &Value) -> bool {
    match (one, two) {
        (Value::Number(one), Value::Number(two)) => {
            let [one, two] = [one, two].map(|value| value.as_f64().unwrap_or(0.0));
            (one - two).abs() <= one.abs().max(two.abs()) * 1e-9
        }
        (Value::Array(one), Value::Array(two)) => {
            one.len() == two.len() && one.iter().zip(two).all(|(one, two)| same(one, two))
        }
        (Value::Object(one), Value::Object(two)) => alike(one, two),
        _ => one == two,
    }
}

pub fn alike(one: &Map<String, Value>, two: &Map<String, Value>) -> bool {
    let found = |(name, value): (&String, &Value)| two.get(name).is_some_and(|other| same(value, other));
    one.len() == two.len() && one.iter().all(found)
}

fn is_twin(one: &str, two: &str) -> bool {
    one.to_lowercase() == two.to_lowercase()
}

pub fn is_one_file(one: &Path, two: &Path) -> bool {
    match [one, two].map(std::fs::canonicalize) {
        [Ok(one), Ok(two)] => one == two,
        _ => false,
    }
}

/// Gives a file the letter case of `path` where the disk ignores case: there a write over `Gold.json` under the
/// name `gold.json` keeps the old spelling. Where case matters both are files of their own and stay.
fn spell(path: &Path) {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let found = entry.file_name();
        let twin = is_twin(&found.to_string_lossy(), &name.to_string_lossy());
        if found != name && twin && is_one_file(&entry.path(), path) {
            let _ = std::fs::rename(entry.path(), path);
        }
    }
}

pub fn print_of(path: &Path) -> u64 {
    std::fs::read(path).map_or(0, |bytes| Fnv::default().write(&bytes).finish())
}

impl Desk {
    fn file_of(&self, name: &str) -> PathBuf {
        material_path(&self.root, name)
    }

    fn is_foreign(&self, name: &str, value: Option<&Value>) -> bool {
        let path = self.file_of(name);
        if !path.is_file() {
            return false;
        }
        match read(&path) {
            Ok(found) => {
                let whole = merged(blank_material(), &found);
                let named = self.known.iter().filter(|(known, _)| is_twin(known, name));
                let mut known = named.map(|(_, known)| known).chain(value);
                !known.any(|known| same(known, &found) || same(known, &whole))
            }
            Err(_) => true,
        }
    }

    fn save(&mut self, state: &State, forced: bool) -> Result<bool> {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let same = Arc::ptr_eq(&self.known, &state.materials);
        let own = state.materials.iter();
        let fresh: Vec<_> = own
            .filter(|(name, value)| !same && self.known.get(*name) != Some(value))
            .collect();
        let gone: Vec<_> = self
            .known
            .keys()
            .filter(|name| !same && !state.materials.contains_key(*name))
            .collect();
        if !forced {
            let now = print_of(&self.path);
            let foreign = fresh
                .iter()
                .any(|(name, value)| self.is_foreign(name, Some(value)))
                || gone.iter().any(|name| self.is_foreign(name, None));
            if foreign || (now != 0 && now != *seen) {
                return Ok(false);
            }
        }
        let text = crate::document::text_of(&self.path, state);
        write_through(&self.path, text.as_bytes())?;
        *seen = Fnv::default().write(text.as_bytes()).finish();
        for (name, value) in fresh {
            let text = format!("{value:#}\n");
            let path = self.file_of(name);
            write_through(&path, text.as_bytes())?;
            spell(&path);
        }
        let kept = |path: &Path, name: &str| {
            let mut twins = state.materials.keys().filter(|own| is_twin(own, name));
            twins.any(|own| is_one_file(path, &self.file_of(own)))
        };
        for name in gone {
            let path = self.file_of(name);
            if !kept(&path, name) {
                let _ = std::fs::remove_file(path);
            }
        }
        self.known.clone_from(&state.materials);
        Ok(true)
    }
}

impl Saver {
    pub fn new(path: PathBuf, seen: u64, root: &Path, known: Materials) -> Result<Self> {
        let (orders, waiting) = channel::<Order>();
        let (tell, done) = channel();
        let seen = Arc::new(Mutex::new(seen));
        let mut desk = Desk {
            path: path.clone(),
            root: root.to_owned(),
            known,
            seen: seen.clone(),
        };
        let work = move || {
            while let Ok(first) = waiting.recv() {
                let (mut newest, mut answers) = (None, Vec::new());
                for order in std::iter::once(first).chain(waiting.try_iter()) {
                    match order {
                        Order::Save(number, state, forced) => newest = Some((number, state, forced)),
                        Order::Answer(answer) => answers.push(answer),
                    }
                }
                if let Some((number, state, forced)) = newest {
                    let _ = tell.send(match desk.save(&state, forced) {
                        Ok(true) => Outcome::Kept(number),
                        Ok(false) => Outcome::Outside,
                        Err(error) => Outcome::Failed(error),
                    });
                }
                for answer in answers {
                    let _ = answer.send(());
                }
            }
        };
        let thread = thread::Builder::new().name("save".into()).spawn(work);
        Ok(Self {
            orders: Some(orders),
            done,
            thread: Some(thread.map_err(Error::wrap("editor.thread", "save"))?),
            path,
            seen,
        })
    }

    pub fn is_outside(&self) -> bool {
        let Ok(seen) = self.seen.try_lock() else {
            return false;
        };
        let now = print_of(&self.path);
        now != 0 && now != *seen
    }

    fn order(&self, order: Order) {
        if let Some(orders) = &self.orders {
            let _ = orders.send(order);
        }
    }

    pub fn save(&self, number: u64, state: &State, forced: bool) {
        self.order(Order::Save(number, state.clone(), forced));
    }

    pub fn settle(&self) {
        let (answer, wait) = channel();
        self.order(Order::Answer(answer));
        let _ = wait.recv();
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn materials_become_files_and_leave_with_undo() {
        let root = std::env::temp_dir().join(format!("thrust-saver-{}", std::process::id()));
        let saver = Saver::new(root.join("scenes/a.scene.json"), 0, &root, Materials::default()).unwrap();
        let mut state = State::default();
        Arc::make_mut(&mut state.materials).insert("Gold".into(), json!({ "metal": 1.0 }));
        saver.save(1, &state, false);
        saver.settle();
        let file = root.join("materials/Gold.json");
        assert!(file.is_file() && root.join("scenes/a.scene.json").is_file());
        saver.save(2, &State::default(), false);
        saver.settle();
        assert!(!file.exists());
        drop(saver);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_material_renamed_by_case_keeps_its_file() {
        let root = std::env::temp_dir().join(format!("thrust-case-{}", std::process::id()));
        let saver = Saver::new(root.join("scenes/a.scene.json"), 0, &root, Materials::default()).unwrap();
        for name in ["Gold", "gold", "Gold"] {
            let mut state = State::default();
            Arc::make_mut(&mut state.materials).insert(name.into(), json!({ "metal": 1.0 }));
            saver.save(1, &state, false);
            saver.settle();
            assert!(matches!(saver.done.try_recv().unwrap(), Outcome::Kept(1)));
            let files = std::fs::read_dir(root.join("materials")).unwrap().flatten();
            let files: Vec<_> = files
                .map(|file| file.file_name().into_string().unwrap())
                .collect();
            assert_eq!(files, [format!("{name}.json")]);
        }
        drop(saver);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_last_digit_of_a_number_is_no_change() {
        let one = json!({ "color": [0.1, 1], "tiles": 0.549_019_634_723_663_3 });
        let near = json!({ "color": [0.1, 1.0], "tiles": 0.549_019_634_723_663_5 });
        assert!(same(&one, &near) && !same(&one, &json!({ "color": [0.2, 1], "tiles": 0.5 })));
    }

    #[test]
    fn changes_from_outside_are_not_written_over() {
        let root = std::env::temp_dir().join(format!("thrust-outside-{}", std::process::id()));
        let path = root.join("scenes/a.scene.json");
        let saver = Saver::new(path.clone(), 0, &root, Materials::default()).unwrap();
        let mut state = State::default();
        let next = |state: &State, forced: bool| {
            saver.save(1, state, forced);
            saver.settle();
            saver.done.try_recv().unwrap()
        };
        assert!(matches!(next(&state, false), Outcome::Kept(1)) && !saver.is_outside());
        std::fs::write(&path, "{}").unwrap();
        assert!(saver.is_outside());
        assert!(matches!(next(&state, false), Outcome::Outside));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
        assert!(matches!(next(&state, true), Outcome::Kept(1)) && !saver.is_outside());
        std::fs::create_dir_all(root.join("materials")).unwrap();
        std::fs::write(root.join("materials/Gold.json"), "<<<<<<< mine").unwrap();
        Arc::make_mut(&mut state.materials).insert("Gold".into(), json!({ "metal": 1.0 }));
        assert!(matches!(next(&state, false), Outcome::Outside));
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::write(&root, "").unwrap();
        assert!(matches!(next(&state, true), Outcome::Failed(_)));
        std::fs::remove_file(root).unwrap();
    }
}

use crate::document::State;
use crate::home::write;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};
use thrust_core::{Error, Result};

type Materials = Arc<Map<String, Value>>;

enum Order {
    Save(u64, State),
    Answer(Sender<()>),
}

pub struct Saver {
    orders: Option<Sender<Order>>,
    pub done: Receiver<Result<u64>>,
    thread: Option<JoinHandle<()>>,
}

fn save(path: &Path, folder: &Path, state: &State, known: &mut Materials) -> Result<()> {
    write(path, format!("{:#}\n", state.show()).as_bytes())?;
    if Arc::ptr_eq(known, &state.materials) {
        return Ok(());
    }
    for (name, value) in state.materials.iter() {
        if known.get(name) != Some(value) {
            let text = format!("{value:#}\n");
            write(&folder.join(format!("{name}.json")), text.as_bytes())?;
        }
    }
    for name in known.keys().filter(|name| !state.materials.contains_key(*name)) {
        let _ = std::fs::remove_file(folder.join(format!("{name}.json")));
    }
    known.clone_from(&state.materials);
    Ok(())
}

impl Saver {
    pub fn new(path: PathBuf, root: &Path, mut known: Materials) -> Result<Self> {
        let (orders, waiting) = channel::<Order>();
        let (tell, done) = channel();
        let folder = root.join("materials");
        let work = move || {
            while let Ok(first) = waiting.recv() {
                let (mut newest, mut answers) = (None, Vec::new());
                for order in std::iter::once(first).chain(waiting.try_iter()) {
                    match order {
                        Order::Save(number, state) => newest = Some((number, state)),
                        Order::Answer(answer) => answers.push(answer),
                    }
                }
                if let Some((number, state)) = newest {
                    let _ = tell.send(save(&path, &folder, &state, &mut known).map(|()| number));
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
        })
    }

    fn order(&self, order: Order) {
        if let Some(orders) = &self.orders {
            let _ = orders.send(order);
        }
    }

    pub fn save(&self, number: u64, state: &State) {
        self.order(Order::Save(number, state.clone()));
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
        let saver = Saver::new(root.join("scenes/a.scene.json"), &root, Materials::default()).unwrap();
        let mut state = State::default();
        Arc::make_mut(&mut state.materials).insert("Gold".into(), json!({ "metal": 1.0 }));
        saver.save(1, &state);
        saver.settle();
        let file = root.join("materials/Gold.json");
        assert!(file.is_file() && root.join("scenes/a.scene.json").is_file());
        saver.save(2, &State::default());
        saver.settle();
        assert!(!file.exists());
        drop(saver);
        std::fs::remove_dir_all(root).unwrap();
    }
}

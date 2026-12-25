use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use thrust_core::{Error, Result};
use thrust_ui::{CELL, CELLS};

const THREADS: usize = 3;

enum State {
    Asked,
    Ready(u32),
    Broken,
}

pub struct Thumbs {
    known: HashMap<PathBuf, (State, u64)>,
    orders: Sender<PathBuf>,
    done: Receiver<(PathBuf, Option<Vec<u8>>)>,
    used: u32,
    round: u64,
    pub fresh: Vec<(u32, Vec<u8>)>,
}

fn draw(path: &Path) -> Option<Vec<u8>> {
    let picture = image::open(path).ok()?.thumbnail(CELL, CELL).into_rgba8();
    let mut cell = image::RgbaImage::new(CELL, CELL);
    let (x, y) = ((CELL - picture.width()) / 2, (CELL - picture.height()) / 2);
    image::imageops::replace(&mut cell, &picture, x.into(), y.into());
    Some(cell.into_raw())
}

impl Thumbs {
    pub fn new() -> Result<Self> {
        let (orders, waiting) = channel::<PathBuf>();
        let waiting = Arc::new(Mutex::new(waiting));
        let (deliver, done) = channel();
        for number in 0..THREADS {
            let (waiting, deliver) = (waiting.clone(), deliver.clone());
            let work = move || {
                loop {
                    let next = waiting.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(path) = next else { break };
                    let picture = draw(&path);
                    if deliver.send((path, picture)).is_err() {
                        break;
                    }
                }
            };
            thread::Builder::new()
                .name(format!("thumbs-{number}"))
                .spawn(work)
                .map_err(Error::wrap("editor.thread", "thumbs"))?;
        }
        Ok(Self {
            known: HashMap::new(),
            orders,
            done,
            used: 0,
            round: 0,
            fresh: Vec::new(),
        })
    }

    fn cell(&mut self) -> Option<u32> {
        if self.used < CELLS {
            self.used += 1;
            return Some(self.used - 1);
        }
        let ready = self
            .known
            .iter()
            .filter(|(_, (state, seen))| matches!(state, State::Ready(_)) && *seen < self.round);
        let oldest = ready.min_by_key(|(_, (_, seen))| *seen)?.0.clone();
        match self.known.remove(&oldest) {
            Some((State::Ready(cell), _)) => Some(cell),
            _ => None,
        }
    }

    pub fn poll(&mut self) -> bool {
        self.round += 1;
        let done: Vec<_> = self.done.try_iter().collect();
        let news = !done.is_empty();
        for (path, picture) in done {
            let state = match picture.and_then(|picture| Some((self.cell()?, picture))) {
                Some((cell, picture)) => {
                    self.fresh.push((cell, picture));
                    State::Ready(cell)
                }
                None => State::Broken,
            };
            self.known.insert(path, (state, self.round));
        }
        news
    }

    pub fn get(&mut self, path: &Path) -> Option<u32> {
        if let Some((state, seen)) = self.known.get_mut(path) {
            *seen = self.round;
            return match state {
                State::Ready(cell) => Some(*cell),
                _ => None,
            };
        }
        self.known.insert(path.to_owned(), (State::Asked, self.round));
        let _ = self.orders.send(path.to_owned());
        None
    }

    pub fn forget(&mut self, folder: &Path) {
        self.known
            .retain(|path, (state, _)| matches!(state, State::Ready(_)) || !path.starts_with(folder));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_fitted_into_a_cell() {
        let folder = std::env::temp_dir().join(format!("thrust-thumbs-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("wide.png");
        image::RgbaImage::from_pixel(400, 100, image::Rgba([255, 0, 0, 255]))
            .save(&path)
            .unwrap();
        let cell = draw(&path).unwrap();
        let at = |x: u32, y: u32| cell[((y * CELL + x) * 4) as usize];
        assert_eq!((at(64, 64), at(64, 4)), (255, 0));
        assert!(draw(&folder.join("missing.png")).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }
}

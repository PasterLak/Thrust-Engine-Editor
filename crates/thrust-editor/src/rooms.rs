use crate::sdk;
use crate::settings::Form;
use crate::work::{Mood, Work};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use thrust_core::{Error, Result};
use thrust_ui::{Icon, Rect, Theme, Tone};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Room {
    Exports,
    Assets,
    Compiler,
}

impl Room {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Exports, "rooms.exports"),
        (Self::Assets, "rooms.assets"),
        (Self::Compiler, "rooms.compiler"),
    ];

    fn folders(self) -> Vec<PathBuf> {
        match self {
            Self::Exports => builds_in(&sdk::exports()),
            Self::Assets => vec![sdk::cache()],
            Self::Compiler => vec![sdk::target().join("debug/incremental")],
        }
    }

    fn size(self) -> u64 {
        self.folders().iter().map(|folder| size_of(folder)).sum()
    }

    fn sweep(self) -> Result<u64> {
        let mut freed = 0;
        for folder in self.folders() {
            let locks = match self {
                Self::Exports => locks_in(&folder, 3),
                Self::Assets => Vec::new(),
                Self::Compiler => locks_in(&sdk::target().join("debug"), 0),
            };
            freed += clean(&folder, &locks)?;
        }
        Ok(freed)
    }
}

enum News {
    Sizes([u64; 3]),
    Cleaned(Result<u64>),
}

#[derive(Default)]
pub struct Rooms {
    sizes: Option<[u64; 3]>,
    asked: f64,
    job: Option<Receiver<News>>,
    pub asks: Option<Room>,
}

fn size_of(folder: &Path) -> u64 {
    let Ok(files) = std::fs::read_dir(folder) else {
        return 0;
    };
    let files = files.flatten().filter_map(|file| {
        let kind = file.file_type().ok()?;
        Some(if kind.is_dir() {
            size_of(&file.path())
        } else {
            file.metadata().map_or(0, |facts| facts.len())
        })
    });
    files.sum()
}

fn builds_in(exports: &Path) -> Vec<PathBuf> {
    let systems = std::fs::read_dir(exports).into_iter().flatten().flatten();
    systems
        .map(|system| system.path().join("build"))
        .filter(|build| build.is_dir())
        .collect()
}

fn locks_in(folder: &Path, deep: u32) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = file.path();
        if file.file_name().to_string_lossy().starts_with(".cargo-") {
            found.push(path);
        } else if deep > 0 && file.file_type().is_ok_and(|kind| kind.is_dir()) {
            found.extend(locks_in(&path, deep - 1));
        }
    }
    found
}

fn clean(folder: &Path, locks: &[PathBuf]) -> Result<u64> {
    let mut held = Vec::new();
    for lock in locks {
        let Ok(file) = std::fs::File::open(lock) else {
            continue;
        };
        if file.try_lock().is_err() {
            return Err(Error::new("editor.rooms", "busy"));
        }
        held.push(file);
    }
    let freed = size_of(folder);
    if cfg!(windows) {
        held.clear();
    }
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(Error::wrap("editor.rooms", folder.display())(error))
        }
        _ => Ok(freed),
    }
}

pub fn shown(bytes: u64) -> String {
    let mega = bytes as f64 / f64::from(1 << 20);
    if mega >= 1024.0 {
        format!("{:.1} GB", mega / 1024.0)
    } else {
        format!("{mega:.0} MB")
    }
}

impl Rooms {
    pub fn describe(&self) -> Value {
        let asks = self.asks.map(|room| format!("{room:?}"));
        json!({ "known": self.sizes.is_some(), "asks": asks })
    }

    fn start(&mut self, now: f64, work: impl FnOnce() -> News + Send + 'static) {
        let (sender, receiver) = channel();
        self.job = Some(receiver);
        self.asked = now;
        std::thread::spawn(move || drop(sender.send(work())));
    }

    fn measure(&mut self, now: f64) {
        self.start(now, || News::Sizes(Room::ALL.map(|(room, _)| room.size())));
    }

    fn sweep(&mut self, room: Room, now: f64) {
        self.start(now, move || News::Cleaned(room.sweep()));
    }
}

impl Work {
    pub fn poll_rooms(&mut self) -> bool {
        if self.settings.is_none() {
            self.rooms.asks = None;
        }
        let news = match self.rooms.job.as_ref().map(Receiver::try_recv) {
            None | Some(Err(std::sync::mpsc::TryRecvError::Empty)) => return false,
            Some(Err(_)) => {
                self.rooms.job = None;
                return true;
            }
            Some(Ok(news)) => news,
        };
        self.rooms.job = None;
        match news {
            News::Sizes(sizes) => self.rooms.sizes = Some(sizes),
            News::Cleaned(done) => {
                match done {
                    Ok(freed) => {
                        let text = format!("{}: {}", self.t("rooms.freed"), shown(freed));
                        self.tell(text, Mood::Good);
                    }
                    Err(error) if error.message == "busy" => {
                        self.tell(self.t("rooms.busy").to_owned(), Mood::Bad);
                    }
                    Err(error) => self.tell(error.message, Mood::Bad),
                }
                self.rooms.measure(self.now);
            }
        }
        true
    }
}

pub fn section(form: &mut Form, work: &mut Work) {
    form.head(Icon::Folder, work.t("rooms.title"));
    let now = work.now;
    if work.rooms.job.is_none() && (work.rooms.sizes.is_none() || now - work.rooms.asked > 20.0) {
        work.rooms.measure(now);
    }
    for (index, (room, key)) in Room::ALL.into_iter().enumerate() {
        let mut row = form.row(work.t(key));
        let size = work.rooms.sizes.map(|sizes| sizes[index]);
        let text = size.map_or_else(|| "…".to_owned(), shown);
        let label = row.take_left(110.0);
        form.ui.draw.label(label, &text, Theme::SIZE, Theme::text(), 0.0);
        let asks = work.rooms.asks == Some(room);
        let words = work.t(if asks { "rooms.sure" } else { "rooms.clean" });
        let wide = form.ui.draw.width(words, Theme::SIZE) + 26.0;
        let place = Rect::new(row.x, row.y, wide, row.h);
        let tone = if asks { Tone::Main } else { Tone::Plain };
        let builds = work.building.job.is_some();
        let full = size.is_some_and(|size| size > 0);
        if form.ui.button(("rooms", index), place, words, tone) && full {
            if builds {
                work.tell(work.t("rooms.busy"), Mood::Bad);
            } else if asks {
                work.rooms.sweep(room, now);
                work.rooms.asks = None;
            } else {
                work.rooms.asks = Some(room);
            }
        }
    }
    form.note(work.t("rooms.note"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_in_use_is_left_alone_and_a_free_one_is_cleaned() {
        let root = std::env::temp_dir().join(format!("thrust-rooms-{}", std::process::id()));
        let folder = root.join("linux/build/release");
        std::fs::create_dir_all(root.join("linux/tools")).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(".cargo-lock"), "").unwrap();
        std::fs::write(folder.join("big"), vec![0; 5000]).unwrap();
        let builds = builds_in(&root);
        assert_eq!(builds, [root.join("linux/build")]);
        let locks = locks_in(&builds[0], 3);
        assert_eq!(locks, [folder.join(".cargo-lock")]);
        let holder = std::fs::File::open(&locks[0]).unwrap();
        holder.lock().unwrap();
        assert!(clean(&builds[0], &locks).is_err());
        assert!(folder.join("big").is_file());
        drop(holder);
        assert_eq!(clean(&builds[0], &locks).unwrap(), 5000);
        assert!(!builds[0].exists() && root.join("linux/tools").is_dir());
        assert_eq!(clean(&builds[0], &locks).unwrap(), 0);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(shown(3 << 30), "3.0 GB");
    }
}

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use thrust_core::{Error, Result};
use thrust_ui::{CELL, CELLS};

const THREADS: usize = 3;
const PART: &str = "tiles-";
const TILES: u32 = 4;
const COVER: &str = "cover-";
const COVER_HIGH: u32 = 108;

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
    free: Vec<u32>,
    round: u64,
    pub fresh: Vec<(u32, Vec<u8>)>,
}

fn block(path: &Path) -> Option<(&Path, [u32; 4])> {
    let name = path.file_name()?.to_str()?.strip_prefix(PART)?;
    let numbers: Vec<u32> = name.split('-').filter_map(|word| word.parse().ok()).collect();
    Some((path.parent()?, numbers.try_into().ok()?))
}

fn draw_block(path: &Path, [columns, rows, across, down]: [u32; 4]) -> Option<Vec<u8>> {
    let picture = image::open(path).ok()?.into_rgba8();
    let tile = [picture.width() / columns.max(1), picture.height() / rows.max(1)];
    let mut cell = image::RgbaImage::new(CELL, CELL);
    let side = CELL / TILES;
    for place in 0..TILES * TILES {
        let [x, y] = [place % TILES, place / TILES];
        let at = [across * TILES + x, down * TILES + y];
        if at[0] >= columns || at[1] >= rows || tile.contains(&0) {
            continue;
        }
        let own = image::imageops::crop_imm(&picture, at[0] * tile[0], at[1] * tile[1], tile[0], tile[1]);
        let filter = if tile[0] > side {
            image::imageops::FilterType::Triangle
        } else {
            image::imageops::FilterType::Nearest
        };
        let own = image::imageops::resize(&own.to_image(), side, side, filter);
        image::imageops::replace(&mut cell, &own, (x * side).into(), (y * side).into());
    }
    Some(cell.into_raw())
}

fn draw_cover(path: &Path, piece: u32) -> Option<Vec<u8>> {
    let picture = image::open(path).ok()?;
    let filter = image::imageops::FilterType::Triangle;
    let whole = picture
        .resize_to_fill(CELL * 3, COVER_HIGH * 2, filter)
        .into_rgba8();
    let (x, y) = (piece % 3 * CELL, piece / 3 * COVER_HIGH);
    let own = image::imageops::crop_imm(&whole, x, y, CELL, COVER_HIGH).to_image();
    let mut cell = image::RgbaImage::new(CELL, CELL);
    image::imageops::replace(&mut cell, &own, 0, 0);
    Some(cell.into_raw())
}

fn draw(path: &Path) -> Option<Vec<u8>> {
    let piece = path
        .file_name()
        .and_then(|name| name.to_str()?.strip_prefix(COVER));
    if let Some(piece) = piece.and_then(|piece| piece.parse().ok()) {
        return draw_cover(path.parent()?, piece);
    }
    if let Some((path, part)) = block(path) {
        return draw_block(path, part);
    }
    if crate::portrait::fits(path) {
        return crate::portrait::draw(path, CELL).map(image::RgbaImage::into_raw);
    }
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
            free: Vec::new(),
            round: 0,
            fresh: Vec::new(),
        })
    }

    fn cell(&mut self) -> Option<u32> {
        if let Some(cell) = self.free.pop() {
            return Some(cell);
        }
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
            if let Some((State::Ready(old), _)) = self.known.insert(path, (state, self.round)) {
                self.free.push(old);
            }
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

    pub fn part(&mut self, path: &Path, sheet: [usize; 2], block: [usize; 2]) -> Option<u32> {
        let [columns, rows] = sheet;
        let [across, down] = block;
        self.get(&path.join(format!("{PART}{columns}-{rows}-{across}-{down}")))
    }

    pub const COVER_PART: [f32; 4] = [0.004, 0.004, 0.996, 0.84];

    pub fn cover(&mut self, path: &Path) -> [Option<u32>; 6] {
        std::array::from_fn(|piece| self.get(&path.join(format!("{COVER}{piece}"))))
    }

    pub fn renew(&mut self, file: &Path) {
        let free = &mut self.free;
        self.known.retain(|path, (state, _)| {
            if !path.starts_with(file) {
                return true;
            }
            if let State::Ready(cell) = state {
                free.push(*cell);
            }
            false
        });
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
    fn a_block_of_a_sheet_keeps_its_tiles_apart() {
        let folder = std::env::temp_dir().join(format!("thrust-sheet-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("sheet.png");
        let sheet = image::RgbaImage::from_fn(12, 2, |x, y| image::Rgba([x as u8 / 2, y as u8, 0, 255]));
        sheet.save(&file).unwrap();
        let cell = draw(&file.join("tiles-6-1-1-0")).unwrap();
        let red = |x: usize, y: usize| {
            (
                cell[(y * CELL as usize + x) * 4],
                cell[(y * CELL as usize + x) * 4 + 3],
            )
        };
        assert_eq!([red(5, 5), red(40, 5)], [(4, 255), (5, 255)]);
        assert_eq!(red(70, 5).1, 0);
        std::fs::remove_dir_all(&folder).unwrap();
    }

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

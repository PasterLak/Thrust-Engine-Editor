use super::source::{list, number, read, word, wrong, yes};
use image::RgbaImage;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use thrust_core::{Error, Result};
use thrust_play::{MOST_TILES, TileKind, Tiles};

pub const ACROSS: u8 = 4;
pub const DOWN: u8 = 2;
pub const TURNED: u8 = 1;
const WIDEST: u32 = 8192;
const LONGEST: usize = 35;

pub type Slot = (u32, u8);

pub struct Set {
    pub name: String,
    pub first: u32,
    pub size: [u32; 2],
    pub image: Option<PathBuf>,
    pub own: HashMap<u32, (PathBuf, [f32; 2])>,
    count: u32,
    columns: u32,
    margin: u32,
    spacing: u32,
    clear: Option<[u8; 3]>,
    tiles: HashMap<u32, Value>,
}

#[derive(Default)]
pub struct Sheet {
    pub picture: String,
    pub columns: u32,
    pub rows: u32,
    pub kinds: String,
    pub moving: String,
    pub speed: f32,
    places: HashMap<Slot, u32>,
}

pub struct Shelf {
    folder: PathBuf,
    path: String,
    taken: HashMap<PathBuf, String>,
    names: HashSet<String>,
    pub small: Vec<String>,
}

pub fn color(text: &str) -> Option<[u8; 4]> {
    let text = text.trim_start_matches('#');
    let part = |at: usize| u8::from_str_radix(text.get(at..at + 2)?, 16).ok();
    match text.len() {
        6 => Some([part(0)?, part(2)?, part(4)?, 255]),
        8 => Some([part(2)?, part(4)?, part(6)?, part(0)?]),
        _ => None,
    }
}

fn whole(value: &Value, name: &str) -> u32 {
    number(value, name).map_or(0, |own| own as u32)
}

fn failed<E: std::fmt::Display>(file: &Path) -> impl FnOnce(E) -> Error {
    Error::wrap("editor.tiled", file.display())
}

impl Shelf {
    pub fn new(assets: &Path, path: String) -> Self {
        Self {
            folder: assets.join(&path),
            path,
            taken: HashMap::new(),
            names: HashSet::new(),
            small: Vec::new(),
        }
    }

    fn name(&mut self, wanted: &str) -> String {
        let (stem, end) = wanted.rsplit_once('.').unwrap_or((wanted, "png"));
        let more = (2..).map(|number| format!("{stem}-{number}.{end}"));
        let mut names = std::iter::once(wanted.to_owned()).chain(more);
        let name = names.find(|name| !self.names.contains(&name.to_lowercase()));
        let name = name.unwrap_or_default();
        self.names.insert(name.to_lowercase());
        name
    }

    pub fn copy(&mut self, file: &Path) -> Result<String> {
        if let Some(known) = self.taken.get(file) {
            return Ok(known.clone());
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        if !crate::palette::is_picture(&name) {
            return Err(wrong(format!("{name}: only PNG and JPEG pictures")));
        }
        let name = self.name(&name);
        std::fs::create_dir_all(&self.folder).map_err(failed(&self.folder))?;
        let target = self.folder.join(&name);
        if target != file {
            std::fs::copy(file, target).map_err(failed(file))?;
        }
        let path = format!("{}/{name}", self.path);
        self.taken.insert(file.to_owned(), path.clone());
        Ok(path)
    }

    fn save(&mut self, wanted: &str, picture: &RgbaImage) -> Result<String> {
        let name = self.name(wanted);
        std::fs::create_dir_all(&self.folder).map_err(failed(&self.folder))?;
        let target = self.folder.join(&name);
        picture.save(&target).map_err(failed(&target))?;
        Ok(format!("{}/{name}", self.path))
    }
}

fn own_shape(tile: &Value, size: [u32; 2]) -> Option<TileKind> {
    let objects = list(tile.get("objectgroup")?, "objects");
    let object = objects.first()?;
    let corners = list(object, "polygon");
    if corners.len() != 3 || objects.len() > 1 {
        return Some(TileKind::Solid);
    }
    let from = ["x", "y"].map(|axis| number(object, axis).unwrap_or(0.0));
    let near = |[across, down]: [f64; 2]| {
        corners.iter().any(|corner| {
            let at = ["x", "y"].map(|axis| number(corner, axis).unwrap_or(0.0));
            let x = (at[0] + from[0]) / f64::from(size[0].max(1));
            let y = (at[1] + from[1]) / f64::from(size[1].max(1));
            (x - across).abs() < 0.2 && (y - down).abs() < 0.2
        })
    };
    let [left_top, right_top] = [near([0.0, 0.0]), near([1.0, 0.0])];
    Some(match (left_top, right_top) {
        (false, true) => TileKind::Rising,
        (true, false) => TileKind::Falling,
        _ => TileKind::Solid,
    })
}

pub fn is_solid(value: &Value) -> bool {
    let known = |property: &Value| {
        let name = word(property, "name").to_lowercase();
        ["solid", "collides", "collision", "collidable"].contains(&name.as_str())
            && yes(property, "value", false)
    };
    list(value, "properties").iter().any(known)
}

impl Set {
    pub fn open(value: &Value, folder: &Path) -> Result<Self> {
        let first = whole(value, "firstgid").max(1);
        let source = word(value, "source");
        let (own, folder) = if source.is_empty() {
            (value.clone(), folder.to_owned())
        } else {
            let file = folder.join(source);
            let inside = file.parent().unwrap_or(folder).to_owned();
            (read(&file)?, inside)
        };
        let size = ["tilewidth", "tileheight"].map(|name| whole(&own, name).max(1));
        let lengths = ["margin", "spacing", "columns"].map(|name| whole(&own, name));
        if size.iter().chain(&lengths).any(|length| *length > WIDEST) || size[0] * lengths[2] > 4 * WIDEST {
            let name = word(&own, "name");
            return Err(wrong(format!("{name}: the sizes of the tile set are too large")));
        }
        let tiles = list(&own, "tiles").iter();
        let tiles: HashMap<_, _> = tiles.map(|tile| (whole(tile, "id"), tile.clone())).collect();
        let pictures = tiles.iter().filter_map(|(id, tile)| {
            let file = word(tile, "image");
            let size = ["imagewidth", "imageheight"].map(|name| number(tile, name).unwrap_or(0.0) as f32);
            (!file.is_empty()).then(|| (*id, (folder.join(file), size)))
        });
        let own_pictures: HashMap<_, _> = pictures.collect();
        let image = word(&own, "image");
        let clear = color(word(&own, "transparentcolor")).map(|[red, green, blue, _]| [red, green, blue]);
        Ok(Self {
            name: word(&own, "name").to_owned(),
            first,
            size,
            image: (!image.is_empty()).then(|| folder.join(image)),
            own: own_pictures,
            count: whole(&own, "tilecount"),
            columns: lengths[2],
            margin: lengths[0],
            spacing: lengths[1],
            clear,
            tiles,
        })
    }

    pub fn kind(&self, id: u32) -> Option<TileKind> {
        let tile = self.tiles.get(&id)?;
        own_shape(tile, self.size).or_else(|| is_solid(tile).then_some(TileKind::Solid))
    }

    fn frames(&self, id: u32) -> (Vec<u32>, f32) {
        let frames = self
            .tiles
            .get(&id)
            .map_or(&[][..], |tile| list(tile, "animation"));
        let frames = &frames[..frames.len().min(LONGEST)];
        let long = frames
            .first()
            .map_or(0.0, |frame| number(frame, "duration").unwrap_or(0.0));
        let speed = if long > 0.0 { 1000.0 / long as f32 } else { 6.0 };
        (frames.iter().map(|frame| whole(frame, "tileid")).collect(), speed)
    }

    pub fn sheet(&self, used: &BTreeSet<Slot>, shelf: &mut Shelf) -> Result<Sheet> {
        let Some(file) = &self.image else {
            return Err(wrong(format!("{}: the tile set has no picture", self.name)));
        };
        let size = image::image_dimensions(file).map_err(failed(file))?;
        let room =
            |side: u32, tile: u32| (side + self.spacing).saturating_sub(self.margin) / (tile + self.spacing);
        let columns = if self.columns > 0 {
            self.columns
        } else {
            room(size.0, self.size[0])
        }
        .max(1);
        let rows = room(size.1, self.size[1]).max(1);
        let count = if self.count > 0 {
            self.count
        } else {
            columns * rows
        };
        let mut sheet = Sheet {
            speed: 6.0,
            ..Sheet::default()
        };
        let runs: Vec<_> = used
            .iter()
            .map(|slot| (*slot, self.frames(slot.0)))
            .filter(|(_, (frames, _))| frames.len() > 1)
            .collect();
        let simple = |(id, flips): Slot, frames: &[u32]| {
            flips == 0
                && frames
                    .iter()
                    .zip(id..)
                    .all(|(frame, next)| *frame == next && next < count)
        };
        let extra = used.iter().filter(|slot| slot.1 != 0).count()
            + runs
                .iter()
                .filter(|(slot, run)| !simple(*slot, &run.0))
                .map(|(_, run)| run.0.len())
                .sum::<usize>();
        let whole_set = count as usize + extra <= MOST_TILES as usize;
        let mut slots: Vec<Slot> = if whole_set {
            (0..count)
                .map(|id| (id, 0))
                .chain(used.iter().copied().filter(|slot| slot.1 != 0))
                .collect()
        } else {
            used.iter().copied().collect()
        };
        sheet.places = slots.iter().copied().zip(0..).collect();
        for (slot, (frames, speed)) in runs {
            sheet.speed = speed;
            let start = if whole_set && simple(slot, &frames) {
                slot.0
            } else {
                let start = slots.len() as u32;
                slots.extend(frames.iter().map(|frame| (*frame, slot.1)));
                start
            };
            sheet.places.insert(slot, start);
            sheet.moving = Tiles::animate(&sheet.moving, start, frames.len() as u32);
        }
        if slots.len() > MOST_TILES as usize {
            let text = format!("{}: more than {MOST_TILES} different tiles", self.name);
            return Err(wrong(text));
        }
        if self.tiles.keys().any(|id| self.kind(*id).is_some()) {
            for (index, (id, flips)) in (0..).zip(&slots) {
                let kind = match (self.kind(*id).unwrap_or(TileKind::Air), flips) {
                    (kind, 0) => kind,
                    (TileKind::Rising, &ACROSS) => TileKind::Falling,
                    (TileKind::Falling, &ACROSS) => TileKind::Rising,
                    (TileKind::Air, _) => TileKind::Air,
                    _ => TileKind::Solid,
                };
                sheet.kinds = kind.write(&sheet.kinds, index);
            }
        }
        sheet.columns = columns;
        sheet.rows = (slots.len() as u32).div_ceil(columns);
        let own = slots.len() == count as usize && whole_set;
        let fits = size == (columns * self.size[0], sheet.rows * self.size[1]);
        sheet.picture = if own && fits && self.margin + self.spacing == 0 && self.clear.is_none() {
            shelf.copy(file)?
        } else {
            let source = image::open(file).map_err(failed(file))?.into_rgba8();
            let stem = file.file_stem().unwrap_or_default().to_string_lossy();
            shelf.save(
                &format!("{stem}-tiles.png"),
                &self.laid(&source, &slots, [columns, sheet.rows]),
            )?
        };
        if self.size[0].max(self.size[1]) <= 32 {
            shelf.small.push(sheet.picture.clone());
        }
        Ok(sheet)
    }

    fn laid(&self, source: &RgbaImage, slots: &[Slot], [columns, rows]: [u32; 2]) -> RgbaImage {
        let [wide, high] = self.size;
        let mut out = RgbaImage::new(columns * wide, rows * high);
        let per_row = if self.columns > 0 { self.columns } else { columns };
        for (index, (id, flips)) in (0..).zip(slots) {
            let from = [id % per_row, id / per_row];
            let corner = [0, 1].map(|axis| self.margin + from[axis] * (self.size[axis] + self.spacing));
            let to = [index % columns * wide, index / columns * high];
            for y in 0..high {
                for x in 0..wide {
                    let mut at = [
                        if flips & ACROSS != 0 { wide - 1 - x } else { x },
                        if flips & DOWN != 0 { high - 1 - y } else { y },
                    ];
                    if flips & TURNED != 0 && wide == high {
                        at.swap(0, 1);
                    }
                    let found = source.get_pixel_checked(corner[0] + at[0], corner[1] + at[1]);
                    let shown = found.filter(|pixel| self.clear.is_none_or(|clear| pixel.0[..3] != clear));
                    if let Some(pixel) = shown {
                        out.put_pixel(to[0] + x, to[1] + y, *pixel);
                    }
                }
            }
        }
        out
    }
}

impl Sheet {
    pub fn place(&self, slot: Slot) -> Option<u32> {
        self.places.get(&slot).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_shape_of_a_tile_tells_its_kind() {
        let tile = |points: [[i32; 2]; 3]| {
            let points = points.map(|[x, y]| json!({ "x": x, "y": y }));
            json!({ "objectgroup": { "objects": [{ "x": 0, "y": 16, "polygon": points }] } })
        };
        let kind = |tile: Value| own_shape(&tile, [16, 16]);
        assert_eq!(kind(tile([[0, 0], [16, 0], [16, -16]])), Some(TileKind::Rising));
        assert_eq!(kind(tile([[0, -16], [16, 0], [0, 0]])), Some(TileKind::Falling));
        assert_eq!(
            kind(json!({ "objectgroup": { "objects": [{}] } })),
            Some(TileKind::Solid)
        );
        assert_eq!(kind(json!({})), None);
        assert!(is_solid(
            &json!({ "properties": [{ "name": "Solid", "value": "true" }] })
        ));
        assert_eq!(color("#80ff0010"), Some([255, 0, 16, 128]));
    }
}

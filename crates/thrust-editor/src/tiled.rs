mod sheet;
mod source;

use crate::document::Thing;
use crate::work::triple;
use serde_json::{Map, Value, json};
use sheet::{ACROSS, DOWN, Set, Sheet, Shelf, Slot, TURNED, color, is_solid};
use source::{list, number, numbers, read, word, wrong, yes};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use thrust_core::Result;
use thrust_core::math::{Vec2, Vec3};
use thrust_play::{EMPTY_CELL, Tiles};

const DEEPEST: usize = 16;
const MOST_CELLS: i64 = 4 << 20;
const FLIPS: u32 = 0xF000_0000;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Chart {
    pub things: Vec<Thing>,
    pub small: Vec<String>,
    pub layers: usize,
    pub missed: usize,
}

#[derive(Clone)]
struct Air {
    shift: Vec2,
    color: [f32; 3],
    opacity: f32,
    hidden: bool,
}

struct Layer<'a> {
    value: &'a Value,
    air: Air,
}

struct Reader {
    sets: Vec<Set>,
    sheets: HashMap<usize, Sheet>,
    shelf: Shelf,
    chart: Chart,
    tile: [f32; 2],
}

pub fn is_map(path: &str) -> bool {
    let path = path.to_lowercase();
    path.ends_with(".tmx") || path.ends_with(".tmj")
}

fn pair(value: &Value, names: [&str; 2]) -> Vec2 {
    Vec2::from(names.map(|name| number(value, name).unwrap_or(0.0) as f32))
}

fn layers<'a>(value: &'a Value, air: &Air, depth: usize, out: &mut Vec<Layer<'a>>) {
    for layer in list(value, "layers") {
        let mut own = air.clone();
        own.shift += pair(layer, ["offsetx", "offsety"]);
        own.opacity *= number(layer, "opacity").unwrap_or(1.0) as f32;
        own.hidden |= !yes(layer, "visible", true);
        if let Some([red, green, blue, _]) = color(word(layer, "tintcolor")) {
            for (own, tint) in own.color.iter_mut().zip([red, green, blue]) {
                *own *= f32::from(tint) / 255.0;
            }
        }
        if word(layer, "type") != "group" {
            out.push(Layer {
                value: layer,
                air: own,
            });
        } else if depth < DEEPEST {
            layers(layer, &own, depth + 1, out);
        }
    }
}

fn cells(layer: &Value) -> Result<Vec<([i32; 2], u32)>> {
    let [encoding, packing] = ["encoding", "compression"].map(|name| word(layer, name));
    let mut found = Vec::new();
    let chunks = list(layer, "chunks");
    let parts = if chunks.is_empty() {
        std::slice::from_ref(layer)
    } else {
        chunks
    };
    for part in parts {
        let Some(data) = part.get("data") else { continue };
        let wide = number(part, "width").unwrap_or(0.0).max(1.0) as usize;
        let corner = if chunks.is_empty() {
            Vec2::ZERO
        } else {
            pair(part, ["x", "y"])
        };
        let tiles = numbers(data, encoding, packing)?.into_iter().enumerate();
        found.extend(tiles.filter(|(_, gid)| *gid != 0).map(|(index, gid)| {
            let at = [index % wide, index / wide].map(|side| side as i32);
            (
                [
                    (corner.x as i32).saturating_add(at[0]),
                    (corner.y as i32).saturating_add(at[1]),
                ],
                gid,
            )
        }));
    }
    Ok(found)
}

fn written(cells: &[([i32; 2], u32)]) -> Result<(String, [i32; 2])> {
    let side = |axis: usize| cells.iter().map(move |(at, _)| at[axis]);
    let low = [0, 1].map(|axis| side(axis).min().unwrap_or(0));
    let high = [0, 1].map(|axis| side(axis).max().unwrap_or(0));
    let size = [0, 1].map(|axis| i64::from(high[axis]) - i64::from(low[axis]) + 1);
    if size[0].saturating_mul(size[1]) > MOST_CELLS {
        return Err(wrong("a layer of the map is too large"));
    }
    let mut lines = vec![Vec::new(); size[1] as usize];
    for (at, cell) in cells {
        let line = &mut lines[(at[1] - low[1]) as usize];
        let place = (at[0] - low[0]) as usize;
        if line.len() <= place {
            line.resize(place + 1, EMPTY_CELL);
        }
        line[place] = Tiles::letter(*cell);
    }
    let lines: Vec<String> = lines.iter().map(|line| line.iter().collect()).collect();
    Ok((lines.join("\n"), low))
}

fn flips(gid: u32) -> u8 {
    (gid >> 29) as u8 & (ACROSS | DOWN | TURNED)
}

fn turned(flips: u8) -> (bool, f32) {
    let has = |flip: u8| flips & flip != 0;
    match (has(TURNED), has(ACROSS), has(DOWN)) {
        (false, across, false) => (across, 0.0),
        (false, across, true) => (!across, 180.0),
        (true, false, false) => (true, 90.0),
        (true, true, false) => (false, -90.0),
        (true, false, true) => (false, 90.0),
        (true, true, true) => (true, -90.0),
    }
}

impl Reader {
    fn set_of(&self, gid: u32) -> Option<(usize, u32)> {
        let gid = gid & !FLIPS;
        let known = self.sets.iter().enumerate().filter(|(_, set)| set.first <= gid);
        let (index, set) = known.max_by_key(|(_, set)| set.first)?;
        Some((index, gid - set.first))
    }

    fn is_grid(&self, set: usize) -> bool {
        let set = &self.sets[set];
        set.image.is_some() && set.size.map(|side| side as f32) == self.tile
    }

    fn add(&mut self, name: &str, at: Vec2, turn: f32, scale: Vec2, more: Map<String, Value>) {
        let id = self.chart.things.len() as u32 + 1;
        let name = if name.is_empty() { "Thing" } else { name };
        let mut parts = Map::new();
        parts.insert("Name".into(), json!({ "text": name }));
        let place = json!({
            "position": triple(at.extend(0.0)),
            "rotation": triple(Vec3::Z * turn),
            "scale": triple(scale.extend(1.0)),
        });
        parts.insert("Place".into(), place);
        parts.extend(more);
        self.chart.things.push(Thing {
            id,
            parent: u32::from(id > 1),
            parts,
            link: None,
            order: Vec::new(),
        });
    }

    fn spot(&self, at: Vec2) -> Vec2 {
        Vec2::new(at.x, -at.y) / self.tile[0]
    }

    fn sheets(&mut self, found: &[Layer]) -> Result<()> {
        let mut used: BTreeMap<usize, BTreeSet<Slot>> = BTreeMap::new();
        for layer in found {
            let tiles = cells(layer.value)?.into_iter().map(|(_, gid)| gid);
            for gid in tiles.collect::<BTreeSet<_>>() {
                let Some((set, id)) = self.set_of(gid) else {
                    continue;
                };
                let flips = if self.is_grid(set) { flips(gid) } else { 0 };
                used.entry(set).or_default().insert((id, flips));
            }
            for object in list(layer.value, "objects") {
                let gid = number(object, "gid").unwrap_or(0.0) as u32;
                if let Some((set, id)) = self.set_of(gid).filter(|_| gid != 0) {
                    used.entry(set).or_default().insert((id, 0));
                }
            }
        }
        for (index, used) in used {
            if self.sets[index].image.is_some() {
                let sheet = self.sets[index].sheet(&used, &mut self.shelf)?;
                self.sheets.insert(index, sheet);
            }
        }
        Ok(())
    }

    fn tiles(&mut self, layer: &Layer, number: i64) -> Result<()> {
        let mut grids: BTreeMap<usize, Vec<([i32; 2], u32)>> = BTreeMap::new();
        let mut loose = Vec::new();
        for (at, gid) in cells(layer.value)? {
            let Some((set, id)) = self.set_of(gid) else {
                self.chart.missed += 1;
                continue;
            };
            let slot = (id, flips(gid));
            let place = self.sheets.get(&set).and_then(|sheet| sheet.place(slot));
            match place.filter(|_| self.is_grid(set)) {
                Some(place) => grids.entry(set).or_default().push((at, place)),
                None => loose.push((at, set, slot)),
            }
        }
        let name = word(layer.value, "name");
        let solid = is_solid(layer.value);
        let alone = grids.len() < 2;
        for (set, cells) in grids {
            let (map, low) = written(&cells)?;
            let sheet = &self.sheets[&set];
            let stops = cells.iter().any(|(_, cell)| {
                !sheet.kinds.is_empty()
                    && thrust_play::TileKind::of(&sheet.kinds, *cell) != thrust_play::TileKind::Air
            });
            let mut parts = Map::new();
            parts.insert(
                "Tiles".into(),
                json!({
                    "picture": sheet.picture, "columns": sheet.columns, "rows": sheet.rows,
                    "map": map, "kinds": sheet.kinds, "moving": sheet.moving, "speed": sheet.speed,
                    "color": layer.air.color, "opacity": layer.air.opacity,
                    "hidden": layer.air.hidden, "layer": number,
                }),
            );
            if stops || solid {
                parts.insert("Body".into(), json!({ "motion": "Fixed" }));
            }
            let name = if alone {
                name.to_owned()
            } else {
                format!("{name}, {}", self.sets[set].name)
            };
            let corner = Vec2::new(low[0] as f32 * self.tile[0], low[1] as f32 * self.tile[1]);
            let at = self.spot(layer.air.shift + corner);
            self.add(&name, at, 0.0, Vec2::new(1.0, self.tile[1] / self.tile[0]), parts);
        }
        for (at, set, slot) in loose {
            let foot = Vec2::new(at[0] as f32 * self.tile[0], (at[1] + 1) as f32 * self.tile[1]);
            let size = self.size_of(set, slot.0);
            let middle = layer.air.shift + foot + Vec2::new(size.x, -size.y) * 0.5;
            self.picture(name, set, slot, [middle, size], 0.0, layer, number)?;
        }
        Ok(())
    }

    fn size_of(&self, set: usize, id: u32) -> Vec2 {
        let set = &self.sets[set];
        let own = set.own.get(&id).map(|(_, size)| Vec2::from(*size));
        own.unwrap_or(Vec2::from(set.size.map(|side| side as f32)))
    }

    #[allow(clippy::too_many_arguments)]
    fn picture(
        &mut self,
        name: &str,
        set: usize,
        (id, flips): Slot,
        [middle, size]: [Vec2; 2],
        turn: f32,
        layer: &Layer,
        number: i64,
    ) -> Result<()> {
        let mut sprite = json!({
            "color": layer.air.color, "opacity": layer.air.opacity,
            "hidden": layer.air.hidden, "layer": number,
        });
        if let Some((file, _)) = self.sets[set].own.get(&id) {
            sprite["picture"] = self.shelf.copy(&file.clone())?.into();
        } else if let Some(sheet) = self.sheets.get(&set) {
            let Some(frame) = sheet.place((id, 0)) else {
                self.chart.missed += 1;
                return Ok(());
            };
            sprite["picture"] = sheet.picture.clone().into();
            sprite["columns"] = sheet.columns.into();
            sprite["rows"] = sheet.rows.into();
            sprite["frame"] = frame.into();
            sprite["frames"] = Tiles::frames(&sheet.moving, frame).into();
            sprite["pace"] = sheet.speed.into();
        } else {
            self.chart.missed += 1;
            return Ok(());
        }
        let (mirror, more) = turned(flips);
        sprite["mirror"] = mirror.into();
        let at = self.spot(middle);
        let parts = Map::from_iter([("Sprite".to_owned(), sprite)]);
        self.add(name, at, turn + more, size / self.tile[0], parts);
        Ok(())
    }

    fn objects(&mut self, layer: &Layer, order: i64) -> Result<()> {
        let solid = is_solid(layer.value);
        for object in list(layer.value, "objects") {
            if !word(object, "template").is_empty() {
                self.chart.missed += 1;
                continue;
            }
            let kind = ["type", "class"].map(|name| word(object, name));
            let names = [word(object, "name"), kind[0], kind[1], word(layer.value, "name")];
            let name = names
                .into_iter()
                .find(|name| !name.is_empty())
                .unwrap_or_default();
            let size = pair(object, ["width", "height"]);
            let turn = number(object, "rotation").unwrap_or(0.0) as f32;
            let gid = number(object, "gid").unwrap_or(0.0) as u32;
            let away = if gid == 0 {
                size * 0.5
            } else {
                Vec2::new(size.x, -size.y) * 0.5
            };
            let corner = layer.air.shift + pair(object, ["x", "y"]);
            let middle = corner + Vec2::from_angle(turn.to_radians()).rotate(away);
            let mut own = Layer {
                value: layer.value,
                air: layer.air.clone(),
            };
            own.air.hidden |= !yes(object, "visible", true);
            if gid != 0 {
                match self.set_of(gid) {
                    Some((set, id)) => {
                        let slot = (id, flips(gid));
                        self.picture(name, set, slot, [middle, size], -turn, &own, order)?;
                    }
                    None => self.chart.missed += 1,
                }
                continue;
            }
            self.mark(
                name,
                object,
                [middle, size],
                -turn,
                &own,
                solid || is_solid(object),
                order,
            );
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn mark(
        &mut self,
        name: &str,
        object: &Value,
        [middle, size]: [Vec2; 2],
        turn: f32,
        layer: &Layer,
        solid: bool,
        order: i64,
    ) {
        let at = self.spot(middle);
        let mut parts = Map::new();
        if let Some(text) = object.get("text") {
            let ink = color(word(text, "color")).unwrap_or([0, 0, 0, 255]);
            let ink = [ink[0], ink[1], ink[2]].map(|part| f32::from(part) / 255.0);
            let high = number(text, "pixelsize").unwrap_or(16.0) as f32;
            let words = json!({
                "words": word(text, "text"), "size": high / self.tile[0], "color": ink,
                "hidden": layer.air.hidden, "layer": order,
            });
            parts.insert("Text".into(), words);
            return self.add(name, at, turn, Vec2::ONE, parts);
        }
        let drawn = ["polygon", "polyline"]
            .iter()
            .any(|kind| object.get(kind).is_some());
        self.chart.missed += usize::from(drawn);
        if drawn || size.min_element() <= 0.0 {
            return self.add(name, at, turn, Vec2::ONE, parts);
        }
        let figure = if object.get("ellipse").is_some() {
            "Circle"
        } else {
            "Square"
        };
        let zone = json!({ "figure": figure, "opacity": 0.35, "hidden": true, "layer": order });
        parts.insert("Sprite".into(), zone);
        if solid {
            parts.insert("Body".into(), json!({ "motion": "Fixed" }));
        }
        self.add(name, at, turn, size / self.tile[0], parts);
    }

    fn image(&mut self, layer: &Layer, folder: &Path, order: i64) -> Result<()> {
        let source = word(layer.value, "image");
        if source.is_empty() {
            return Ok(());
        }
        let file = folder.join(source);
        let picture = self.shelf.copy(&file)?;
        let size = image::image_dimensions(&file).map_err(|error| wrong(format!("{source}: {error}")))?;
        let size = Vec2::new(size.0 as f32, size.1 as f32);
        let mut parts = Map::new();
        let sprite = json!({
            "picture": picture, "color": layer.air.color, "opacity": layer.air.opacity,
            "hidden": layer.air.hidden, "layer": order,
        });
        parts.insert("Sprite".into(), sprite);
        let [across, upward] = ["repeatx", "repeaty"].map(|name| yes(layer.value, name, false));
        let near = number(layer.value, "parallaxx").unwrap_or(1.0).clamp(0.0, 1.0);
        if across || upward || near < 1.0 {
            let backdrop = json!({ "across": across, "upward": upward, "depth": 1.0 - near });
            parts.insert("Backdrop".into(), backdrop);
        }
        let at = self.spot(layer.air.shift + size * 0.5);
        self.add(word(layer.value, "name"), at, 0.0, size / self.tile[0], parts);
        Ok(())
    }
}

pub fn bring(file: &Path, assets: &Path, path: String) -> Result<Chart> {
    let map = read(file)?;
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let way = word(&map, "orientation");
    if !["", "orthogonal"].contains(&way) {
        return Err(wrong(format!("{name}: only orthogonal maps, this one is {way}")));
    }
    let folder = file.parent().unwrap_or(file);
    let sets = list(&map, "tilesets").iter().map(|set| Set::open(set, folder));
    let tile = ["tilewidth", "tileheight"].map(|name| number(&map, name).unwrap_or(1.0).max(1.0) as f32);
    let mut reader = Reader {
        sets: sets.collect::<Result<_>>()?,
        sheets: HashMap::new(),
        shelf: Shelf::new(assets, path),
        chart: Chart::default(),
        tile,
    };
    let air = Air {
        shift: Vec2::ZERO,
        color: [1.0; 3],
        opacity: 1.0,
        hidden: false,
    };
    let mut found = Vec::new();
    layers(&map, &air, 0, &mut found);
    reader.sheets(&found)?;
    let size = pair(&map, ["width", "height"]);
    let middle = if yes(&map, "infinite", false) {
        Vec2::ZERO
    } else {
        (size * 0.5).floor()
    };
    let tall = tile[1] / tile[0];
    let root = Vec2::new(-middle.x, middle.y * tall);
    reader.add(&name, root, 0.0, Vec2::ONE, Map::new());
    let kinds = found.iter().map(|layer| word(layer.value, "type"));
    let first = kinds
        .clone()
        .position(|kind| kind == "objectgroup")
        .unwrap_or(found.len());
    for (order, (layer, kind)) in (-(first as i64)..).zip(found.iter().zip(kinds)) {
        match kind {
            "tilelayer" => reader.tiles(layer, order)?,
            "objectgroup" => reader.objects(layer, order)?,
            "imagelayer" => reader.image(layer, folder, order)?,
            _ => {}
        }
    }
    reader.chart.layers = found.len();
    reader.chart.small = reader.shelf.small;
    Ok(reader.chart)
}

#[cfg(test)]
mod tests;

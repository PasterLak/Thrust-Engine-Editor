use crate::bricks::Bricks;
use crate::menu::Menu;
use crate::view::{Lens, on_plane};
use crate::work::{Act, Mood, Work};
use serde_json::Value;
use thrust_core::math::{Vec2, Vec3};
use thrust_play::TileKind;
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, with_alpha};
use thrust_wire::text;

pub const KINDS: [&str; 6] = ["Square", "Circle", "Triangle", "text", "tiles", "sparks"];
pub const EMPTY: char = '.';
const CELLS: &str = "0123456789abcdefghijklmnopqrstuvwxyz";
const NEAREST: f32 = 0.5;
const FARTHEST: f32 = 2000.0;
const LARGEST: i32 = 512;
const SHOWN: usize = 12;
const WIDE: f32 = 16.0 / 9.0;

pub fn settle(work: &mut Work) {
    let flat = work.is_flat();
    if flat == work.flat {
        return;
    }
    work.flat = flat;
    work.flight = crate::view::Flight::default();
    if flat {
        work.flight.lie_flat();
    } else {
        work.brush = None;
    }
}

pub fn navigate(ui: &Ui, work: &mut Work, rect: Rect, over: bool) {
    if !over {
        return;
    }
    let lens = Lens::new(&work.flight.view(), rect);
    let ground = |at: [f32; 2]| on_plane(Vec3::Z, Vec3::ZERO, lens.ray(at));
    let at = ui.pointer.at;
    let movement = ui.movement();
    if (ui.pointer.right && !work.hushed || ui.pointer.middle) && movement != [0.0; 2] {
        let before = [at[0] - movement[0], at[1] - movement[1]];
        if let (Some(from), Some(to)) = (ground(before), ground(at)) {
            work.flight.from += from - to;
        }
    }
    if ui.pointer.scroll != 0.0
        && let Some(point) = ground(at)
    {
        let old = work.flight.from.z;
        let next = (old * 0.88f32.powf(ui.pointer.scroll)).clamp(NEAREST, FARTHEST);
        work.flight.from = point + (work.flight.from - point) * (next / old);
    }
}

pub fn grid(ui: &mut Ui, work: &Work, lens: &Lens) {
    let eye = work.flight.from;
    let reach = eye.z * 1.4;
    let cell = 10f32.powf((reach / 30.0).max(1.0).log10().ceil());
    let count = (reach / cell).ceil() as i32;
    let middle = (eye / cell).round() * cell;
    for line in -count..=count {
        let away = line as f32 * cell;
        for axis in 0..2 {
            let (mut from, mut to) = (middle.with_z(0.0), middle.with_z(0.0));
            from[axis] += away;
            to[axis] += away;
            from[1 - axis] -= reach;
            to[1 - axis] += reach;
            let own = (from[axis] / cell).round() as i64;
            let (ink, alpha) = match own {
                0 => (Theme::AXES[1 - axis], 150),
                own if own % 10 == 0 => (Theme::TEXT, 60),
                _ => (Theme::TEXT, 26),
            };
            if let Some([a, b]) = lens.segment(from, to) {
                ui.draw.line(a, b, 1.0, with_alpha(ink, alpha));
            }
        }
    }
}

fn border(ui: &mut Ui, lens: &Lens, middle: Vec3, high: f32, ink: thrust_ui::Color) {
    let half = Vec3::new(high * 0.5 * WIDE, high * 0.5, 0.0);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)];
    let points = corners.map(|(x, y)| lens.show(middle.with_z(0.0) + half * Vec3::new(x, y, 0.0)));
    let points: Vec<_> = points.into_iter().flatten().collect();
    ui.draw.path(&points, 1.5, ink);
}

pub fn borders(ui: &mut Ui, work: &Work, lens: &Lens) {
    for (id, icon) in &work.marks.1 {
        if *icon != Icon::Camera {
            continue;
        }
        let camera = work.part(*id, "Camera").unwrap_or_default();
        let high = camera.get("height").and_then(Value::as_f64).unwrap_or(10.0) as f32;
        let middle = Vec3::from(work.global(*id).translation);
        border(ui, lens, middle, high, with_alpha(Theme::TEXT, 90));
    }
    let fixed = ["Sprite", "Text"].iter().any(|part| {
        let part = work.part(work.selection, part);
        part.is_some_and(|part| part.get("on_screen").and_then(Value::as_bool) == Some(true))
    });
    if fixed {
        border(ui, lens, Vec3::ZERO, 10.0, with_alpha(Theme::ACCENT, 170));
    }
}

pub fn paint(map: &str, [column, row]: [i32; 2], letter: char) -> (String, [i32; 2]) {
    let mut lines: Vec<Vec<char>> = map.split('\n').map(|line| line.chars().collect()).collect();
    if map.is_empty() {
        lines.clear();
    }
    let (left, up) = ((-column).max(0), (-row).max(0));
    let wide = lines.iter().map(Vec::len).max().unwrap_or(0) as i32;
    let inside = (0..wide).contains(&column) && (0..lines.len() as i32).contains(&row);
    let grown = [
        wide.max(column + 1) + left,
        (lines.len() as i32).max(row + 1) + up,
    ];
    if (letter == EMPTY && !inside) || grown.iter().any(|side| *side > LARGEST) {
        return (map.to_owned(), [0, 0]);
    }
    for _ in 0..up {
        lines.insert(0, Vec::new());
    }
    for line in &mut lines {
        if left > 0 && !line.is_empty() {
            line.splice(0..0, std::iter::repeat_n(EMPTY, left as usize));
        }
    }
    let (column, row) = ((column + left) as usize, (row + up) as usize);
    while lines.len() <= row {
        lines.push(Vec::new());
    }
    let line = &mut lines[row];
    while line.len() <= column {
        line.push(EMPTY);
    }
    line[column] = letter;
    let lines = lines.iter().map(|line| {
        let line: String = line.iter().collect();
        line.trim_end_matches(EMPTY).to_owned()
    });
    let text = lines.collect::<Vec<_>>().join("\n");
    (text.trim_end_matches('\n').to_owned(), [left, up])
}

fn letter_at(map: &str, [column, row]: [i32; 2]) -> Option<char> {
    let line = map.split('\n').nth(usize::try_from(row).ok()?)?;
    line.chars().nth(usize::try_from(column).ok()?)
}

fn whole(value: &Value, name: &str) -> usize {
    value.get(name).and_then(Value::as_u64).unwrap_or(1).max(1) as usize
}

fn tile_part([columns, rows]: [usize; 2], index: usize) -> [f32; 4] {
    let most = columns.max(rows) as f32;
    let margin = [(most - columns as f32) * 0.5, (most - rows as f32) * 0.5];
    let place = [index % columns, index / columns];
    let from = [0, 1].map(|axis| (margin[axis] + place[axis] as f32 + 0.06) / most);
    let step = 0.88 / most;
    [from[0], from[1], from[0] + step, from[1] + step]
}

fn kind_menu(work: &Work, place: Rect, kinds: &str, cell: u32) -> Menu {
    let own = TileKind::of(kinds, cell);
    let rows = TileKind::ALL.into_iter().map(|(kind, _)| {
        let key = match kind {
            TileKind::Solid => "tile.solid",
            TileKind::Rising => "tile.rising",
            TileKind::Falling => "tile.falling",
            TileKind::OneWay => "tile.one_way",
            TileKind::Air => "tile.air",
        };
        let act = Act::SetField("Tiles".into(), "kinds".into(), kind.write(kinds, cell).into());
        (work.t(key).to_owned(), act, kind == own)
    });
    let mut menu = Menu::choices(place, rows.collect());
    menu.width = 240.0;
    menu
}

fn kind_mark(ui: &mut Ui, place: Rect, kind: TileKind) {
    let inner = place.inset(3.0, 3.0);
    let (left, right) = (inner.x, inner.right());
    let (top, bottom) = (inner.y, inner.bottom());
    let line = match kind {
        TileKind::Solid => return,
        TileKind::Rising => [[left, bottom], [right, top]],
        TileKind::Falling => [[left, top], [right, bottom]],
        TileKind::OneWay => [[left, top], [right, top]],
        TileKind::Air => {
            ui.draw.fill(inner, 0.0, with_alpha(Theme::PANEL, 150));
            return;
        }
    };
    ui.draw.line(line[0], line[1], 4.0, Theme::PANEL);
    ui.draw.line(line[0], line[1], 2.0, Theme::ACCENT);
}

pub fn brushes(ui: &mut Ui, work: &mut Work, rect: Rect) -> bool {
    let tiles = work.part(work.selection, "Tiles").filter(|_| !work.through_game);
    let Some(tiles) = tiles else {
        (work.brush, work.bricks) = (None, None);
        return false;
    };
    let count = (whole(&tiles, "columns") * whole(&tiles, "rows")).clamp(1, CELLS.len());
    let columns = count.min(SHOWN);
    let rows = count.div_ceil(SHOWN);
    let size = [columns as f32 * 32.0 + 108.0, rows as f32 * 32.0 + 8.0];
    let place = Rect::new(rect.x + 10.0, rect.y + 52.0, size[0], size[1]);
    ui.draw.fill(place, 8.0, with_alpha(Theme::PANEL, 225));
    let inner = place.inset(4.0, 4.0);
    let mut wanted = None;
    let cell = |index: usize| {
        let (column, row) = (index % SHOWN, index / SHOWN);
        Rect::new(
            inner.x + 100.0 + column as f32 * 32.0,
            inner.y + row as f32 * 32.0,
            30.0,
            30.0,
        )
    };
    for (index, (icon, letter, key)) in [
        (Icon::Move, None, "brush.move"),
        (Icon::Trash, Some(EMPTY), "brush.clear"),
    ]
    .into_iter()
    .enumerate()
    {
        let button = Rect::new(inner.x + index as f32 * 32.0, inner.y, 30.0, 30.0);
        let tone = if work.brush == letter {
            Tone::Main
        } else {
            Tone::Quiet
        };
        if ui.icon_button(("brush", index), button, icon, tone, work.t(key)) {
            wanted = Some(letter);
        }
    }
    let sheet = [whole(&tiles, "columns"), whole(&tiles, "rows")];
    let around = work.brush.and_then(|letter| Bricks::around(letter, sheet));
    let button = Rect::new(inner.x + 64.0, inner.y, 30.0, 30.0);
    let tone = if work.bricks.is_some() {
        Tone::Main
    } else {
        Tone::Quiet
    };
    if ui.icon_button("brush-smart", button, Icon::Grid, tone, work.t("brush.smart")) {
        match (work.bricks, around) {
            (None, None) => work.tell(work.t("brush.smart.how"), Mood::Bad),
            (None, around) => work.bricks = around,
            _ => work.bricks = None,
        }
    }
    let file = tiles.get("picture").and_then(Value::as_str).unwrap_or_default();
    let file = (!file.is_empty()).then(|| work.project.root.join("assets").join(file));
    let picture = file.and_then(|file| work.thumbs.get(&file));
    let kinds = text(&tiles, "kinds").to_owned();
    let mut asked = None;
    for (index, letter) in CELLS.chars().take(count).enumerate() {
        let own = work.brush == Some(letter);
        let ring = work.bricks.is_some_and(|bricks| bricks.holds(letter));
        let tone = match (own, ring) {
            (true, _) => Tone::Main,
            (_, true) => Tone::Plain,
            _ => Tone::Quiet,
        };
        let place = cell(index);
        let title = if picture.is_some() {
            String::new()
        } else {
            index.to_string()
        };
        if ui.button(("brush-cell", index), place, &title, tone) {
            wanted = Some(Some(letter));
        }
        if let Some(picture) = picture {
            ui.draw
                .thumb_part(place.inset(3.0, 3.0), picture, tile_part(sheet, index));
        }
        kind_mark(ui, place, TileKind::of(&kinds, index as u32));
        if ui.over(place) && ui.right_clicked() {
            asked = Some((place, index as u32));
        }
    }
    if let Some((place, cell)) = asked {
        work.menu = Some(kind_menu(work, place, &kinds, cell));
    }
    if let Some(wanted) = wanted {
        work.brush = wanted;
        if let Some(around) = wanted.and_then(|letter| Bricks::around(letter, sheet))
            && work.bricks.is_some()
        {
            work.bricks = Some(around);
        }
    }
    ui.over(place)
}

pub fn stroke(ui: &mut Ui, work: &mut Work, lens: &Lens, usable: bool) -> bool {
    let Some(letter) = work.brush.filter(|_| !work.through_game) else {
        return false;
    };
    let id = work.selection;
    let Some(tiles) = work.part(id, "Tiles") else {
        return false;
    };
    let matrix = work.global(id);
    let Some(point) = on_plane(Vec3::Z, Vec3::ZERO, lens.ray(ui.pointer.at)) else {
        return false;
    };
    let own = matrix.inverse().transform_point3(point);
    if !own.is_finite() {
        return false;
    }
    let cell = [own.x.floor() as i32, (-own.y).floor() as i32];
    if usable {
        let corner = Vec2::new(cell[0] as f32, -cell[1] as f32);
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, -1.0), (0.0, -1.0), (0.0, 0.0)];
        let line = corners.iter().filter_map(|(x, y)| {
            lens.show(matrix.transform_point3((corner + Vec2::new(*x, *y)).extend(0.0)))
        });
        let line: Vec<_> = line.collect();
        ui.draw.path(&line, 2.0, Theme::ACCENT);
    }
    if ui.pressed() && usable {
        work.stroke = Some(work.document.changes);
    }
    if !ui.pointer.down {
        work.stroke = None;
    }
    let Some(number) = work.stroke else {
        return usable;
    };
    let map = tiles.get("map").and_then(Value::as_str).unwrap_or_default();
    let bricks = work
        .bricks
        .filter(|bricks| letter == EMPTY || bricks.holds(letter));
    if let Some(bricks) = bricks
        && letter != EMPTY
        && letter_at(map, cell).is_some_and(|known| bricks.holds(known))
    {
        return true;
    }
    let (mut next, [left, up]) = paint(map, cell, letter);
    if let Some(bricks) = bricks.filter(|_| next != map) {
        next = bricks.tidy(&next, [cell[0] + left, cell[1] + up]);
    }
    if next != map {
        let merge = format!("paint tiles {number}");
        work.set_field(id, "Tiles", "map", next.into(), &merge);
        if left + up > 0
            && let Some(place) = work.part(id, "Place")
        {
            let [position, rotation, scale] = crate::work::local_of(&place);
            let way = Vec3::new(-left as f32, up as f32, 0.0) * scale;
            let position = position + crate::view::turn_of(rotation) * way;
            work.set_field(id, "Place", "position", crate::work::triple(position), &merge);
        }
    }
    true
}

impl Work {
    pub fn is_flat(&self) -> bool {
        let space = self.document.state.world.get("Space");
        space
            .and_then(|space| space.get("flat")?.as_bool())
            .unwrap_or(false)
    }

    pub fn top_layer(&self) -> i64 {
        let things = self.document.state.things.iter();
        let layers = things.filter_map(|thing| {
            let part = thing.parts.get("Sprite").or_else(|| thing.parts.get("Tiles"))?;
            part.get("layer")?.as_i64()
        });
        layers.max().unwrap_or(0)
    }

    pub fn aspect_of(&self, picture: &str) -> [f32; 2] {
        let size = image::image_dimensions(self.project.root.join("assets").join(picture));
        size.map_or([1.0, 1.0], |(wide, high)| [wide as f32 / high.max(1) as f32, 1.0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_grow_where_they_are_painted_and_shrink_when_cleared() {
        assert_eq!(paint("", [1, 1], '2'), ("\n.2".into(), [0, 0]));
        assert_eq!(paint("00", [-1, 0], '1'), ("100".into(), [1, 0]));
        assert_eq!(paint("0", [0, -2], '1'), ("1\n\n0".into(), [0, 2]));
        assert_eq!(paint("01", [1, 0], EMPTY), ("0".into(), [0, 0]));
        assert_eq!(paint("0", [5, 5], EMPTY), ("0".into(), [0, 0]));
        assert_eq!(paint("0", [9999, 0], '1').0, "0");
    }
}

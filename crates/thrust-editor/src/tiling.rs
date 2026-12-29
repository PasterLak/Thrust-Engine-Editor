use crate::bricks::Bricks;
use crate::menu::{Menu, item};
use crate::view::{Lens, on_plane};
use crate::work::{Act, Mood, Work};
use serde_json::Value;
use std::path::Path;
use thrust_core::math::{Vec2, Vec3};
use thrust_play::{MOST_TILES, TileKind, Tiles};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, with_alpha};
use thrust_wire::text;

pub const EMPTY: char = '.';
const LARGEST: i32 = 512;
const SHOWN: usize = 12;
const WIDEST: usize = 16;
const LINES: usize = 6;
const STEP: f32 = 32.0;
const BUTTONS: usize = 5;
const FRAMES: [u32; 6] = [1, 2, 3, 4, 6, 8];
const BLOCK: usize = 4;

type Cell = [i32; 2];
type Lines = Vec<Vec<char>>;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Way {
    #[default]
    Draw,
    Area,
    Fill,
}

#[derive(Default)]
pub struct Tiling {
    pub way: Way,
    from: Option<Cell>,
}

fn lines_of(map: &str) -> Lines {
    if map.is_empty() {
        return Vec::new();
    }
    map.split('\n').map(|line| line.chars().collect()).collect()
}

fn text_of(lines: &Lines) -> String {
    let lines = lines.iter().map(|line| {
        let line: String = line.iter().collect();
        line.trim_end_matches(EMPTY).to_owned()
    });
    let text = lines.collect::<Vec<_>>().join("\n");
    text.trim_end_matches('\n').to_owned()
}

fn letter_at(lines: &Lines, [column, row]: Cell) -> Option<char> {
    let line = lines.get(usize::try_from(row).ok()?)?;
    line.get(usize::try_from(column).ok()?).copied()
}

pub fn cover(map: &str, one: Cell, other: Cell, letter: char) -> (String, Cell) {
    let mut lines = lines_of(map);
    let wide = lines.iter().map(Vec::len).max().unwrap_or(0) as i32;
    let size = [wide, lines.len() as i32];
    let axes = [0, 1];
    let mut low = axes.map(|axis| one[axis].min(other[axis]));
    let mut high = axes.map(|axis| one[axis].max(other[axis]));
    if letter == EMPTY {
        low = low.map(|side| side.max(0));
        high = axes.map(|axis| high[axis].min(size[axis] - 1));
        if axes.iter().any(|axis| low[*axis] > high[*axis]) {
            return (map.to_owned(), [0, 0]);
        }
    }
    let [left, up] = low.map(|side| (-side).max(0));
    let grown = [size[0].max(high[0] + 1) + left, size[1].max(high[1] + 1) + up];
    if axes.iter().any(|axis| grown[*axis] > LARGEST.max(size[*axis])) {
        return (map.to_owned(), [0, 0]);
    }
    lines.splice(0..0, std::iter::repeat_n(Vec::new(), up as usize));
    if left > 0 {
        for line in lines.iter_mut().filter(|line| !line.is_empty()) {
            line.splice(0..0, std::iter::repeat_n(EMPTY, left as usize));
        }
    }
    let [columns, rows] = [(low[0] + left, high[0] + left), (low[1] + up, high[1] + up)]
        .map(|(from, to)| from as usize..to as usize + 1);
    if lines.len() < rows.end {
        lines.resize(rows.end, Vec::new());
    }
    for line in &mut lines[rows] {
        if line.len() < columns.end {
            line.resize(columns.end, EMPTY);
        }
        line[columns.clone()].fill(letter);
    }
    (text_of(&lines), [left, up])
}

pub fn flood(map: &str, start: Cell, letter: char) -> (String, [Cell; 2]) {
    let mut lines = lines_of(map);
    let wide = lines.iter().map(Vec::len).max().unwrap_or(0);
    let old = letter_at(&lines, start).unwrap_or(EMPTY);
    for line in &mut lines {
        line.resize(wide, EMPTY);
    }
    let mut span = [start, start];
    if old == letter || letter_at(&lines, start).is_none() {
        return (map.to_owned(), span);
    }
    let mut waiting = vec![start];
    while let Some([column, row]) = waiting.pop() {
        if letter_at(&lines, [column, row]) != Some(old) {
            continue;
        }
        lines[row as usize][column as usize] = letter;
        span = [
            [span[0][0].min(column), span[0][1].min(row)],
            [span[1][0].max(column), span[1][1].max(row)],
        ];
        waiting.extend([
            [column - 1, row],
            [column + 1, row],
            [column, row - 1],
            [column, row + 1],
        ]);
    }
    (text_of(&lines), span)
}

fn whole(value: &Value, name: &str) -> usize {
    value.get(name).and_then(Value::as_u64).unwrap_or(1).max(1) as usize
}

fn kind_menu(work: &Work, place: Rect, [kinds, moving]: [&str; 2], [cell, count]: [u32; 2]) -> Menu {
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
    let own = Tiles::frames(moving, cell);
    let frames = FRAMES
        .into_iter()
        .filter(|frames| cell + frames <= count)
        .map(|frames| {
            let title = if frames == 1 {
                work.t("tile.still").to_owned()
            } else {
                format!("{}: {frames}", work.t("tile.moving"))
            };
            let next = Tiles::animate(moving, cell, frames);
            let mut row = item(
                title,
                "",
                Act::SetField("Tiles".into(), "moving".into(), next.into()),
            );
            row.marked = frames == own;
            row
        });
    menu.groups.push(frames.collect());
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
            ui.draw.fill(inner, 0.0, with_alpha(Theme::panel(), 150));
            return;
        }
    };
    ui.draw.line(line[0], line[1], 4.0, Theme::panel());
    ui.draw.line(line[0], line[1], 2.0, Theme::accent());
}

fn tile_picture(
    ui: &mut Ui,
    work: &mut Work,
    file: &Path,
    place: Rect,
    sheet: [usize; 2],
    index: usize,
) -> bool {
    let at = [index % sheet[0], index / sheet[0]];
    let block = at.map(|place| place / BLOCK);
    let Some(cell) = work.thumbs.part(file, sheet, block) else {
        return false;
    };
    let inside = at.map(|place| (place % BLOCK) as f32 / BLOCK as f32);
    let (edge, step) = (0.01, 1.0 / BLOCK as f32);
    let from = inside.map(|side| side + edge);
    let part = [
        from[0],
        from[1],
        from[0] + step - edge * 2.0,
        from[1] + step - edge * 2.0,
    ];
    ui.draw.thumb_part(place, cell, part);
    true
}

fn tools(ui: &mut Ui, work: &mut Work, inner: Rect, sheet: [usize; 2]) {
    let place = |index: usize| Rect::new(inner.x + index as f32 * STEP, inner.y, 30.0, 30.0);
    let tone = |on: bool| if on { Tone::Main } else { Tone::Quiet };
    let paints = work.brush.is_some();
    for (index, icon, letter, key) in [
        (0, Icon::Move, None, "brush.move"),
        (1, Icon::Trash, Some(EMPTY), "brush.clear"),
    ] {
        let on = work.brush == letter;
        if ui.icon_button(("brush", index), place(index), icon, tone(on), work.t(key)) {
            work.brush = letter;
        }
    }
    let smart = work.bricks.is_some();
    if ui.icon_button(
        "brush-smart",
        place(2),
        Icon::Grid,
        tone(smart),
        work.t("brush.smart"),
    ) {
        let around = work.brush.and_then(|letter| Bricks::around(letter, sheet));
        match (smart, around) {
            (false, None) => work.tell(work.t("brush.smart.how"), Mood::Bad),
            (false, around) => work.bricks = around,
            _ => work.bricks = None,
        }
    }
    for (index, icon, way, key) in [
        (3, Icon::Area, Way::Area, "brush.area"),
        (4, Icon::Paint, Way::Fill, "brush.fill"),
    ] {
        let on = work.tiling.way == way;
        if ui.icon_button(
            ("brush", index),
            place(index),
            icon,
            tone(on && paints),
            work.t(key),
        ) {
            work.tiling.way = if on { Way::Draw } else { way };
        }
    }
}

pub fn brushes(ui: &mut Ui, work: &mut Work, rect: Rect) -> bool {
    let tiles = work.part(work.selection, "Tiles").filter(|_| !work.through_game);
    let Some(tiles) = tiles else {
        (work.brush, work.bricks) = (None, None);
        return false;
    };
    let sheet = [whole(&tiles, "columns"), whole(&tiles, "rows")];
    let count = (sheet[0] * sheet[1]).clamp(1, MOST_TILES as usize);
    let columns = if sheet[1] > 1 && (3..=WIDEST).contains(&sheet[0]) {
        sheet[0]
    } else {
        count.min(SHOWN)
    };
    let rows = count.div_ceil(columns);
    let left = BUTTONS as f32 * STEP + 4.0;
    let view = [columns as f32 * STEP, rows.min(LINES) as f32 * STEP];
    let place = Rect::new(rect.x + 10.0, rect.y + 52.0, left + view[0] + 14.0, view[1] + 8.0);
    ui.draw.fill(place, 8.0, with_alpha(Theme::panel(), 225));
    let inner = place.inset(4.0, 4.0);
    tools(ui, work, inner, sheet);
    let view = Rect::new(inner.x + left, inner.y, view[0] + 6.0, view[1]);
    let turned = ui.scroll(("brush-cells", work.selection), view, rows as f32 * STEP);
    let file = text(&tiles, "picture");
    let file = (!file.is_empty()).then(|| work.project.places.home("assets").join(file));
    let [kinds, moving] = ["kinds", "moving"].map(|name| text(&tiles, name).to_owned());
    let mut asked = None;
    ui.draw.push_clip(view);
    let first = (turned / STEP) as usize;
    let seen = first * columns..((first + LINES + 1) * columns).min(count);
    for index in seen {
        let place = Rect::new(
            view.x + (index % columns) as f32 * STEP,
            view.y + (index / columns) as f32 * STEP - turned,
            30.0,
            30.0,
        );
        let letter = Tiles::letter(index as u32);
        let own = work.brush == Some(letter);
        let ring = work.bricks.is_some_and(|bricks| bricks.holds(letter));
        let tone = match (own, ring) {
            (true, _) => Tone::Main,
            (_, true) => Tone::Plain,
            _ => Tone::Quiet,
        };
        let title = if file.is_none() {
            index.to_string()
        } else {
            String::new()
        };
        let over = ui.over(place) && ui.over(view);
        if ui.button(("brush-cell", index), place, &title, tone) && over {
            work.brush = Some(letter);
            if let Some(around) = Bricks::around(letter, sheet).filter(|_| work.bricks.is_some()) {
                work.bricks = Some(around);
            }
        }
        if let Some(file) = &file {
            tile_picture(ui, work, file, place.inset(3.0, 3.0), sheet, index);
        }
        kind_mark(ui, place, TileKind::of(&kinds, index as u32));
        if Tiles::frames(&moving, index as u32) > 1 {
            let mark = Rect::new(place.right() - 9.0, place.bottom() - 9.0, 6.0, 6.0);
            ui.draw.fill(mark, 3.0, Theme::accent());
        }
        if over && ui.right_clicked() {
            asked = Some((place, index as u32));
        }
    }
    ui.draw.pop_clip();
    if let Some((place, cell)) = asked {
        work.menu = Some(kind_menu(work, place, [&kinds, &moving], [cell, count as u32]));
    }
    let layers = crate::sheets::show(ui, work, [place.x, place.bottom() + 6.0]);
    layers | ui.over(place)
}

fn frame(ui: &mut Ui, lens: &Lens, matrix: &thrust_core::math::Affine3A, one: Cell, other: Cell) {
    let low = Vec2::new(one[0].min(other[0]) as f32, -one[1].min(other[1]) as f32);
    let high = Vec2::new(
        one[0].max(other[0]) as f32 + 1.0,
        -one[1].max(other[1]) as f32 - 1.0,
    );
    let corners = [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y), low];
    let line = corners
        .iter()
        .filter_map(|corner| lens.show(matrix.transform_point3(corner.extend(0.0))));
    let line: Vec<_> = line.collect();
    ui.draw.path(&line, 2.0, Theme::accent());
}

pub fn stroke(ui: &mut Ui, work: &mut Work, lens: &Lens, usable: bool) -> bool {
    let id = work.selection;
    let tiles = work.part(id, "Tiles").filter(|_| !work.through_game);
    let (Some(letter), Some(tiles)) = (work.brush, tiles) else {
        work.tiling.from = None;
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
    let map = text(&tiles, "map");
    let keys = ui.pointer.modifiers;
    if keys.alt {
        if ui.pressed() && usable {
            pick(work, map, cell, &tiles);
        }
        return usable;
    }
    let way = if keys.shift { Way::Area } else { work.tiling.way };
    if usable || work.tiling.from.is_some() {
        frame(ui, lens, &matrix, work.tiling.from.unwrap_or(cell), cell);
    }
    if ui.pressed() && usable {
        match way {
            Way::Draw => work.stroke = Some(work.document.changes),
            Way::Area => work.tiling.from = Some(cell),
            Way::Fill => {
                let (next, span) = flood(map, cell, letter);
                put(work, map, (next, [0, 0]), span, "fill tiles");
            }
        }
    }
    if ui.pointer.down {
        if let Some(number) = work.stroke {
            draw(work, map, cell, letter, &format!("paint tiles {number}"));
        }
        return usable || work.tiling.from.is_some() || work.stroke.is_some();
    }
    work.stroke = None;
    if let Some(from) = work.tiling.from.take() {
        put(
            work,
            map,
            cover(map, from, cell, letter),
            [from, cell],
            "cover tiles",
        );
        return true;
    }
    usable
}

fn pick(work: &mut Work, map: &str, cell: Cell, tiles: &Value) {
    let letter = letter_at(&lines_of(map), cell).unwrap_or(EMPTY);
    work.brush = Some(letter);
    if work.bricks.is_some() {
        let sheet = [whole(tiles, "columns"), whole(tiles, "rows")];
        let kept = work.bricks.filter(|bricks| bricks.holds(letter));
        work.bricks = Bricks::around(letter, sheet).or(kept);
    }
}

fn draw(work: &mut Work, map: &str, cell: Cell, letter: char, merge: &str) {
    let same = work.bricks.filter(|bricks| bricks.holds(letter));
    let known = letter_at(&lines_of(map), cell);
    if same.is_some_and(|bricks| known.is_some_and(|known| bricks.holds(known))) {
        return;
    }
    put(work, map, cover(map, cell, cell, letter), [cell, cell], merge);
}

fn put(work: &mut Work, map: &str, (next, [left, up]): (String, Cell), span: [Cell; 2], merge: &str) {
    if next == map {
        return;
    }
    let bricks = work.bricks.filter(|bricks| {
        work.brush
            .is_some_and(|letter| letter == EMPTY || bricks.holds(letter))
    });
    let next = match bricks {
        Some(bricks) => {
            let span = span.map(|[column, row]| [column + left, row + up]);
            bricks.tidy(&next, span)
        }
        None => next,
    };
    let id = work.selection;
    let number = work.document.changes;
    let merge = if merge.starts_with("paint") {
        merge.to_owned()
    } else {
        format!("{merge} {number}")
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    fn paint(map: &str, cell: Cell, letter: char) -> (String, Cell) {
        cover(map, cell, cell, letter)
    }

    #[test]
    fn maps_grow_where_they_are_painted_and_shrink_when_cleared() {
        assert_eq!(paint("", [1, 1], '2'), ("\n.2".into(), [0, 0]));
        assert_eq!(paint("00", [-1, 0], '1'), ("100".into(), [1, 0]));
        assert_eq!(paint("0", [0, -2], '1'), ("1\n\n0".into(), [0, 2]));
        assert_eq!(paint("01", [1, 0], EMPTY), ("0".into(), [0, 0]));
        assert_eq!(paint("0", [5, 5], EMPTY), ("0".into(), [0, 0]));
        assert_eq!(paint("0", [9999, 0], '1').0, "0");
        let wide = "0".repeat(LARGEST as usize + 9);
        assert_eq!(paint(&wide, [0, 0], '1').0, format!("1{}", &wide[1..]));
        assert_eq!(paint(&wide, [-1, 0], '1').0, wide);
    }

    #[test]
    fn a_rectangle_covers_all_its_cells() {
        assert_eq!(cover("0", [1, 1], [-1, 0], '2'), ("222\n222".into(), [1, 0]));
        assert_eq!(cover("000\n000", [1, 0], [9, 9], EMPTY), ("0\n0".into(), [0, 0]));
        assert_eq!(cover("0", [-5, -5], [-1, -1], EMPTY), ("0".into(), [0, 0]));
    }

    #[test]
    fn a_fill_stops_at_other_tiles() {
        assert_eq!(flood("0010\n0010", [0, 0], '2').0, "2210\n2210");
        assert_eq!(
            flood("111\n1.1\n111", [1, 1], '2'),
            ("111\n121\n111".into(), [[1, 1], [1, 1]])
        );
        assert_eq!(flood("0", [3, 0], '2').0, "0");
        assert_eq!(flood("00\n00", [0, 1], EMPTY).0, "");
    }

    #[test]
    fn a_smart_rectangle_gets_its_edges() {
        let bricks = Bricks::around('5', [4, 3]).unwrap();
        let (map, _) = cover("", [0, 0], [3, 2], '5');
        assert_eq!(bricks.tidy(&map, [[0, 0], [3, 2]]), "0112\n4556\n899a");
    }
}

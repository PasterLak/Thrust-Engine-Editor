use crate::checks::facts::Seen;
use thrust_core::math::Vec2;
use thrust_play::{TileKind, Tiles};
use thrust_wire::text;

const STEP: f32 = 0.5;
const MOST: usize = 1024;
const OPEN: u32 = 0;
const WALL: u32 = u32::MAX;
const SOLID: u32 = u32::MAX - 1;

#[derive(Default)]
pub struct Areas {
    pub inside: Vec<(usize, u32)>,
    pub beside: Vec<(usize, u32)>,
}

struct Grid {
    low: Vec2,
    step: f32,
    wide: usize,
    high: usize,
    cells: Vec<u32>,
}

impl Grid {
    fn new(low: Vec2, top: Vec2) -> Self {
        let size = top - low;
        let step = STEP.max(size.x.max(size.y) / MOST as f32);
        let count = |side: f32| ((side / step).ceil() as usize).clamp(1, MOST + 1);
        let (wide, high) = (count(size.x), count(size.y));
        Self {
            low,
            step,
            wide,
            high,
            cells: vec![OPEN; wide * high],
        }
    }

    fn at(&self, place: Vec2) -> Option<usize> {
        let own = (place - self.low) / self.step;
        let (x, y) = (own.x.floor(), own.y.floor());
        let inside = x >= 0.0 && y >= 0.0 && (x as usize) < self.wide && (y as usize) < self.high;
        inside.then(|| y as usize * self.wide + x as usize)
    }

    fn within(&self, middle: Vec2, half: Vec2) -> Vec<usize> {
        let side = |value: f32, most: usize| (value.max(0.0) as usize).min(most);
        let low = (middle - half - self.low) / self.step;
        let top = (middle + half - self.low) / self.step;
        let rows = side((low.y - 0.5).ceil(), self.high)..side((top.y + 0.5).floor(), self.high);
        let columns = side((low.x - 0.5).ceil(), self.wide)..side((top.x + 0.5).floor(), self.wide);
        rows.flat_map(|row| columns.clone().map(move |column| (row, column)))
            .map(|(row, column)| row * self.wide + column)
            .collect()
    }

    fn fill(&mut self, middle: Vec2, half: Vec2, kind: u32) {
        for cell in self.within(middle, half) {
            if self.cells[cell] != WALL {
                self.cells[cell] = kind;
            }
        }
    }

    fn flood(&mut self) {
        let (mut next, mut open) = (1, Vec::new());
        for start in 0..self.cells.len() {
            if self.cells[start] != OPEN {
                continue;
            }
            self.cells[start] = next;
            open.push(start);
            while let Some(cell) = open.pop() {
                let (x, y) = (cell % self.wide, cell / self.wide);
                let beside = [
                    (x > 0).then(|| cell - 1),
                    (x + 1 < self.wide).then_some(cell + 1),
                    (y > 0).then(|| cell - self.wide.min(cell)),
                    (y + 1 < self.high).then_some(cell + self.wide),
                ];
                for other in beside.into_iter().flatten() {
                    if self.cells[other] == OPEN {
                        self.cells[other] = next;
                        open.push(other);
                    }
                }
            }
            next += 1;
        }
    }
}

fn is_solid(own: &Seen) -> bool {
    let body = own.parts.get("Body");
    body.is_some_and(|body| {
        text(body, "motion") == "Fixed" && body.get("trigger").and_then(|flag| flag.as_bool()) != Some(true)
    })
}

pub fn of(things: &[Seen]) -> Areas {
    let (mut low, mut top) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    let mut walls = Vec::new();
    for own in things.iter().filter(|own| is_solid(own)) {
        let Some(tiles) = own.parts.get("Tiles") else {
            continue;
        };
        let kinds = text(tiles, "kinds");
        for (middle, cell) in Tiles::cells(text(tiles, "map")) {
            if TileKind::of(kinds, cell) == TileKind::Solid {
                let (middle, half) = (own.place + middle * own.size, own.size.abs() * 0.5);
                (low, top) = (low.min(middle - half), top.max(middle + half));
                walls.push((middle, half));
            }
        }
    }
    if walls.is_empty() {
        return Areas::default();
    }
    let margin = Vec2::splat(STEP * 2.0);
    let mut grid = Grid::new(low - margin, top + margin);
    for (middle, half) in walls {
        grid.fill(middle, half, WALL);
    }
    let solid = |own: &&Seen| is_solid(own) && !own.parts.contains_key("Tiles");
    for own in things.iter().filter(solid) {
        grid.fill(own.place, own.size.abs() * 0.5, SOLID);
    }
    grid.flood();
    let is_area = |cell: &u32| *cell != WALL && *cell != SOLID;
    let mut found = Areas::default();
    for (index, own) in things.iter().enumerate() {
        if own.parts.contains_key("Tiles") {
            continue;
        }
        if is_solid(own) {
            let half = own.size.abs() * 0.5 + Vec2::splat(grid.step);
            let cells = grid.within(own.place, half);
            let mut beside: Vec<_> = cells.into_iter().map(|cell| grid.cells[cell]).collect();
            beside.retain(is_area);
            beside.sort_unstable();
            beside.dedup();
            found.beside.extend(beside.into_iter().map(|area| (index, area)));
        } else if let Some(area) = grid.at(own.place).map(|cell| grid.cells[cell]).filter(is_area) {
            found.inside.push((index, area));
        }
    }
    found
}

pub fn is_flat(world: &serde_json::Map<String, serde_json::Value>) -> bool {
    let space = world.get("Space");
    space.is_some_and(|space| space.get("flat").and_then(|flat| flat.as_bool()) == Some(true))
}

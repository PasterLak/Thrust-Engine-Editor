mod walk;

use crate::solids::{Solids, away};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use thrust_core::math::Vec2;

const MOST: usize = 220;
const FINEST: f32 = 0.25;
const EDGE: f32 = 3.0;
const STRAIGHT: u32 = 10;
const ASLANT: u32 = 14;

struct Grid {
    low: Vec2,
    cell: f32,
    wide: usize,
    high: usize,
    taken: Vec<bool>,
}

#[derive(Default)]
pub struct Plane {
    solids: Solids,
    shapes: Vec<Vec<Vec2>>,
    grids: HashMap<u32, Grid>,
    bounds: [Vec2; 2],
    trails: HashMap<thrust_ecs::Entity, Trail>,
}

struct Trail {
    goal: Vec2,
    spots: Vec<Vec2>,
    lost: bool,
    age: u32,
}

impl Grid {
    fn new(shapes: &[Vec<Vec2>], [low, high]: [Vec2; 2], radius: f32) -> Self {
        let size = high - low;
        let cell = (radius * 0.6).max(FINEST).max(size.max_element() / MOST as f32);
        let count = |side: f32| ((side / cell).ceil() as usize).clamp(1, MOST + 1);
        let (wide, high) = (count(size.x), count(size.y));
        let mut grid = Self {
            low,
            cell,
            wide,
            high,
            taken: vec![false; wide * high],
        };
        for shape in shapes {
            let first = shape.iter().copied().fold(Vec2::INFINITY, Vec2::min) - radius;
            let last = shape.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max) + radius;
            let ([left, bottom], [right, top]) = (grid.cell_at(first), grid.cell_at(last));
            for row in bottom..=top {
                for column in left..=right {
                    let taken = away(shape, grid.spot([column, row])) < radius;
                    grid.taken[row * wide + column] |= taken;
                }
            }
        }
        grid
    }

    fn cell_at(&self, point: Vec2) -> [usize; 2] {
        let place = (point - self.low) / self.cell;
        [
            (place.x.max(0.0) as usize).min(self.wide - 1),
            (place.y.max(0.0) as usize).min(self.high - 1),
        ]
    }

    fn spot(&self, [column, row]: [usize; 2]) -> Vec2 {
        self.low + (Vec2::new(column as f32, row as f32) + 0.5) * self.cell
    }

    fn free(&self, [column, row]: [usize; 2]) -> bool {
        !self.taken[row * self.wide + column]
    }

    fn nearest(&self, point: Vec2) -> Option<[usize; 2]> {
        let [column, row] = self.cell_at(point);
        for ring in 0..12_usize {
            let columns = column.saturating_sub(ring)..=(column + ring).min(self.wide - 1);
            let mut best: Option<([usize; 2], f32)> = None;
            for x in columns {
                for y in row.saturating_sub(ring)..=(row + ring).min(self.high - 1) {
                    let far = self.spot([x, y]).distance_squared(point);
                    if self.free([x, y]) && best.is_none_or(|(_, known)| far < known) {
                        best = Some(([x, y], far));
                    }
                }
            }
            if let Some((cell, _)) = best {
                return Some(cell);
            }
        }
        None
    }

    fn sees(&self, from: Vec2, to: Vec2) -> bool {
        let steps = (from.distance(to) / self.cell * 3.0).ceil().max(1.0) as u32;
        (0..=steps).all(|step| self.free(self.cell_at(from.lerp(to, step as f32 / steps as f32))))
    }

    fn find(&self, from: Vec2, to: Vec2) -> (Vec<Vec2>, bool) {
        let (Some(start), Some(goal)) = (self.nearest(from), self.nearest(to)) else {
            return (Vec::new(), true);
        };
        let guess = |[x, y]: [usize; 2]| {
            let (x, y) = (x.abs_diff(goal[0]) as u32, y.abs_diff(goal[1]) as u32);
            STRAIGHT * x.max(y) + (ASLANT - STRAIGHT) * x.min(y)
        };
        let index = |[x, y]: [usize; 2]| y * self.wide + x;
        let mut costs = vec![u32::MAX; self.taken.len()];
        let mut before = vec![usize::MAX; self.taken.len()];
        let mut open = BinaryHeap::from([Reverse((guess(start), 0, start))]);
        costs[index(start)] = 0;
        let mut best = (guess(start), start);
        while let Some(Reverse((_, cost, own))) = open.pop() {
            if cost > costs[index(own)] {
                continue;
            }
            best = best.min((guess(own), own));
            if own == goal {
                break;
            }
            for (x, y) in [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ] {
                let step =
                    |at: usize, by: isize, most: usize| at.checked_add_signed(by).filter(|at| *at < most);
                let (Some(column), Some(row)) = (step(own[0], x, self.wide), step(own[1], y, self.high))
                else {
                    continue;
                };
                let next = [column, row];
                let aslant = x != 0 && y != 0;
                let cut = aslant && !(self.free([column, own[1]]) && self.free([own[0], row]));
                if !self.free(next) || cut {
                    continue;
                }
                let cost = cost + if aslant { ASLANT } else { STRAIGHT };
                if cost < costs[index(next)] {
                    costs[index(next)] = cost;
                    before[index(next)] = index(own);
                    open.push(Reverse((cost + guess(next), cost, next)));
                }
            }
        }
        let lost = best.1 != goal;
        let mut cells = vec![self.spot(best.1)];
        let mut at = index(best.1);
        while before[at] != usize::MAX {
            at = before[at];
            cells.push(self.spot([at % self.wide, at / self.wide]));
        }
        cells.reverse();
        let inside = |point: Vec2| point.cmpge(self.low).all() && self.free(self.cell_at(point));
        if !lost && inside(to) {
            cells.push(to);
        }
        let mut spots = Vec::new();
        let (mut own, mut next) = (from, 0);
        while next < cells.len() {
            let far = (next..cells.len())
                .rev()
                .find(|index| self.sees(own, cells[*index]));
            next = far.unwrap_or(next);
            own = cells[next];
            spots.push(own);
            next += 1;
        }
        (spots, lost)
    }
}

impl Plane {
    fn renew(&mut self, shapes: Vec<Vec<Vec2>>, spots: impl Iterator<Item = Vec2>) {
        let points = shapes.iter().flatten().copied().chain(spots);
        let start = [Vec2::INFINITY, Vec2::NEG_INFINITY];
        let [low, high] = points.fold(start, |[low, high], point| [low.min(point), high.max(point)]);
        let [old_low, old_high] = self.bounds;
        let fits = low.cmpge(old_low).all() && high.cmple(old_high).all();
        if shapes != self.shapes || !fits {
            self.bounds = [low - EDGE * 2.0, high + EDGE * 2.0];
            self.shapes = shapes;
            self.grids.clear();
            self.trails.values_mut().for_each(|trail| trail.age = u32::MAX);
        }
    }

    fn grid(&mut self, radius: f32) -> &Grid {
        let key = (radius * 20.0).round() as u32;
        let (shapes, bounds) = (&self.shapes, self.bounds);
        self.grids
            .entry(key)
            .or_insert_with(|| Grid::new(shapes, bounds, radius))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(low: [f32; 2], high: [f32; 2]) -> Vec<Vec2> {
        vec![
            low.into(),
            Vec2::new(high[0], low[1]),
            high.into(),
            Vec2::new(low[0], high[1]),
        ]
    }

    #[test]
    fn a_way_leads_around_a_wall_and_keeps_away_from_it() {
        let shapes = vec![wall([-0.5, -6.0], [0.5, 6.0])];
        let mut plane = Plane::default();
        let (from, to) = (Vec2::new(-4.0, 0.0), Vec2::new(4.0, 0.0));
        plane.renew(shapes.clone(), [from, to].into_iter());
        let (spots, lost) = plane.grid(0.4).find(from, to);
        assert!(!lost && spots.len() >= 2 && spots.len() < 8, "{spots:?}");
        assert_eq!(spots.last(), Some(&to));
        let mut own = from;
        for spot in spots {
            for step in 0..=50 {
                let point = own.lerp(spot, step as f32 / 50.0);
                assert!(away(&shapes[0], point) > 0.2, "{point}");
            }
            own = spot;
        }
    }

    #[test]
    fn a_closed_room_cannot_be_reached() {
        let shapes = vec![
            wall([3.0, -2.0], [3.5, 2.0]),
            wall([6.0, -2.0], [6.5, 2.0]),
            wall([3.0, 1.5], [6.5, 2.0]),
            wall([3.0, -2.0], [6.5, -1.5]),
        ];
        let mut plane = Plane::default();
        let (from, to) = (Vec2::ZERO, Vec2::new(4.75, 0.0));
        plane.renew(shapes, [from, to].into_iter());
        let (spots, lost) = plane.grid(0.3).find(from, to);
        let end = spots.last().copied().unwrap();
        assert!(
            lost && (end.x < 3.0 || end.x > 6.5 || end.y.abs() > 2.0),
            "{spots:?}"
        );
        let (spots, lost) = plane.grid(0.3).find(from, Vec2::new(0.0, 1.0));
        assert!(!lost && spots.len() == 1);
    }
}

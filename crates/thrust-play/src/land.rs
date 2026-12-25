use crate::part;
use thrust_core::math::Vec3;

pub const LAYERS: u8 = 5;
const LETTERS: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_";
const STEPS: f32 = 1024.0;
const MIDDLE: i32 = 1 << 17;
const FEWEST: u32 = 4;
const MOST: u32 = 192;

pub struct Land {
    pub size: f32,
    pub cells: u32,
    pub color: Vec3,
    pub steep: f32,
    pub grass: f32,
    pub heights: String,
    pub paint: String,
}
part!(Land {
    size: 96.0,
    cells: 96,
    color: Vec3::new(1.0, 1.0, 1.0),
    steep: 38.0,
    grass: 0.0,
    heights: String::new(),
    paint: String::new(),
});

#[derive(Clone, Debug, PartialEq)]
pub struct Relief {
    pub size: f32,
    pub side: usize,
    pub heights: Vec<f32>,
    pub paint: Vec<u8>,
}

fn digit(letter: u8) -> i32 {
    match letter {
        b'0'..=b'9' => i32::from(letter - b'0'),
        b'A'..=b'Z' => i32::from(letter - b'A') + 10,
        b'a'..=b'z' => i32::from(letter - b'a') + 36,
        b'-' => 62,
        _ => 63,
    }
}

impl Land {
    pub fn relief(&self) -> Relief {
        Relief::read(self.size, self.cells, &self.heights, &self.paint)
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        let side = self.cells.clamp(FEWEST, MOST) as usize + 1;
        let known = self.heights.as_bytes().as_chunks::<3>().0;
        height(self.size.max(1.0), side, x, z, |index| {
            known.get(index).map_or(0.0, read)
        })
    }
}

fn read(letters: &[u8; 3]) -> f32 {
    let [a, b, c] = letters.map(digit);
    ((a << 12 | b << 6 | c) - MIDDLE) as f32 / STEPS
}

fn height(size: f32, side: usize, x: f32, z: f32, at: impl Fn(usize) -> f32) -> f32 {
    let cells = (side - 1) as f32;
    let [x, z] = [x, z].map(|place| ((place / size + 0.5) * cells).clamp(0.0, cells));
    let [column, row] = [x, z].map(|place| (place as usize).min(side - 2));
    let (x, z) = (x - column as f32, z - row as f32);
    let corner = |right: usize, down: usize| at((row + down) * side + column + right);
    let [b, c] = [corner(1, 0), corner(0, 1)];
    if x + z <= 1.0 {
        let a = corner(0, 0);
        a + x * (b - a) + z * (c - a)
    } else {
        let d = corner(1, 1);
        d + (1.0 - x) * (c - d) + (1.0 - z) * (b - d)
    }
}

impl Relief {
    pub fn read(size: f32, cells: u32, heights: &str, paint: &str) -> Self {
        let side = cells.clamp(FEWEST, MOST) as usize + 1;
        let known = heights.as_bytes().as_chunks::<3>().0;
        let mut heights: Vec<_> = known.iter().take(side * side).map(read).collect();
        heights.resize(side * side, 0.0);
        let layers = paint.bytes().take(side * side);
        let mut paint: Vec<_> = layers
            .map(|letter| letter.saturating_sub(b'0').min(LAYERS - 1))
            .collect();
        paint.resize(side * side, 0);
        Self {
            size: size.max(1.0),
            side,
            heights,
            paint,
        }
    }

    pub fn write_heights(&self) -> String {
        let mut text = String::with_capacity(self.heights.len() * 3);
        for height in &self.heights {
            let number = ((height * STEPS).round() as i32).clamp(-MIDDLE, MIDDLE - 1) + MIDDLE;
            for shift in [12, 6, 0] {
                text.push(char::from(LETTERS[(number >> shift & 63) as usize]));
            }
        }
        text
    }

    pub fn write_paint(&self) -> String {
        self.paint.iter().map(|layer| char::from(b'0' + layer)).collect()
    }

    pub fn cell(&self) -> f32 {
        self.size / (self.side - 1) as f32
    }

    pub fn point(&self, column: usize, row: usize) -> Vec3 {
        let half = self.size * 0.5;
        let height = self.heights[row * self.side + column];
        Vec3::new(
            column as f32 * self.cell() - half,
            height,
            row as f32 * self.cell() - half,
        )
    }

    pub fn normal(&self, column: usize, row: usize) -> Vec3 {
        let last = self.side - 1;
        let [left, right] = [column.saturating_sub(1), (column + 1).min(last)];
        let [up, down] = [row.saturating_sub(1), (row + 1).min(last)];
        let across = self.point(right, row) - self.point(left, row);
        let along = self.point(column, down) - self.point(column, up);
        along.cross(across).normalize_or(Vec3::Y)
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        height(self.size, self.side, x, z, |index| self.heights[index])
    }

    pub fn surface(&self) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let side = self.side;
        let points = (0..side * side).map(|index| self.point(index % side, index / side));
        let cells = (0..(side - 1) * (side - 1)).flat_map(|cell| {
            let first = (cell / (side - 1) * side + cell % (side - 1)) as u32;
            let below = first + side as u32;
            [[first, below, first + 1], [first + 1, below, below + 1]]
        });
        (points.collect(), cells.collect())
    }

    pub fn hit(&self, from: Vec3, way: Vec3) -> Option<f32> {
        let half = self.size * 0.5;
        let (mut near, mut far) = (0.0f32, 4000.0f32);
        for (from, way) in [(from.x, way.x), (from.z, way.z)] {
            if way.abs() < 1e-9 {
                if from.abs() > half {
                    return None;
                }
                continue;
            }
            let (a, b) = ((-half - from) / way, (half - from) / way);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        let over = |at: f32| {
            let point = from + way * at;
            point.y - self.height(point.x, point.z)
        };
        if near > far || over(near) < 0.0 {
            return None;
        }
        let step = self.cell() * 0.5 / way.length().max(1e-6);
        let mut before = near;
        while before < far {
            let next = (before + step).min(far);
            if over(next) <= 0.0 {
                let (mut above, mut under) = (before, next);
                for _ in 0..16 {
                    let middle = (above + under) * 0.5;
                    if over(middle) > 0.0 {
                        above = middle;
                    } else {
                        under = middle;
                    }
                }
                return Some(under);
            }
            before = next;
            if next >= far {
                break;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hill() -> Relief {
        let mut relief = Relief::read(16.0, 16, "", "");
        for index in 0..relief.heights.len() {
            let point = relief.point(index % 17, index / 17);
            relief.heights[index] = (4.0 - point.length() * 0.5).max(0.0);
            relief.paint[index] = (index % 5) as u8;
        }
        relief
    }

    #[test]
    fn a_relief_survives_being_written() {
        let hill = hill();
        let land = Land {
            size: 16.0,
            cells: 16,
            heights: hill.write_heights(),
            paint: hill.write_paint(),
            ..Land::default()
        };
        let read = land.relief();
        assert_eq!(read.paint, hill.paint);
        let near = read
            .heights
            .iter()
            .zip(&hill.heights)
            .all(|(a, b)| (a - b).abs() < 0.001);
        assert!(near);
        for (x, z) in [(0.0, 0.0), (1.3, -2.7), (7.9, 7.9), (-20.0, 3.0)] {
            assert!((land.height(x, z) - hill.height(x, z)).abs() < 0.001);
        }
    }

    #[test]
    fn rays_meet_the_ground_from_above() {
        let hill = hill();
        let from = Vec3::new(1.3, 50.0, -2.7);
        let down = hill.hit(from, Vec3::NEG_Y).unwrap();
        assert!((50.0 - down - hill.height(1.3, -2.7)).abs() < 0.001);
        assert!(hill.hit(from, Vec3::Y).is_none());
        assert!(hill.hit(Vec3::new(9.0, 5.0, 0.0), Vec3::NEG_Y).is_none());
        let (points, triangles) = hill.surface();
        let [a, b, c] = triangles[40].map(|corner| points[corner as usize]);
        assert!((b - a).cross(c - a).y > 0.0 && hill.normal(8, 8).y > 0.9);
    }
}

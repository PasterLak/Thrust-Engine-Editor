use crate::{part, resource};
use thrust_core::math::{Vec2, Vec3};
use thrust_reflect::reflect;

pub const EMPTY_CELL: char = '.';
const CELLS: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

pub struct Space {
    pub flat: bool,
    pub back: Vec3,
    pub crisp: bool,
}
resource!(Space {
    flat: false,
    back: Vec3::new(0.48, 0.74, 0.94),
    crisp: false
});

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Figure {
    Square,
    Circle,
    Triangle,
    Rounded,
}
reflect!(
    enum Figure {
        Square,
        Circle,
        Triangle,
        Rounded,
    }
);

pub struct Sprite {
    pub figure: Figure,
    pub picture: String,
    pub color: Vec3,
    pub opacity: f32,
    pub columns: u32,
    pub rows: u32,
    pub frame: u32,
    pub frames: u32,
    pub pace: f32,
    pub mirror: bool,
    pub layer: i32,
    pub on_screen: bool,
    pub hidden: bool,
}
part!(Sprite {
    figure: Figure::Square,
    picture: String::new(),
    color: Vec3::new(1.0, 1.0, 1.0),
    opacity: 1.0,
    columns: 1,
    rows: 1,
    frame: 0,
    frames: 1,
    pace: 8.0,
    mirror: false,
    layer: 0,
    on_screen: false,
    hidden: false,
});

impl Sprite {
    pub fn cell(&self, time: f32) -> [u32; 2] {
        let (columns, rows) = (self.columns.max(1), self.rows.max(1));
        let passed = (time * self.pace.max(0.0)) as u32 % self.frames.max(1);
        let cell = (self.frame + passed) % (columns * rows);
        [cell % columns, cell / columns]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}
reflect!(
    enum Align {
        Left,
        Center,
        Right,
    }
);

pub struct Text {
    pub words: String,
    pub size: f32,
    pub color: Vec3,
    pub align: Align,
    pub layer: i32,
    pub on_screen: bool,
    pub hidden: bool,
}
part!(Text {
    words: String::new(),
    size: 0.6,
    color: Vec3::new(1.0, 1.0, 1.0),
    align: Align::Center,
    layer: 10,
    on_screen: false,
    hidden: false,
});

pub struct Tiles {
    pub picture: String,
    pub columns: u32,
    pub rows: u32,
    pub color: Vec3,
    pub map: String,
    pub layer: i32,
}
part!(Tiles {
    picture: String::new(),
    columns: 1,
    rows: 1,
    color: Vec3::new(1.0, 1.0, 1.0),
    map: String::new(),
    layer: -1,
});

impl Tiles {
    pub fn letter(cell: u32) -> char {
        CELLS.chars().nth(cell as usize).unwrap_or('0')
    }

    pub fn cell(letter: char) -> Option<u32> {
        CELLS
            .chars()
            .position(|known| known == letter)
            .map(|cell| cell as u32)
    }

    pub fn cells(map: &str) -> impl Iterator<Item = (Vec2, u32)> + '_ {
        map.split('\n').enumerate().flat_map(|(row, line)| {
            let found = line.chars().enumerate();
            found.filter_map(move |(column, letter)| {
                let middle = Vec2::new(column as f32 + 0.5, -(row as f32) - 0.5);
                Some((middle, Self::cell(letter)?))
            })
        })
    }

    pub fn blocks(map: &str) -> Vec<[Vec2; 2]> {
        let mut done: Vec<[usize; 4]> = Vec::new();
        for (row, line) in map.split('\n').enumerate() {
            let mut start = None;
            let ends = line
                .chars()
                .map(|letter| Self::cell(letter).is_some())
                .chain([false]);
            for (column, solid) in ends.enumerate() {
                match (start, solid) {
                    (None, true) => start = Some(column),
                    (Some(from), false) => {
                        let above = done
                            .iter_mut()
                            .find(|run| run[..2] == [from, column] && run[3] == row);
                        match above {
                            Some(run) => run[3] = row + 1,
                            None => done.push([from, column, row, row + 1]),
                        }
                        start = None;
                    }
                    _ => {}
                }
            }
        }
        let corner = |column: usize, row: usize| Vec2::new(column as f32, -(row as f32));
        done.into_iter()
            .map(|[left, right, top, bottom]| [corner(left, bottom), corner(right, top)])
            .collect()
    }
}

pub struct Press {
    pub scene: String,
    pub message: String,
    pub grow: f32,
    pub over: bool,
    pub down: bool,
    pub clicked: bool,
}
part!(Press {
    scene: String::new(),
    message: String::new(),
    grow: 0.08,
    over: false,
    down: false,
    clicked: false,
});

impl Press {
    pub fn feel(&mut self, pressed: bool, held: bool) {
        let down = self.down || (pressed && self.over);
        self.clicked = down && !held && self.over;
        self.down = down && held;
    }

    pub fn size(&self) -> f32 {
        match (self.over, self.down) {
            (_, true) => 1.0 - self.grow * 0.5,
            (true, false) => 1.0 + self.grow,
            _ => 1.0,
        }
    }
}

pub struct Sparks {
    pub rate: f32,
    pub life: f32,
    pub speed: f32,
    pub direction: f32,
    pub spread: f32,
    pub pull: f32,
    pub area: Vec2,
    pub figure: Figure,
    pub size: f32,
    pub last_size: f32,
    pub color: Vec3,
    pub last_color: Vec3,
    pub opacity: f32,
    pub last_opacity: f32,
    pub layer: i32,
    pub burst: u32,
    pub burst_at: f32,
}
part!(Sparks {
    rate: 30.0,
    life: 1.0,
    speed: 3.0,
    direction: 90.0,
    spread: 40.0,
    pull: 0.0,
    area: Vec2::ZERO,
    figure: Figure::Circle,
    size: 0.25,
    last_size: 0.0,
    color: Vec3::new(1.0, 0.85, 0.3),
    last_color: Vec3::new(1.0, 0.3, 0.1),
    opacity: 1.0,
    last_opacity: 0.0,
    layer: 5,
    burst: 0,
    burst_at: 0.0,
});

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub at: Vec2,
    pub age: f32,
}

fn chance(seed: u32) -> [f32; 4] {
    let mut mixed = seed.wrapping_mul(0x9E37_79B9) ^ 0x5BD1_E995;
    [0; 4].map(|_: u32| {
        mixed = (mixed ^ mixed >> 15).wrapping_mul(0x2C1B_3C6D);
        mixed = (mixed ^ mixed >> 12).wrapping_mul(0x297A_2D39);
        mixed ^= mixed >> 15;
        (mixed >> 8) as f32 / (1u32 << 24) as f32
    })
}

impl Sparks {
    pub const MOST: u32 = 2000;

    fn spark(&self, seed: u32, passed: f32, spread: f32) -> Spark {
        let [side, fast, x, y] = chance(seed);
        let angle = (self.direction + (side - 0.5) * spread).to_radians();
        let speed = self.speed * (0.6 + 0.8 * fast);
        let from = (Vec2::new(x, y) - 0.5) * self.area;
        let way = Vec2::from_angle(angle) * speed * passed;
        Spark {
            at: from + way + Vec2::NEG_Y * self.pull * passed * passed * 0.5,
            age: passed / self.life,
        }
    }

    pub fn alive(&self, time: f32) -> impl Iterator<Item = Spark> + '_ {
        let life = if self.life > 0.0 { self.life } else { 0.0 };
        let rate = self.rate.clamp(0.0, 1e4);
        let newest = (f64::from(time) * f64::from(rate)) as u32;
        let count = if life > 0.0 {
            (life * rate).ceil().min(Self::MOST as f32) as u32
        } else {
            0
        };
        let first = newest.saturating_sub(count);
        let steady = (first..=newest)
            .filter(move |_| rate > 0.0 && life > 0.0)
            .map(move |number| {
                let passed = (f64::from(time) - f64::from(number) / f64::from(rate)) as f32;
                (number, passed, self.spread)
            });
        let since = time - self.burst_at;
        let burst = (0..self.burst.min(Self::MOST))
            .map(move |number| (number ^ self.burst_at.to_bits() | 1 << 31, since, 360.0));
        let sparks = steady.chain(burst.filter(move |_| life > 0.0));
        sparks
            .filter(move |(_, passed, _)| (0.0..life).contains(passed))
            .map(|(seed, passed, spread)| self.spark(seed, passed, spread))
    }
}

pub const SCREEN: f32 = 10.0;
const USUAL: f32 = 16.0 / 9.0;

pub fn anchored(x: f32, half: f32) -> f32 {
    let usual = SCREEN * 0.5 * USUAL;
    if x.abs() < usual / 3.0 {
        x
    } else {
        x + (half - usual) * x.signum()
    }
}

pub struct Speech {
    pub text: String,
    pub until: f32,
}
part!(Speech {
    text: String::new(),
    until: 0.0
});

pub struct Radio {
    pub heard: Vec<String>,
    pub said: Vec<String>,
    pub luck: u32,
}
resource!(Radio {
    heard: Vec::new(),
    said: Vec::new(),
    luck: 0x02F6_E2B1
});

impl Radio {
    pub fn send(&mut self, message: &str) {
        self.said.push(message.to_owned());
    }

    pub fn heard(&self, message: &str) -> bool {
        self.heard.iter().any(|heard| heard == message)
    }

    pub fn turn(&mut self) {
        self.heard = std::mem::take(&mut self.said);
    }

    pub fn luck(&mut self) -> f32 {
        self.luck ^= self.luck << 13;
        self.luck ^= self.luck >> 17;
        self.luck ^= self.luck << 5;
        (self.luck >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_becomes_few_solid_blocks() {
        let map = "..00\n1111\n1111\n0..0";
        assert_eq!(Tiles::cells(map).count(), 12);
        let blocks = Tiles::blocks(map);
        assert_eq!(blocks.len(), 4);
        assert!(blocks.contains(&[Vec2::new(0.0, -3.0), Vec2::new(4.0, -1.0)]));
        let area = blocks
            .iter()
            .map(|[low, high]| (high.x - low.x) * (high.y - low.y));
        assert_eq!(area.sum::<f32>(), 12.0);
    }

    #[test]
    fn frames_run_and_start_again() {
        let sprite = Sprite {
            columns: 4,
            rows: 2,
            frame: 3,
            frames: 3,
            pace: 10.0,
            ..Sprite::default()
        };
        assert_eq!(
            [0.0, 0.11, 0.21, 0.31].map(|time| sprite.cell(time)),
            [[3, 0], [0, 1], [1, 1], [3, 0]]
        );
    }

    #[test]
    fn a_click_needs_a_press_and_a_release_on_the_button() {
        let mut press = Press {
            over: true,
            ..Press::default()
        };
        press.feel(true, true);
        assert!(press.down && !press.clicked);
        press.feel(false, false);
        assert!(press.clicked && !press.down);
        press.feel(false, false);
        assert!(!press.clicked);
        press.feel(true, false);
        assert!(press.clicked);
        press.feel(true, true);
        press.over = false;
        press.feel(false, false);
        assert!(!press.clicked && !press.down);
    }

    #[test]
    fn things_on_the_screen_keep_to_their_edge() {
        let wide = SCREEN * 0.5 * USUAL;
        assert_eq!(anchored(-8.0, wide), -8.0);
        assert!((anchored(-8.0, 5.0) + 5.0 - (wide - 8.0)).abs() < 1e-5);
        assert!((anchored(8.0, 12.0) - 12.0 + (wide - 8.0)).abs() < 1e-5);
        assert_eq!(anchored(1.0, 3.0), 1.0);
    }

    #[test]
    fn sparks_depend_on_time_alone() {
        let sparks = Sparks {
            burst: 12,
            burst_at: 5.0,
            ..Sparks::default()
        };
        let at = |time: f32| sparks.alive(time).collect::<Vec<_>>();
        assert_eq!(at(3.25), at(3.25));
        assert!((29..=31).contains(&at(3.25).len()));
        assert!((41..=43).contains(&at(5.5).len()));
        assert!(at(7.0).iter().all(|spark| (0.0..1.0).contains(&spark.age)));
        let still = Sparks {
            life: 0.0,
            ..Sparks::default()
        };
        assert_eq!(still.alive(2.0).count(), 0);
    }
}

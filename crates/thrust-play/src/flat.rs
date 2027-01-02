use crate::{part, resource};
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::Entity;
use thrust_reflect::reflect;

pub const EMPTY_CELL: char = '.';
const CELLS: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const FAR: u32 = 0x4E00;
pub const MOST_TILES: u32 = 4096;

pub struct Space {
    pub flat: bool,
    pub back: Vec3,
    pub crisp: bool,
    pub light: f32,
    pub by_height: bool,
    pub shadows: bool,
}
resource!(Space {
    flat: false,
    back: Vec3::new(0.48, 0.74, 0.94),
    crisp: false,
    light: 1.0,
    by_height: false,
    shadows: false,
});

pub struct Backdrop {
    pub across: bool,
    pub upward: bool,
    pub depth: f32,
    pub drift: Vec2,
}
part!(Backdrop {
    across: true,
    upward: false,
    depth: 0.5,
    drift: Vec2::ZERO,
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

#[derive(Clone)]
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
    pub border: f32,
    pub corner: f32,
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
    border: 0.0,
    corner: 0.0,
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

impl Align {
    pub fn way(self) -> f32 {
        self as u32 as f32 - 1.0
    }
}

pub struct Text {
    pub words: String,
    pub size: f32,
    pub color: Vec3,
    pub align: Align,
    pub line: f32,
    pub reveal: f32,
    pub layer: i32,
    pub on_screen: bool,
    pub hidden: bool,
}
part!(Text {
    words: String::new(),
    size: 0.6,
    color: Vec3::new(1.0, 1.0, 1.0),
    align: Align::Center,
    line: 0.0,
    reveal: 1.0,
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
    pub kinds: String,
    pub moving: String,
    pub speed: f32,
    pub opacity: f32,
    pub layer: i32,
    pub hidden: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TileKind {
    Solid,
    Rising,
    Falling,
    OneWay,
    Air,
}

impl TileKind {
    pub const ALL: [(Self, char); 5] = [
        (Self::Solid, '#'),
        (Self::Rising, '/'),
        (Self::Falling, '\\'),
        (Self::OneWay, '-'),
        (Self::Air, '.'),
    ];

    pub fn of(kinds: &str, cell: u32) -> Self {
        let letter = kinds.chars().nth(cell as usize);
        let found = Self::ALL.iter().find(|(_, own)| Some(*own) == letter);
        found.map_or(Self::Solid, |(kind, _)| *kind)
    }

    pub fn letter(self) -> char {
        let found = Self::ALL.iter().find(|(kind, _)| *kind == self);
        found.map_or('#', |(_, letter)| *letter)
    }

    pub fn write(self, kinds: &str, cell: u32) -> String {
        let mut letters: Vec<char> = kinds.chars().collect();
        let place = cell as usize;
        letters.resize(letters.len().max(place + 1), '#');
        letters[place] = self.letter();
        let all: String = letters.into_iter().collect();
        all.trim_end_matches('#').to_owned()
    }
}

part!(Tiles {
    picture: String::new(),
    columns: 1,
    rows: 1,
    color: Vec3::new(1.0, 1.0, 1.0),
    map: String::new(),
    kinds: String::new(),
    moving: String::new(),
    speed: 6.0,
    opacity: 1.0,
    layer: -1,
    hidden: false,
});

impl Tiles {
    pub fn letter(cell: u32) -> char {
        let short = CELLS.chars().nth(cell as usize);
        let long = || char::from_u32(FAR + cell.min(MOST_TILES - 1) - CELLS.len() as u32);
        short.or_else(long).unwrap_or('0')
    }

    pub fn cell(letter: char) -> Option<u32> {
        let code = letter as u32;
        match letter {
            '0'..='9' => Some(code - '0' as u32),
            'a'..='z' => Some(code - 'a' as u32 + 10),
            'A'..='Z' => Some(code - 'A' as u32 + 36),
            _ => {
                let cell = code.checked_sub(FAR)? + CELLS.len() as u32;
                (cell < MOST_TILES).then_some(cell)
            }
        }
    }

    pub fn frames(moving: &str, cell: u32) -> u32 {
        let letter = moving.chars().nth(cell as usize);
        letter.and_then(|letter| letter.to_digit(36)).unwrap_or(1).max(1)
    }

    pub fn animate(moving: &str, cell: u32, frames: u32) -> String {
        let mut letters: Vec<char> = moving.chars().collect();
        let place = cell as usize;
        letters.resize(letters.len().max(place + 1), '1');
        letters[place] = char::from_digit(frames.clamp(1, 35), 36).unwrap_or('1');
        let all: String = letters.into_iter().collect();
        all.trim_end_matches('1').to_owned()
    }

    pub fn shown(moving: &str, cell: u32, time: f32, speed: f32) -> u32 {
        let frames = Self::frames(moving, cell);
        if frames == 1 {
            return cell;
        }
        cell + (time * speed.max(0.0)) as u32 % frames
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

    pub fn cells_within(map: &str, low: Vec2, high: Vec2) -> impl Iterator<Item = (Vec2, u32)> + '_ {
        let side = |side: f32| side.max(0.0) as usize;
        let rows = side(-high.y)..side(-low.y + 1.0);
        let columns = side(low.x)..side(high.x + 1.0);
        let lines = map.split('\n').enumerate().skip(rows.start).take(rows.len());
        lines.flat_map(move |(row, line)| {
            let found = line.chars().enumerate();
            let found = found.skip(columns.start).take(columns.len());
            found.filter_map(move |(column, letter)| {
                let middle = Vec2::new(column as f32 + 0.5, -(row as f32) - 0.5);
                Some((middle, Self::cell(letter)?))
            })
        })
    }

    pub fn size(map: &str) -> Vec2 {
        let wide = map.split('\n').map(|line| line.chars().count()).max();
        Vec2::new(wide.unwrap_or(0) as f32, map.split('\n').count() as f32)
    }

    pub fn holds(map: &str, at: Vec2) -> bool {
        at.x >= 0.0 && at.y <= 0.0 && {
            let line = map.split('\n').nth(-at.y as usize);
            let letter = line.and_then(|line| line.chars().nth(at.x as usize));
            letter.is_some_and(|letter| Self::cell(letter).is_some())
        }
    }

    pub fn blocks(map: &str) -> Vec<[Vec2; 2]> {
        Self::blocks_of(map, |_| true)
    }

    pub fn slopes(map: &str, kinds: &str) -> Vec<[Vec2; 4]> {
        let rows: Vec<Vec<char>> = map.split('\n').map(|line| line.chars().collect()).collect();
        let kind = |column: Option<usize>, row: Option<usize>| {
            let letter = rows.get(row?)?.get(column?)?;
            let kind = TileKind::of(kinds, Self::cell(*letter)?);
            matches!(kind, TileKind::Rising | TileKind::Falling).then_some(kind)
        };
        let mut found = Vec::new();
        for (row, line) in rows.iter().enumerate() {
            for column in 0..line.len() {
                let Some(own) = kind(Some(column), Some(row)) else {
                    continue;
                };
                let rises = own == TileKind::Rising;
                let next = |step: usize| {
                    let row = if rises {
                        row.checked_sub(step)
                    } else {
                        Some(row + step)
                    };
                    kind(Some(column + step), row) == Some(own)
                };
                let before = if rises { Some(row + 1) } else { row.checked_sub(1) };
                if kind(column.checked_sub(1), before) == Some(own) {
                    continue;
                }
                let long = (1..).take_while(|step| next(*step)).count() as f32 + 1.0;
                let (left, top) = (column as f32, -(row as f32));
                let from = Vec2::new(left, if rises { top - 1.0 } else { top });
                let to = from + Vec2::new(long, if rises { long } else { -long });
                found.push(if rises {
                    [from, to, to - Vec2::Y, from + Vec2::X]
                } else {
                    [from, to, to - Vec2::X, from - Vec2::Y]
                });
            }
        }
        found
    }

    pub fn blocks_of(map: &str, holds: impl Fn(u32) -> bool) -> Vec<[Vec2; 2]> {
        let mut done: Vec<[usize; 4]> = Vec::new();
        let mut last = std::collections::HashMap::new();
        for (row, line) in map.split('\n').enumerate() {
            let mut start = None;
            let ends = line
                .chars()
                .map(|letter| Self::cell(letter).is_some_and(&holds))
                .chain([false]);
            for (column, solid) in ends.enumerate() {
                match (start, solid) {
                    (None, true) => start = Some(column),
                    (Some(from), false) => {
                        let above = last.get(&[from, column]).copied();
                        match above.filter(|index: &usize| done[*index][3] == row) {
                            Some(index) => done[index][3] = row + 1,
                            None => {
                                last.insert([from, column], done.len());
                                done.push([from, column, row, row + 1]);
                            }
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

pub fn half_screen(wide: f32, high: f32) -> Vec2 {
    let short = wide.min(high).max(1.0);
    Vec2::new(wide.max(1.0), high.max(1.0)) / short * SCREEN * 0.5
}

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

const FOLD: char = '\u{1f}';
const EMPTY: &str = "{}";

pub struct Radio {
    pub heard: Vec<String>,
    pub said: Vec<String>,
    pub letters: Vec<String>,
    pub posted: Vec<String>,
    pub luck: u32,
    pub made: Vec<Entity>,
    pub copied: Vec<Entity>,
}
resource!(Radio {
    heard: Vec::new(),
    said: Vec::new(),
    letters: Vec::new(),
    posted: Vec::new(),
    luck: 0x02F6_E2B1,
    made: Vec::new(),
    copied: Vec::new()
});

pub fn is_same_message(one: &str, other: &str) -> bool {
    one == other || message_letters(one).eq(message_letters(other))
}

pub fn message_letters(text: &str) -> impl Iterator<Item = char> {
    let small = text.chars().flat_map(char::to_lowercase);
    small.map(|letter| if letter == ' ' { '_' } else { letter })
}

impl Radio {
    pub fn send(&mut self, message: &str) {
        self.said.push(message.to_owned());
    }

    pub fn post(&mut self, message: &str, data: &str, to: Option<thrust_ecs::Entity>) {
        if to.is_none() {
            self.send(message);
        }
        let to = to.map_or(0, thrust_ecs::Entity::to_bits);
        self.posted.push(format!("{to}{FOLD}{message}{FOLD}{data}"));
    }

    pub fn sent(&self) -> Vec<(String, Option<String>)> {
        let open = self.posted.iter().filter_map(|letter| {
            let mut parts = letter.splitn(3, FOLD);
            (parts.next()? == "0").then_some((parts.next()?, parts.next()?))
        });
        let mut open = open.peekable();
        let all = self.said.iter().map(|message| {
            let data = open.next_if(|(own, _)| own == message);
            (message.clone(), data.map(|(_, data)| data.to_owned()))
        });
        all.collect()
    }

    fn opened(&self) -> impl Iterator<Item = (u64, &str, &str)> {
        self.letters.iter().filter_map(|letter| {
            let mut parts = letter.splitn(3, FOLD);
            let to = parts.next()?.parse().ok()?;
            Some((to, parts.next()?, parts.next()?))
        })
    }

    pub fn letters(&self, to: thrust_ecs::Entity, message: &str) -> Vec<String> {
        let same = |own: &str| is_same_message(own, message);
        let mine = |own: &(u64, &str, &str)| (own.0 == 0 || own.0 == to.to_bits()) && same(own.1);
        let mut all: Vec<_> = self.opened().filter(mine).map(|own| own.2.to_owned()).collect();
        let open = self.opened().filter(|own| own.0 == 0 && same(own.1)).count();
        if self.heard.iter().filter(|heard| same(heard)).count() > open {
            all.push(EMPTY.to_owned());
        }
        all
    }

    pub fn told(&self, to: thrust_ecs::Entity) -> impl Iterator<Item = &str> {
        let own = move |own: &(u64, &str, &str)| own.0 == to.to_bits();
        self.opened().filter(own).map(|own| own.1)
    }

    pub fn heard(&self, message: &str) -> bool {
        self.heard.iter().any(|heard| is_same_message(heard, message))
    }

    pub fn turn(&mut self) {
        self.heard = std::mem::take(&mut self.said);
        self.letters = std::mem::take(&mut self.posted);
        self.copied = std::mem::take(&mut self.made);
    }

    pub fn copy(&mut self, twin: Entity) {
        self.made.push(twin);
    }

    pub fn is_copied(&self, entity: Entity) -> bool {
        self.copied.contains(&entity)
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

    #[test]
    fn kinds_of_tiles_are_kept_in_a_short_word() {
        let kinds = TileKind::Rising.write("", 2);
        assert_eq!(kinds, "##/");
        assert_eq!(TileKind::of(&kinds, 2), TileKind::Rising);
        assert_eq!(TileKind::of(&kinds, 9), TileKind::Solid);
        assert_eq!(TileKind::Solid.write(&kinds, 2), "");
    }

    #[test]
    fn large_sheets_have_a_letter_for_every_tile() {
        for cell in [0, 9, 10, 35, 36, 61, 62, 63, 500, MOST_TILES - 1] {
            assert_eq!(Tiles::cell(Tiles::letter(cell)), Some(cell));
        }
        assert_eq!(Tiles::cell('.'), None);
        assert_eq!(Tiles::cell('\u{9fff}'), None);
    }

    #[test]
    fn a_moving_tile_runs_through_its_pictures() {
        let moving = Tiles::animate("", 3, 4);
        assert_eq!(moving, "1114");
        let at = |time| Tiles::shown(&moving, 3, time, 2.0);
        assert_eq!([at(0.0), at(0.6), at(1.6), at(2.1)], [3, 4, 6, 3]);
        assert_eq!(Tiles::shown(&moving, 2, 9.0, 2.0), 2);
        assert_eq!(Tiles::animate(&moving, 3, 1), "");
    }

    #[test]
    fn only_the_seen_part_of_a_map_is_walked() {
        let map = "0123\n4567\n89";
        let seen = |low: [f32; 2], high: [f32; 2]| -> Vec<u32> {
            let cells = Tiles::cells_within(map, low.into(), high.into());
            cells.map(|(_, cell)| cell).collect()
        };
        assert_eq!(seen([1.2, -1.8], [2.8, -0.2]), [1, 2, 5, 6]);
        assert_eq!(seen([-9.0, -9.0], [9.0, 9.0]).len(), 10);
        assert!(seen([5.0, -9.0], [9.0, 9.0]).is_empty() && seen([0.0, 1.0], [9.0, 9.0]).is_empty());
        assert_eq!(Tiles::size(map), Vec2::new(4.0, 3.0));
        assert!(Tiles::holds(map, Vec2::new(1.5, -2.5)) && !Tiles::holds(map, Vec2::new(2.5, -2.5)));
        assert!(!Tiles::holds(map, Vec2::new(-0.5, -0.5)));
    }

    #[test]
    fn a_diagonal_row_of_tiles_is_one_slope() {
        let up = Tiles::slopes("..1\n.10\n100", "#/");
        assert_eq!(up.len(), 1);
        assert_eq!(up[0][..2], [Vec2::new(0.0, -3.0), Vec2::new(3.0, 0.0)]);
        let down = Tiles::slopes("1..\n01.", "#\\");
        assert_eq!(down.len(), 1);
        assert_eq!(down[0][..2], [Vec2::ZERO, Vec2::new(2.0, -2.0)]);
        assert_eq!(Tiles::slopes("1.1", "#/").len(), 2);
    }
}

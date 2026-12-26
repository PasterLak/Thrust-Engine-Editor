use thrust_play::Tiles;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bricks {
    middle: usize,
    columns: usize,
}

fn cell(lines: &[Vec<char>], [column, row]: [i32; 2]) -> Option<char> {
    let line = lines.get(usize::try_from(row).ok()?)?;
    line.get(usize::try_from(column).ok()?).copied()
}

fn side(before: bool, after: bool) -> i32 {
    match (before, after) {
        (false, true) => -1,
        (true, false) => 1,
        _ => 0,
    }
}

impl Bricks {
    pub fn around(letter: char, [columns, rows]: [usize; 2]) -> Option<Self> {
        let middle = Tiles::cell(letter)? as usize;
        let place = [middle % columns, middle / columns];
        let fits = place[0] >= 1 && place[0] + 1 < columns && place[1] >= 1 && place[1] + 1 < rows;
        let last = Tiles::letter((middle + columns + 1) as u32);
        let known = Tiles::cell(last) == Some((middle + columns + 1) as u32);
        (fits && known).then_some(Self { middle, columns })
    }

    fn letter(self, [across, down]: [i32; 2]) -> char {
        let index = self.middle as i32 + down * self.columns as i32 + across;
        Tiles::letter(index as u32)
    }

    pub fn holds(self, letter: char) -> bool {
        (-1..=1).any(|down| (-1..=1).any(|across| self.letter([across, down]) == letter))
    }

    pub fn tidy(self, map: &str, [one, other]: [[i32; 2]; 2]) -> String {
        let near = |axis: usize| one[axis].min(other[axis]) - 1..=one[axis].max(other[axis]) + 1;
        let mut lines: Vec<Vec<char>> = map.split('\n').map(|line| line.chars().collect()).collect();
        let old = lines.clone();
        let own = |place: [i32; 2]| cell(&old, place).is_some_and(|letter| self.holds(letter));
        for y in near(1) {
            for x in near(0) {
                if !own([x, y]) {
                    continue;
                }
                let across = side(own([x - 1, y]), own([x + 1, y]));
                let down = side(own([x, y - 1]), own([x, y + 1]));
                lines[y as usize][x as usize] = self.letter([across, down]);
            }
        }
        let lines = lines.iter().map(|line| line.iter().collect::<String>());
        lines.collect::<Vec<_>>().join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiling::cover;

    fn painted(bricks: Bricks, map: &str, cell: [i32; 2], letter: char) -> String {
        let (map, [left, up]) = cover(map, cell, cell, letter);
        let cell = [cell[0] + left, cell[1] + up];
        bricks.tidy(&map, [cell, cell])
    }

    #[test]
    fn edges_and_corners_find_their_tiles() {
        assert_eq!(Bricks::around('0', [4, 3]), None);
        assert_eq!(Bricks::around('6', [4, 2]), None);
        let bricks = Bricks::around('5', [4, 3]).unwrap();
        let mut map = String::new();
        for row in 0..3 {
            for column in 0..3 {
                map = painted(bricks, &map, [column, row], '5');
            }
        }
        assert_eq!(map, "012\n456\n89a");
        assert_eq!(painted(bricks, &map, [1, 0], '.'), "1.1\n416\n89a");
        assert_eq!(painted(bricks, "3", [1, 0], '5'), "35");
        assert_eq!(painted(bricks, "", [-1, -1], '5'), "5");
    }
}

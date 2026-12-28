use crate::Tiles;
use thrust_core::{Error, QuickMap, Result};
use thrust_patterns::{Limits, Options, Pattern, Sheet};

const MOST_SIDE: usize = 512;
const FINE_WORK: u64 = 1 << 25;

pub fn grown(sample: &str, width: usize, height: usize, seed: u64) -> Result<String> {
    let lines: Vec<Vec<char>> = sample.split('\n').map(|line| line.chars().collect()).collect();
    let wide = lines.iter().map(Vec::len).max().unwrap_or(0);
    if width > MOST_SIDE || height > MOST_SIDE {
        return Err(Error::new(
            "maps.size",
            format!("a map has at most {MOST_SIDE} cells on a side"),
        ));
    }
    let mut letters: Vec<char> = Vec::new();
    let mut known: QuickMap<char, u16> = QuickMap::default();
    let mut cells = Vec::with_capacity(wide * lines.len());
    for line in &lines {
        for place in 0..wide {
            let letter = line
                .get(place)
                .copied()
                .filter(|letter| Tiles::cell(*letter).is_some());
            let letter = letter.unwrap_or(crate::EMPTY_CELL);
            cells.push(*known.entry(letter).or_insert_with(|| {
                letters.push(letter);
                letters.len() as u16 - 1
            }));
        }
    }
    let sheet = Sheet {
        width: wide,
        height: lines.len(),
        cells: &cells,
    };
    let fine = Limits {
        work: FINE_WORK,
        ..Limits::default()
    };
    let mut last = Error::new("maps.sample", "the sample map is empty");
    for (side, limits) in [(3, fine), (2, Limits::default())] {
        let options = Options {
            side,
            ..Options::default()
        };
        let pattern = Pattern::learn(&[sheet], options, limits);
        match pattern.and_then(|pattern| pattern.grow(width, height, seed, &[])) {
            Ok(map) => {
                let row = |row: &[u16]| {
                    row.iter()
                        .map(|cell| letters[usize::from(*cell)])
                        .collect::<String>()
                };
                return Ok(map.chunks(width).map(row).collect::<Vec<_>>().join("\n"));
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_map_has_the_wanted_size_and_the_tiles_of_the_sample() {
        let sample = "00000000\n0..0...0\n0..1...0\n0..0...0\n00000000";
        let map = grown(sample, 30, 12, 5).unwrap();
        let lines: Vec<_> = map.split('\n').collect();
        assert_eq!((lines.len(), lines[0].len()), (12, 30));
        assert!(lines[0].chars().all(|letter| letter == '0'));
        assert!(map.chars().all(|letter| "01.\n".contains(letter)), "{map}");
        assert_eq!(map, grown(sample, 30, 12, 5).unwrap());
        assert!(grown("", 5, 5, 1).is_err() && grown(sample, 5000, 5, 1).is_err());
    }
}

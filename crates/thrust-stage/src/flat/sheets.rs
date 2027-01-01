use super::gpu::{Gpu, Texture};
use super::pictures::Pixels;
use thrust_core::Result;

pub const SIDE: u32 = 2048;
const FIRST: u32 = 1024;
pub const LARGEST: u32 = 512;
const EDGE: u32 = 8;

pub struct Shelves {
    side: u32,
    rows: Vec<[u32; 3]>,
    high: u32,
}

pub struct Sheet {
    pub texture: Texture,
    pub crisp: bool,
    shelves: Shelves,
    stale: bool,
}

#[derive(Default)]
pub struct Sheets {
    pub list: Vec<Sheet>,
}

fn room(side: u32) -> u32 {
    (side + EDGE * 2).next_multiple_of(EDGE)
}

impl Shelves {
    fn new(side: u32) -> Self {
        Self {
            side,
            rows: Vec::new(),
            high: 0,
        }
    }

    pub fn take(&mut self, size: [u32; 2]) -> Option<[u32; 2]> {
        let [wide, high] = size.map(room);
        let side = self.side;
        let fits = |row: &&mut [u32; 3]| row[2] + wide <= side && row[1] >= high && row[1] <= high * 3 / 2;
        if let Some(row) = self.rows.iter_mut().filter(fits).min_by_key(|row| row[1]) {
            let place = [row[2], row[0]];
            row[2] += wide;
            return Some(place.map(|side| side + EDGE));
        }
        if self.high + high > side || wide > side {
            return None;
        }
        let place = [EDGE, self.high + EDGE];
        self.rows.push([self.high, high, wide]);
        self.high += high;
        Some(place)
    }
}

pub fn framed(pixels: &Pixels) -> ([u32; 2], Vec<u8>) {
    let size = pixels.size.map(room);
    let near = |at: u32, side: u32| (at.saturating_sub(EDGE)).min(side - 1);
    let mut rgba = Vec::with_capacity((size[0] * size[1] * 4) as usize);
    for y in 0..size[1] {
        let row = near(y, pixels.size[1]) * pixels.size[0];
        for x in 0..size[0] {
            let from = ((row + near(x, pixels.size[0])) * 4) as usize;
            rgba.extend_from_slice(&pixels.rgba[from..from + 4]);
        }
    }
    (size, rgba)
}

impl Sheets {
    pub fn put(&mut self, gpu: &Gpu, pixels: &Pixels, crisp: bool) -> Result<(usize, [f32; 4])> {
        let own = self.list.iter_mut().enumerate();
        let mut own = own.filter(|(_, sheet)| sheet.crisp == crisp);
        let found = own.find_map(|(index, sheet)| Some((index, sheet.shelves.take(pixels.size)?)));
        let (index, place) = match found {
            Some(found) => found,
            None => {
                let side = if self.list.is_empty() { FIRST } else { SIDE };
                let mut shelves = Shelves::new(side);
                let place = shelves.take(pixels.size).unwrap_or([EDGE; 2]);
                self.list.push(Sheet {
                    texture: gpu.sheet(side, crisp)?,
                    crisp,
                    shelves,
                    stale: false,
                });
                (self.list.len() - 1, place)
            }
        };
        let (size, rgba) = framed(pixels);
        let sheet = &mut self.list[index];
        gpu.fill(&sheet.texture, place.map(|side| side - EDGE), size, &rgba)?;
        sheet.stale = true;
        let side = sheet.shelves.side as f32;
        let [x, y] = place.map(|at| at as f32 / side);
        let [wide, high] = pixels.size.map(|at| at as f32 / side);
        Ok((index, [x, y, x + wide, y + high]))
    }

    pub fn finish(&mut self, gpu: &Gpu) {
        for sheet in self.list.iter_mut().filter(|sheet| sheet.stale) {
            gpu.shrink(&sheet.texture);
            sheet.stale = false;
        }
    }

    pub fn clear(&mut self, gpu: &Gpu) {
        for sheet in self.list.drain(..) {
            gpu.forget(&sheet.texture);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn places_never_overlap_and_the_sheet_fills_up() {
        for (side, least) in [(FIRST, 35), (SIDE, 150)] {
            fill(side, least);
        }
    }

    fn fill(side: u32, least: usize) {
        let mut shelves = Shelves::new(side);
        let mut taken: Vec<[u32; 4]> = Vec::new();
        for number in 0u32.. {
            let size = [16 + number * 37 % 200, 16 + number * 53 % 120];
            let Some([x, y]) = shelves.take(size) else { break };
            let own = [x - EDGE, y - EDGE, x + size[0] + EDGE, y + size[1] + EDGE];
            assert!(own[2] <= side && own[3] <= side);
            let apart =
                |old: &[u32; 4]| own[0] >= old[2] || own[2] <= old[0] || own[1] >= old[3] || own[3] <= old[1];
            assert!(taken.iter().all(apart));
            taken.push(own);
        }
        assert!(taken.len() > least, "{}", taken.len());
    }

    #[test]
    fn the_edge_repeats_the_border_of_the_picture() {
        let pixels = Pixels {
            size: [2, 1],
            rgba: vec![1, 1, 1, 1, 9, 9, 9, 9],
        };
        let ([wide, high], rgba) = framed(&pixels);
        assert_eq!([wide, high], [24, 24]);
        assert!(rgba[0] == 1 && rgba[(wide as usize - 1) * 4] == 9);
        assert_eq!(rgba.len(), (wide * high * 4) as usize);
    }
}

use super::gpu::Gpu;
use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::path::Path;
use thrust_core::{Error, Result};
use thrust_play::places::Places;

pub const SIDE: usize = 1024;
const LARGEST: f32 = 160.0;

#[derive(Clone, Copy)]
pub struct Letter {
    pub place: [f32; 4],
    pub source: [f32; 4],
    pub advance: f32,
}

pub struct Letters {
    font: Option<Font>,
    known: HashMap<(char, u32), Letter>,
    next: [usize; 2],
    row: usize,
    pub full: bool,
}

fn rounded(pixels: f32) -> u32 {
    let step = if pixels <= 32.0 { 2.0 } else { 8.0 };
    ((pixels.clamp(8.0, LARGEST) / step).ceil() * step) as u32
}

pub fn font_bytes(root: &Path) -> Option<Vec<u8>> {
    let own = std::fs::read(Places::of(root).path("assets", "font.ttf")).ok();
    own.or_else(thrust_platform::system_font)
}

impl Letters {
    pub fn new(root: &Path) -> Result<Self> {
        let read = |bytes: Vec<u8>| {
            Font::from_bytes(bytes, FontSettings::default()).map_err(|error| Error::new("flat.font", error))
        };
        Ok(Self {
            font: font_bytes(root).map(read).transpose()?,
            known: HashMap::new(),
            next: [0; 2],
            row: 0,
            full: false,
        })
    }

    pub fn renew(&mut self) {
        if std::mem::take(&mut self.full) {
            self.known.clear();
            (self.next, self.row) = ([0; 2], 0);
        }
    }

    fn outlined(&self, letter: char) -> Option<Letter> {
        let metrics = self.font.as_ref()?.metrics(letter, 64.0);
        let side = if metrics.width * metrics.height > 0 {
            1.0
        } else {
            0.0
        };
        Some(Letter {
            place: [0.0, 0.0, side, side],
            source: [u32::from(letter) as f32, 0.0, 0.0, 0.0],
            advance: metrics.advance_width / 64.0,
        })
    }

    pub fn width(&self, text: &str) -> f32 {
        let Some(font) = &self.font else {
            return 0.0;
        };
        text.chars()
            .map(|letter| font.metrics(letter, 64.0).advance_width / 64.0)
            .sum()
    }

    pub fn get(&mut self, letter: char, pixels: f32, gpu: Option<&Gpu>) -> Option<Letter> {
        let Some(gpu) = gpu else {
            return self.outlined(letter);
        };
        let size = rounded(pixels);
        if let Some(known) = self.known.get(&(letter, size)) {
            return Some(*known);
        }
        let scale = size as f32;
        let (metrics, coverage) = self.font.as_ref()?.rasterize(letter, scale);
        let (wide, high) = (metrics.width, metrics.height);
        if self.next[0] + wide + 1 > SIDE {
            self.next = [0, self.next[1] + self.row + 1];
            self.row = 0;
        }
        if self.next[1] + high > SIDE {
            self.full = true;
            return None;
        }
        let [x, y] = self.next;
        if wide * high > 0 {
            gpu.put_letters([x, y, wide, high], &coverage).ok()?;
        }
        self.next[0] += wide + 1;
        self.row = self.row.max(high);
        let side = SIDE as f32;
        let found = Letter {
            place: [
                metrics.xmin as f32 / scale,
                metrics.ymin as f32 / scale,
                wide as f32 / scale,
                high as f32 / scale,
            ],
            source: [
                x as f32 / side,
                y as f32 / side,
                (x + wide) as f32 / side,
                (y + high) as f32 / side,
            ],
            advance: metrics.advance_width / scale,
        };
        self.known.insert((letter, size), found);
        Some(found)
    }
}

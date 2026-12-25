use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use thrust_core::{Error, Result};

pub const SIDE: usize = 1024;
pub const MONO: u16 = 1 << 15;

#[derive(Clone, Copy, Default)]
pub struct Glyph {
    pub place: [f32; 2],
    pub size: [f32; 2],
    pub spot: [f32; 2],
    pub advance: f32,
}

pub struct Glyphs {
    fonts: [Option<Font>; 2],
    known: HashMap<(char, u16), Glyph>,
    widths: HashMap<(char, u16), f32>,
    pub pixels: Vec<u8>,
    pen: [usize; 2],
    row: usize,
    pub changed: Option<[usize; 2]>,
    pub full: bool,
}

impl Glyphs {
    pub fn new(font: &[u8], mono: Option<&[u8]>) -> Result<Self> {
        let read = |bytes| Font::from_bytes(bytes, FontSettings::default());
        let font = read(font).map_err(Error::wrap("ui.font", "system font"))?;
        let mono = mono.and_then(|bytes| read(bytes).ok());
        Ok(Self {
            fonts: [Some(font), mono],
            known: HashMap::new(),
            widths: HashMap::new(),
            pixels: vec![0; SIDE * SIDE],
            pen: [1, 1],
            row: 0,
            changed: None,
            full: false,
        })
    }

    pub fn renew(&mut self) {
        self.known.clear();
        self.pixels.fill(0);
        self.pen = [1, 1];
        self.row = 0;
        self.changed = Some([0, SIDE]);
        self.full = false;
    }

    fn font(fonts: &[Option<Font>; 2], letter: char, size: u16) -> Option<&Font> {
        let mono = fonts[1]
            .as_ref()
            .filter(|font| size & MONO != 0 && font.has_glyph(letter));
        mono.or(fonts[0].as_ref())
    }

    pub fn advance(&mut self, letter: char, size: u16) -> f32 {
        let fonts = &self.fonts;
        *self.widths.entry((letter, size)).or_insert_with(|| {
            let font = Self::font(fonts, letter, size);
            font.map_or(0.0, |font| {
                font.metrics(letter, f32::from(size & !MONO)).advance_width
            })
        })
    }

    pub fn get(&mut self, letter: char, size: u16) -> Glyph {
        if let Some(glyph) = self.known.get(&(letter, size)) {
            return *glyph;
        }
        let Some(font) = Self::font(&self.fonts, letter, size) else {
            return Glyph::default();
        };
        let (metrics, cover) = font.rasterize(letter, f32::from(size & !MONO));
        let (width, height) = (metrics.width, metrics.height);
        if self.pen[0] + width + 1 > SIDE {
            self.pen = [1, self.pen[1] + self.row + 1];
            self.row = 0;
        }
        if self.pen[1] + height + 1 > SIDE {
            self.full = true;
            return Glyph {
                advance: metrics.advance_width,
                ..Glyph::default()
            };
        }
        let [x, y] = self.pen;
        for (line, source) in cover.chunks_exact(width.max(1)).enumerate() {
            let start = (y + line) * SIDE + x;
            self.pixels[start..start + width].copy_from_slice(source);
        }
        let [low, high] = self.changed.unwrap_or([y, y]);
        self.changed = Some([low.min(y), high.max(y + height)]);
        self.pen[0] += width + 1;
        self.row = self.row.max(height);
        let glyph = Glyph {
            place: [metrics.xmin as f32, -(metrics.ymin as f32) - height as f32],
            size: [width as f32, height as f32],
            spot: [x as f32, y as f32],
            advance: metrics.advance_width,
        };
        self.known.insert((letter, size), glyph);
        glyph
    }
}

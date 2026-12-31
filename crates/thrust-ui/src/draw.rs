use crate::glyphs::{Glyphs, MONO};
use crate::rect::Rect;
use crate::theme::Color;
use bytemuck::{Pod, Zeroable};
use thrust_core::Result;

pub const FILL: f32 = 0.0;
pub const LETTER: f32 = 1.0;
pub const LINE: f32 = 2.0;
pub const TRIANGLE: f32 = 3.0;
pub const PICTURE: f32 = 4.0;
pub const THUMB: f32 = 5.0;
pub const BAKED: f32 = 6.0;
pub const SHEET: u32 = 2048;
pub const CELL: u32 = 128;
pub const CELLS: u32 = (SHEET / CELL) * (SHEET / CELL);

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Quad {
    pub rect: [f32; 4],
    pub extra: [f32; 4],
    pub shape: [f32; 4],
    pub clip: [f32; 4],
    pub color: Color,
}

pub struct Draw {
    pub quads: Vec<Quad>,
    pub(crate) over: Vec<Quad>,
    pub glyphs: Glyphs,
    clips: Vec<Rect>,
    pub scale: f32,
    lifted: bool,
    lent: bool,
    pub words: Option<Vec<(String, Rect, bool)>>,
}

fn ends(rect: Rect, scale: f32) -> [f32; 4] {
    [rect.x, rect.y, rect.right(), rect.bottom()].map(|value| value * scale)
}

impl Draw {
    pub fn new(font: &[u8], mono: Option<&[u8]>) -> Result<Self> {
        Ok(Self {
            quads: Vec::with_capacity(8192),
            over: Vec::with_capacity(2048),
            glyphs: Glyphs::new(font, mono)?,
            clips: Vec::new(),
            scale: 1.0,
            lifted: false,
            lent: false,
            words: None,
        })
    }

    pub fn begin(&mut self, screen: Rect, scale: f32) {
        self.quads.clear();
        self.over.clear();
        self.clips.clear();
        self.clips.push(screen);
        self.scale = scale;
        (self.lifted, self.lent) = (false, false);
        if let Some(words) = &mut self.words {
            words.clear();
        }
        if self.glyphs.full {
            self.glyphs.renew();
        }
    }

    pub fn finish(&mut self) {
        self.quads.append(&mut self.over);
    }

    pub fn lift(&mut self, lifted: bool) -> bool {
        std::mem::replace(&mut self.lifted, lifted)
    }

    pub fn clip(&self) -> Rect {
        self.clips.last().copied().unwrap_or_default()
    }

    pub fn push_clip(&mut self, rect: Rect) {
        let inner = if self.lifted {
            rect
        } else {
            self.clip().overlap(&rect)
        };
        self.clips.push(inner);
    }

    pub(crate) fn lend_clip(&mut self, area: Option<Rect>) {
        if std::mem::replace(&mut self.lent, area.is_some()) {
            self.clips.pop();
        }
        if let Some(area) = area {
            let inner = self.clip().overlap(&area);
            self.clips.push(inner);
        }
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn push(&mut self, bounds: Rect, extra: [f32; 4], shape: [f32; 4], color: Color) {
        let clip = self.clip();
        let seen = clip.overlap(&bounds);
        if seen.w <= 0.0 || seen.h <= 0.0 {
            return;
        }
        let trimmed = shape[0] == LINE || shape[0] == TRIANGLE;
        let quad = Quad {
            rect: ends(if trimmed { seen } else { bounds }, self.scale),
            extra,
            shape,
            clip: ends(clip, self.scale),
            color,
        };
        if self.lifted {
            self.over.push(quad);
        } else {
            self.quads.push(quad);
        }
    }

    pub fn fill(&mut self, rect: Rect, radius: f32, color: Color) {
        self.push(rect, [0.0; 4], [FILL, radius * self.scale, 0.0, 0.0], color);
    }

    pub fn frame(&mut self, rect: Rect, radius: f32, width: f32, color: Color) {
        let shape = [FILL, radius * self.scale, (width * self.scale).max(1.0), 0.0];
        self.push(rect, [0.0; 4], shape, color);
    }

    pub fn shadow(&mut self, rect: Rect, radius: f32, reach: f32) {
        let shape = [FILL, (radius + reach) * self.scale, 0.0, reach * self.scale];
        self.push(rect.inset(-reach, -reach), [0.0; 4], shape, [0, 0, 0, 120]);
    }

    pub fn picture(&mut self, rect: Rect) {
        self.push(rect, [0.0, 0.0, 1.0, 1.0], [PICTURE, 0.0, 0.0, 0.0], [255; 4]);
    }

    pub fn baked(&mut self, rect: Rect, radius: f32, [x, y, w, h]: [u32; 4]) {
        let [wide, high] = [crate::bake::WIDE as f32, crate::bake::HIGH as f32];
        let [x, y, w, h] = [x, y, w, h].map(|side| side as f32);
        let part = [
            (x + 0.5) / wide,
            (y + h - 0.5) / high,
            (x + w - 0.5) / wide,
            (y + 0.5) / high,
        ];
        self.push(rect, part, [BAKED, radius * self.scale, 0.0, 0.0], [255; 4]);
    }

    pub fn thumb(&mut self, rect: Rect, cell: u32) {
        self.thumb_part(rect, cell, [0.0, 0.0, 1.0, 1.0]);
    }

    pub fn thumb_part(&mut self, rect: Rect, cell: u32, part: [f32; 4]) {
        let row = SHEET / CELL;
        let share = CELL as f32 / SHEET as f32;
        let (x, y) = ((cell % row) as f32 * share, (cell / row) as f32 * share);
        let spot = [
            x + share * part[0],
            y + share * part[1],
            x + share * part[2],
            y + share * part[3],
        ];
        self.push(rect, spot, [THUMB, 0.0, 0.0, 0.0], [255; 4]);
    }

    pub fn line(&mut self, from: [f32; 2], to: [f32; 2], width: f32, color: Color) {
        let pad = width * 0.5 + 1.0;
        let (x, y) = (from[0].min(to[0]) - pad, from[1].min(to[1]) - pad);
        let bounds = Rect::new(x, y, from[0].max(to[0]) + pad - x, from[1].max(to[1]) + pad - y);
        let points = [from[0], from[1], to[0], to[1]].map(|value| value * self.scale);
        self.push(bounds, points, [LINE, width * 0.5 * self.scale, 0.0, 0.0], color);
    }

    pub fn path(&mut self, points: &[[f32; 2]], width: f32, color: Color) {
        for pair in points.windows(2) {
            self.line(pair[0], pair[1], width, color);
        }
    }

    pub fn dot(&mut self, [x, y]: [f32; 2], radius: f32, color: Color) {
        self.fill(
            Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0),
            radius,
            color,
        );
    }

    pub fn triangle(&mut self, [a, b, c]: [[f32; 2]; 3], color: Color) {
        let low = [a[0].min(b[0]).min(c[0]) - 1.0, a[1].min(b[1]).min(c[1]) - 1.0];
        let high = [a[0].max(b[0]).max(c[0]) + 1.0, a[1].max(b[1]).max(c[1]) + 1.0];
        let bounds = Rect::new(low[0], low[1], high[0] - low[0], high[1] - low[1]);
        let points = [a[0], a[1], b[0], b[1]].map(|value| value * self.scale);
        let shape = [TRIANGLE, 0.0, c[0] * self.scale, c[1] * self.scale];
        self.push(bounds, points, shape, color);
    }

    fn pixels(&self, size: f32) -> u16 {
        (size * self.scale).round().clamp(6.0, 96.0) as u16
    }

    pub fn width(&mut self, text: &str, size: f32) -> f32 {
        let pixels = self.pixels(size);
        let wide: f32 = text
            .chars()
            .map(|letter| self.glyphs.advance(letter, pixels))
            .sum();
        wide / self.scale
    }

    pub fn code_cell(&mut self, size: f32) -> f32 {
        let pixels = self.pixels(size);
        self.glyphs.advance('0', pixels | MONO) / self.scale
    }

    pub fn code(&mut self, text: &str, [x, baseline]: [f32; 2], size: f32, color: Color) {
        let cell = self.code_cell(size);
        let pixels = self.pixels(size) | MONO;
        for (index, letter) in text.chars().enumerate() {
            if letter != ' ' {
                let mut bytes = [0; 4];
                let place = [x + index as f32 * cell, baseline];
                self.letters(letter.encode_utf8(&mut bytes), place, pixels, color);
            }
        }
    }

    pub fn text(&mut self, text: &str, place: [f32; 2], size: f32, color: Color) -> f32 {
        let pixels = self.pixels(size);
        let wide = self.letters(text, place, pixels, color);
        let clip = self.clip();
        if let Some(words) = &mut self.words {
            let [x, baseline] = place;
            let seen = clip.overlap(&Rect::new(x, baseline - size * 0.8, wide, size));
            if seen.w > 0.0 && seen.h > size * 0.5 {
                words.push((text.to_owned(), seen, self.lifted));
            }
        }
        wide
    }

    fn letters(&mut self, text: &str, [x, baseline]: [f32; 2], pixels: u16, color: Color) -> f32 {
        let mut pen = (x * self.scale).round();
        let line = (baseline * self.scale).round();
        for letter in text.chars() {
            let glyph = self.glyphs.get(letter, pixels);
            if glyph.size[0] > 0.0 {
                let left = (pen + glyph.place[0]).round() / self.scale;
                let top = (line + glyph.place[1]) / self.scale;
                let bounds = Rect::new(left, top, glyph.size[0] / self.scale, glyph.size[1] / self.scale);
                let [u, v] = glyph.spot;
                let spot = [u, v, u + glyph.size[0], v + glyph.size[1]];
                self.push(bounds, spot, [LETTER, 0.0, 0.0, 0.0], color);
            }
            pen += glyph.advance;
        }
        pen / self.scale - x
    }

    pub fn cut(&mut self, text: &str, room: f32, size: f32) -> String {
        if self.width(text, size) <= room {
            return text.to_owned();
        }
        let room = room - self.width("…", size);
        let pixels = self.pixels(size);
        let mut used = 0.0;
        let mut out = String::new();
        for letter in text.chars() {
            used += self.glyphs.advance(letter, pixels) / self.scale;
            if used > room {
                break;
            }
            out.push(letter);
        }
        out.push('…');
        out
    }

    pub fn label(&mut self, rect: Rect, text: &str, size: f32, color: Color, share: f32) {
        let text = self.cut(text, rect.w, size);
        let left = rect.x + (rect.w - self.width(&text, size)).max(0.0) * share;
        let baseline = rect.y + rect.h * 0.5 + size * 0.36;
        self.text(&text, [left, baseline], size, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_lines_are_trimmed_to_the_window() {
        let Some(font) = std::iter::once(
            std::fs::read("/usr/share/fonts/liberation-sans-fonts/LiberationSans-Regular.ttf").ok(),
        )
        .chain([thrust_platform::system_font()])
        .flatten()
        .next() else {
            return;
        };
        let mut draw = Draw::new(&font, None).unwrap();
        draw.begin(Rect::new(0.0, 0.0, 800.0, 600.0), 2.0);
        draw.line([-300_000.0, 10.0], [400.0, 50_000.0], 1.0, [255; 4]);
        draw.triangle([[-9000.0, 0.0], [9000.0, 0.0], [0.0, 9000.0]], [255; 4]);
        draw.fill(Rect::new(-50.0, 0.0, 100.0, 10.0), 4.0, [255; 4]);
        let inside = |quad: &Quad| quad.rect[0] >= 0.0 && quad.rect[2] <= 1600.0 && quad.rect[3] <= 1200.0;
        assert!(draw.quads[..2].iter().all(inside));
        assert_eq!(draw.quads[0].extra[0], -600_000.0);
        assert_eq!(draw.quads[2].rect[0], -100.0);
    }
}

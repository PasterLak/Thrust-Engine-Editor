use crate::flat::{Ink, Pixels, Stroke};
use std::collections::HashMap;
use std::sync::Arc;
use thrust_core::math::{Vec2, vec2};
use thrust_scene::Canvas;

type Pages = HashMap<u32, Arc<Pixels>>;

#[derive(Default)]
pub struct Brush {
    pages: Pages,
}

fn bounds(stroke: &Stroke) -> [Vec2; 2] {
    let (sin, cos) = stroke.turn.sin_cos();
    let mut reach = vec2(
        stroke.half.x * cos.abs() + stroke.half.y * sin.abs(),
        stroke.half.x * sin.abs() + stroke.half.y * cos.abs(),
    );
    if matches!(stroke.ink, Ink::Letter(_)) {
        reach *= 1.7;
    }
    [stroke.middle - reach - 1.0, stroke.middle + reach + 1.0]
}

pub fn changed(old: &[Stroke], new: &[Stroke], high: u32) -> Option<[u32; 2]> {
    let mut rows: Option<[f32; 2]> = None;
    for index in 0..old.len().max(new.len()) {
        let pair = [old.get(index), new.get(index)];
        if pair[0] == pair[1] {
            continue;
        }
        for [low, high] in pair.into_iter().flatten().map(bounds) {
            let [first, last] = rows.unwrap_or([low.y, high.y]);
            rows = Some([first.min(low.y), last.max(high.y)]);
        }
    }
    let [first, last] = rows?.map(|row| row.clamp(0.0, high as f32));
    let rows = [first.floor() as u32, last.ceil() as u32];
    (rows[0] < rows[1]).then_some(rows)
}

fn each_pixel(stroke: &Stroke, canvas: &mut Canvas, rows: [u32; 2], ink: impl Fn(Vec2) -> [f32; 4]) {
    let [low, high] = bounds(stroke);
    let size = vec2(canvas.size[0] as f32, rows[1] as f32);
    let low = low.max(vec2(0.0, rows[0] as f32)).floor();
    let high = high.min(size).ceil();
    let across = Vec2::from_angle(stroke.turn);
    for y in low.y as i32..high.y as i32 {
        for x in low.x as i32..high.x as i32 {
            let out = vec2(x as f32 + 0.5, y as f32 + 0.5) - stroke.middle;
            let own = vec2(out.dot(across), out.dot(across.perp()));
            let color = ink(own);
            if color[3] > 0.002 {
                canvas.fill([x, y, 1, 1], color.map(|part| (part * 255.0).round() as u8));
            }
        }
    }
}

fn edge(own: Vec2, half: Vec2) -> f32 {
    let inside = (half - own.abs() + 0.5).clamp(Vec2::ZERO, Vec2::ONE);
    inside.x * inside.y
}

fn sample(page: &Pixels, [u, v]: [f32; 2], crisp: bool) -> [f32; 4] {
    let [wide, high] = page.size.map(|side| side as i32);
    let pixel = |x: i32, y: i32| -> [f32; 4] {
        let index = (y.clamp(0, high - 1) * wide + x.clamp(0, wide - 1)) as usize * 4;
        std::array::from_fn(|part| page.rgba.get(index + part).map_or(0.0, |byte| f32::from(*byte)) / 255.0)
    };
    let (x, y) = (u * wide as f32, v * high as f32);
    if crisp {
        return pixel(x as i32, y as i32);
    }
    let (x, y) = (x - 0.5, y - 0.5);
    let (left, top) = (x.floor(), y.floor());
    let mix = |a: [f32; 4], b: [f32; 4], share: f32| -> [f32; 4] {
        std::array::from_fn(|part| a[part] + (b[part] - a[part]) * share)
    };
    let row = |y: i32| mix(pixel(left as i32, y), pixel(left as i32 + 1, y), x - left);
    mix(row(top as i32), row(top as i32 + 1), y - top)
}

fn smaller(page: &Pixels) -> Pixels {
    let size = page.size.map(|side| (side / 2).max(1));
    let wide = page.size[0] as usize;
    let mut rgba = Vec::with_capacity(size[0] as usize * size[1] as usize * 4);
    for y in 0..size[1] as usize {
        for x in 0..size[0] as usize {
            for part in 0..4 {
                let sum: u32 = [[0, 0], [1, 0], [0, 1], [1, 1]]
                    .iter()
                    .map(|[right, down]| {
                        let (x, y) = (x * 2 + right, y * 2 + down);
                        let y = y.min(page.size[1] as usize - 1);
                        u32::from(page.rgba[(y * wide + x.min(wide - 1)) * 4 + part])
                    })
                    .sum();
                rgba.push((sum / 4) as u8);
            }
        }
    }
    Pixels { size, rgba }
}

impl Brush {
    #[cfg(feature = "live")]
    pub fn forget(&mut self) {
        self.pages.clear();
    }

    fn page(&mut self, pages: &Pages, page: u32, source: [f32; 4], half: Vec2) -> Option<Arc<Pixels>> {
        let whole = pages.get(&page)?;
        let shown = (source[2] - source[0]).abs() * whole.size[0] as f32;
        let level = (shown / (half.x * 2.0).max(1.0)).log2().floor().clamp(0.0, 6.0) as u32;
        if level == 0 {
            return Some(whole.clone());
        }
        let key = page * 8 + level;
        if let Some(known) = self.pages.get(&key) {
            return Some(known.clone());
        }
        let mut own = smaller(whole);
        for _ in 1..level {
            own = smaller(&own);
        }
        let own = Arc::new(own);
        self.pages.insert(key, own.clone());
        Some(own)
    }

    pub fn paint(&mut self, canvas: &mut Canvas, rows: [u32; 2], strokes: &[Stroke], pages: &Pages) {
        canvas.limit_rows(Some(rows));
        canvas.clear([0; 4]);
        for stroke in strokes {
            let [low, high] = bounds(stroke);
            if high.y < rows[0] as f32 || low.y > rows[1] as f32 || stroke.color[3] == 0 {
                continue;
            }
            self.stroke(canvas, rows, stroke, pages);
        }
        canvas.limit_rows(None);
    }

    fn stroke(&mut self, canvas: &mut Canvas, rows: [u32; 2], stroke: &Stroke, pages: &Pages) {
        let half = stroke.half;
        let tint = stroke.color.map(|part| f32::from(part) / 255.0);
        let straight = stroke.turn.sin().abs() < 1e-3 && stroke.turn.cos() > 0.0;
        let shape = |share: f32| [tint[0], tint[1], tint[2], tint[3] * share];
        match stroke.ink {
            Ink::Shape { radius } if straight => {
                let low = stroke.middle - half;
                let place = [low.x, low.y, half.x * 2.0, half.y * 2.0];
                canvas.round(place, radius, stroke.color);
            }
            Ink::Shape { radius } => each_pixel(stroke, canvas, rows, |own| {
                let radius = radius.min(half.min_element());
                let out = own.abs() - half + radius;
                let far = out.max(Vec2::ZERO).length() + out.max_element().min(0.0) - radius;
                shape((0.5 - far).clamp(0.0, 1.0))
            }),
            Ink::Oval => each_pixel(stroke, canvas, rows, |own| {
                let way = own / half;
                let far = way.length();
                let steep = (way / half).length() / far.max(1e-6);
                shape((0.5 - (far - 1.0) / steep.max(1e-6)).clamp(0.0, 1.0))
            }),
            Ink::Corner { source } => each_pixel(stroke, canvas, rows, |own| {
                let up = if source[1] > source[3] { own.y } else { -own.y };
                let share = (own.x / half.x + 1.0) * 0.5;
                let limit = half.y * (1.0 - 2.0 * share);
                let steep = (half.y / half.x).hypot(1.0);
                shape(((limit - up) / steep + 0.5).clamp(0.0, 1.0) * edge(own, half))
            }),
            Ink::Picture { page, source, crisp } => {
                let Some(page) = self.page(pages, page, source, half) else {
                    return;
                };
                let [left, top, right, bottom] = source;
                each_pixel(stroke, canvas, rows, |own| {
                    let share = (own / half + 1.0) * 0.5;
                    let place = [left + (right - left) * share.x, top + (bottom - top) * share.y];
                    let color = sample(&page, place, crisp);
                    let clear = color[3].max(1e-4);
                    let [red, green, blue] =
                        std::array::from_fn(|part| (color[part] / clear).min(1.0) * tint[part]);
                    [red, green, blue, color[3] * tint[3] * edge(own, half)]
                });
            }
            Ink::Letter(letter) => {
                let place = [stroke.middle.x - half.x, stroke.middle.y + half.y];
                canvas.text(letter.encode_utf8(&mut [0; 4]), place, half.y * 2.0, stroke.color);
            }
        }
    }
}

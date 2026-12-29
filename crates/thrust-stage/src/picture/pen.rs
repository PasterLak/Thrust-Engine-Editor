use super::rays::Rays;
use crate::flat::{Ink, Pixels, Stroke, font_bytes};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use thrust_core::Result;
use thrust_core::math::{Affine2, Vec2};
use thrust_gpu::{Gpu, ImageId};
use thrust_render::{Renderer, Shape, Sheet, Sprite, Style};

const SIDE: u32 = 512;

#[derive(Default)]
pub struct Pen {
    strokes: Vec<Stroke>,
    images: HashMap<u32, ImageId>,
    masks: Option<[ImageId; 2]>,
    has_font: bool,
}

fn straight(pixels: &[u8]) -> Vec<u8> {
    let mut made = pixels.to_vec();
    for pixel in made.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha > 0 && alpha < 255 {
            for part in &mut pixel[..3] {
                *part = ((u32::from(*part) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    made
}

fn mask(inside: impl Fn(f32, f32) -> bool) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let taps = (0..16).filter(|tap| {
                let [across, down] = [(x, tap % 4), (y, tap / 4)]
                    .map(|(at, tap)| (at as f32 + (tap as f32 + 0.5) / 4.0) / SIDE as f32);
                inside(across, down)
            });
            pixels.extend([255, 255, 255, (taps.count() * 255 / 16) as u8]);
        }
    }
    pixels
}

impl Pen {
    pub fn draw(&self, sheet: &mut Sheet) {
        for stroke in &self.strokes {
            let corner = stroke.middle - stroke.half;
            let side = stroke.half * 2.0;
            let place = [corner.x, corner.y, side.x, side.y];
            match stroke.ink {
                Ink::Shape { radius } => {
                    sheet.shape(&Shape {
                        place,
                        turn: stroke.turn,
                        radius,
                        color: stroke.color,
                        ..Shape::default()
                    });
                }
                Ink::Picture { page, source, crisp } => {
                    if let Some(picture) = self.images.get(&page) {
                        sheet.sprite(&Sprite {
                            source,
                            turn: stroke.turn,
                            tint: stroke.color,
                            crisp,
                            ..Sprite::new(*picture, place)
                        });
                    }
                }
                Ink::Oval | Ink::Corner { .. } => {
                    let Some([oval, corner]) = self.masks else {
                        continue;
                    };
                    let (picture, source) = match stroke.ink {
                        Ink::Corner { source } => (corner, source),
                        _ => (oval, [0.0, 0.0, 1.0, 1.0]),
                    };
                    sheet.sprite(&Sprite {
                        source,
                        turn: stroke.turn,
                        tint: stroke.color,
                        ..Sprite::new(picture, place)
                    });
                }
                Ink::Letter(letter) if self.has_font => {
                    let turned = Vec2::from_angle(stroke.turn);
                    let start = stroke.middle + turned.rotate(Vec2::new(-stroke.half.x, stroke.half.y));
                    let style = Style {
                        size: side.y,
                        color: stroke.color,
                        ..Style::default()
                    };
                    sheet.look(Affine2::from_angle_translation(stroke.turn, start));
                    sheet.text(letter.encode_utf8(&mut [0; 4]), [0.0; 2], &style);
                    sheet.look(Affine2::IDENTITY);
                }
                Ink::Letter(_) => {}
            }
        }
    }

    pub fn load_font(&mut self, sheet: &mut Sheet, root: &Path) -> Result<()> {
        if let Some(bytes) = font_bytes(root) {
            sheet.add_font(&bytes)?;
            self.has_font = true;
        }
        Ok(())
    }

    fn lay(
        &mut self,
        (renderer, gpu): (&mut Renderer, &mut Gpu),
        strokes: Vec<Stroke>,
        pixels: &HashMap<u32, Arc<Pixels>>,
    ) -> Result<()> {
        self.images.retain(|page, image| {
            let stays = pixels.contains_key(page);
            if !stays {
                renderer.drop_picture(gpu, *image);
            }
            stays
        });
        let masked = |own: &Stroke| matches!(own.ink, Ink::Oval | Ink::Corner { .. });
        if self.masks.is_none() && strokes.iter().any(masked) {
            let oval = mask(|x, y| (x - 0.5).hypot(y - 0.5) <= 0.5);
            let corner = mask(|x, y| x <= y);
            self.masks = Some([
                renderer.load_picture(gpu, [SIDE; 2], &oval)?,
                renderer.load_picture(gpu, [SIDE; 2], &corner)?,
            ]);
        }
        self.strokes = strokes;
        for (page, pixels) in pixels {
            if !self.images.contains_key(page) {
                let image = renderer.load_picture(gpu, pixels.size, &straight(&pixels.rgba))?;
                self.images.insert(*page, image);
            }
        }
        Ok(())
    }
}

impl Rays {
    pub fn lay(&mut self, strokes: Vec<Stroke>, pixels: &HashMap<u32, Arc<Pixels>>) -> Result<()> {
        self.pen.lay((&mut self.renderer, &mut self.gpu), strokes, pixels)
    }

    pub fn load_font(&mut self, root: &Path) -> Result<()> {
        self.pen.load_font(self.renderer.sheet(), root)
    }
}

#[cfg(test)]
mod drawn;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mask_covers_its_share() {
        let half = mask(|x, y| x <= y);
        let sum: u64 = half
            .iter()
            .skip(3)
            .step_by(4)
            .map(|alpha| u64::from(*alpha))
            .sum();
        let share = sum as f64 / f64::from(SIDE * SIDE * 255);
        assert!((share - 0.5).abs() < 0.01, "{share}");
    }

    #[test]
    fn clear_pixels_get_their_whole_colour_back() {
        assert_eq!(straight(&[64, 0, 32, 128]), [128, 0, 64, 128]);
        assert_eq!(straight(&[9, 9, 9, 0]), [9, 9, 9, 0]);
        assert_eq!(straight(&[1, 2, 3, 255]), [1, 2, 3, 255]);
    }
}

use crate::flat::{Flat, Frame};
use crate::picture::Show;
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_scene::Canvas;

const STEP: u32 = 64;

#[derive(Default)]
pub struct Overlay {
    known: Option<u64>,
    shown: bool,
}

fn widened([left, top, right, bottom]: [u32; 4], size: [u32; 2]) -> [u32; 4] {
    let low = |side: u32| side.saturating_sub(1) / STEP * STEP;
    let high = |side: u32, most: u32| ((side + 1).div_ceil(STEP) * STEP).min(most);
    let (left, top) = (low(left), low(top));
    [
        left,
        top,
        high(right, size[0]) - left,
        high(bottom, size[1]) - top,
    ]
}

fn straight([red, green, blue, alpha]: [u8; 4]) -> u32 {
    let whole = u32::from(alpha);
    let part = |part: u8| match whole {
        0 => 0,
        255 => part,
        _ => (u32::from(part) * 255 / whole).min(255) as u8,
    };
    u32::from_le_bytes([part(red), part(green), part(blue), alpha])
}

impl Overlay {
    pub fn forget(&mut self) {
        self.known = None;
    }

    pub fn gone(&mut self) {
        (self.known, self.shown) = (None, false);
    }

    pub fn put(
        &mut self,
        flat: &mut Flat,
        solid: &mut Show,
        (frame, size): (&Frame, [u32; 2]),
        back: Option<Vec3>,
    ) -> Result<()> {
        if size.contains(&0) {
            return Ok(());
        }
        let print = flat.print(frame, size, back);
        if self.shown && self.known == Some(print) {
            return Ok(());
        }
        let whole = [0, 0, size[0], size[1]];
        let area = if back.is_some() {
            Some(whole)
        } else {
            flat.area(frame, size).map(|area| widened(area, size))
        };
        let Some(area) = area else {
            return self.hide(solid);
        };
        flat.draw(frame, size, back)?;
        let bytes = flat.read_part(size, area)?;
        let mut pixels: Vec<u32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| straight(*pixel))
            .collect();
        if area != whole {
            pixels[0] = 0;
        }
        let side = [area[2], area[3]];
        let mut canvas = Canvas::blank(side);
        canvas.corner = Some([area[0], area[1]]);
        canvas.copy(&pixels, side, [0, 0]);
        solid.show_overlay(Some(&canvas))?;
        (self.known, self.shown) = (Some(print), true);
        Ok(())
    }

    pub fn hide(&mut self, solid: &mut Show) -> Result<()> {
        if std::mem::take(&mut self.shown) {
            solid.show_overlay(None)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_grows_to_whole_steps_and_stays_on_the_screen() {
        assert_eq!(widened([70, 10, 130, 60], [1280, 720]), [64, 0, 128, 64]);
        assert_eq!(widened([1270, 700, 1280, 720], [1280, 720]), [1216, 640, 64, 80]);
    }

    #[test]
    fn colours_lose_their_opacity() {
        assert_eq!(straight([64, 0, 32, 128]).to_le_bytes(), [127, 0, 63, 128]);
        assert_eq!(straight([9, 9, 9, 0]), 0);
        assert_eq!(straight([1, 2, 3, 255]).to_le_bytes(), [1, 2, 3, 255]);
    }
}

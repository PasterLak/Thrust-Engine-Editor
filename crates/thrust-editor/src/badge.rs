use crate::signs;
use crate::tongue::Tongue;
use thrust_ui::{Rect, Theme, Ui, with_alpha};

const SMALL: f32 = 40.0;

pub fn draw(ui: &mut Ui, tongue: Tongue, place: Rect) {
    let (icon, ink) = (signs::of_tongue(tongue), signs::ink_of_tongue(tongue));
    let side = if place.w < SMALL { place.w } else { place.w * 0.66 };
    let [x, y] = place.center();
    let tile = Rect::new(x - side * 0.5, y - side * 0.5, side, side);
    ui.draw.fill(tile, (side * 0.2).max(4.0), with_alpha(ink, 38));
    ui.icon(icon, tile.center(), (side * 0.62).max(13.0), Theme::tint(ink));
}

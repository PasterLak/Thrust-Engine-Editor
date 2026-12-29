use crate::signs;
use crate::tongue::Tongue;
use thrust_ui::{Color, Icon, Rect, Theme, Ui, mix, with_alpha};

const SMALL: f32 = 40.0;

pub fn draw(ui: &mut Ui, tongue: Tongue, place: Rect) {
    let (icon, ink) = (signs::of_tongue(tongue), signs::ink_of_tongue(tongue));
    let side = if place.w < SMALL { place.w } else { place.w * 0.66 };
    let [x, y] = place.center();
    let tile = Rect::new(x - side * 0.5, y - side * 0.5, side, side);
    ui.draw.fill(tile, (side * 0.2).max(4.0), with_alpha(ink, 38));
    ui.icon(icon, tile.center(), (side * 0.62).max(13.0), Theme::tint(ink));
}

pub fn folder(ui: &mut Ui, path: &str, painted: Option<Color>, place: Rect) {
    let (mark, own) = signs::of_folder(path);
    let ink = painted.unwrap_or(own);
    if place.w < SMALL {
        return ui.icon(Icon::Folder, place.center(), 17.0, ink);
    }
    let [x, y] = place.center();
    let (wide, high) = (place.w * 0.72, place.w * 0.52);
    let round = (place.w * 0.06).max(3.0);
    let body = Rect::new(x - wide * 0.5, y - high * 0.42, wide, high);
    let ear = Rect::new(body.x, body.y - high * 0.16, wide * 0.44, high * 0.5);
    let back = mix(Theme::panel(), ink, 0.42);
    ui.draw.fill(ear, round, back);
    ui.draw.fill(body, round, mix(Theme::panel(), ink, 0.68));
    if let Some(mark) = mark {
        ui.icon(mark, body.center(), high * 0.5, mix(Theme::panel(), ink, 0.1));
    }
}

use crate::work::Work;
use serde_json::json;
use thrust_ui::{Color, Rect, Theme, Typed, Ui, id};

const COLUMNS: usize = 24;
const ROWS: usize = 16;
const HUES: usize = 48;
const READY: [[f32; 3]; 10] = [
    [0.9, 0.9, 0.9],
    [0.45, 0.45, 0.45],
    [0.06, 0.06, 0.07],
    [0.75, 0.12, 0.1],
    [0.95, 0.42, 0.12],
    [0.95, 0.75, 0.2],
    [0.25, 0.55, 0.2],
    [0.15, 0.55, 0.6],
    [0.15, 0.3, 0.75],
    [0.45, 0.2, 0.6],
];

pub struct Picker {
    pub part: String,
    pub field: String,
    at: [f32; 2],
    hue: f32,
    depth: f32,
    light: f32,
}

pub fn to_rgb(hue: f32, depth: f32, light: f32) -> [f32; 3] {
    [5.0, 3.0, 1.0].map(|shift: f32| {
        let place = (shift + hue * 6.0) % 6.0;
        light * (1.0 - depth * place.min(4.0 - place).clamp(0.0, 1.0))
    })
}

pub fn from_rgb([red, green, blue]: [f32; 3]) -> [f32; 3] {
    let (high, low) = (red.max(green).max(blue), red.min(green).min(blue));
    let wide = high - low;
    let hue = if wide <= 0.0 {
        0.0
    } else if high == red {
        ((green - blue) / wide).rem_euclid(6.0)
    } else if high == green {
        (blue - red) / wide + 2.0
    } else {
        (red - green) / wide + 4.0
    };
    [hue / 6.0, if high > 0.0 { wide / high } else { 0.0 }, high]
}

fn ink(color: [f32; 3]) -> Color {
    let [red, green, blue] = color.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8);
    [red, green, blue, 255]
}

impl Picker {
    pub fn new(part: &str, field: &str, near: Rect, color: [f32; 3]) -> Self {
        let [hue, depth, light] = from_rgb(color.map(|value| value.clamp(0.0, 1.0)));
        Self {
            part: part.into(),
            field: field.into(),
            at: [near.x - 262.0, near.y],
            hue,
            depth,
            light,
        }
    }
}

pub fn show(ui: &mut Ui, work: &mut Work) {
    let Some(mut picker) = work.picker.take() else {
        return;
    };
    let place = Rect::new(
        picker.at[0].max(6.0),
        picker.at[1].min(ui.screen.h - 236.0).max(6.0),
        250.0,
        230.0,
    );
    let away = (ui.pressed() || ui.right_pressed()) && !place.contains(ui.pointer.at);
    ui.open_modal(place);
    if ui.take(Typed::Escape) || ui.take(Typed::Enter) || away {
        ui.close_modal();
        return;
    }
    ui.draw.shadow(place, 10.0, 18.0);
    ui.draw.fill(place, 10.0, Theme::panel());
    ui.draw.frame(place, 10.0, 1.0, Theme::edge());
    let mut moved = place;
    ui.carry(
        "color-move",
        Rect::new(place.x, place.y, place.w, 10.0),
        &mut moved,
    );
    picker.at = [moved.x, moved.y];
    let mut rest = place.inset(10.0, 10.0);
    let field = rest.take_top(144.0);
    let (wide, high) = (field.w / COLUMNS as f32, field.h / ROWS as f32);
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let depth = column as f32 / (COLUMNS - 1) as f32;
            let light = 1.0 - row as f32 / (ROWS - 1) as f32;
            let cell = Rect::new(
                field.x + column as f32 * wide,
                field.y + row as f32 * high,
                wide + 0.6,
                high + 0.6,
            );
            ui.draw.fill(cell, 0.0, ink(to_rgb(picker.hue, depth, light)));
        }
    }
    let share = |at: f32, from: f32, size: f32| ((at - from) / size).clamp(0.0, 1.0);
    let mut changed = false;
    if ui.touch(id("color-field"), field).down {
        picker.depth = share(ui.pointer.at[0], field.x, field.w);
        picker.light = 1.0 - share(ui.pointer.at[1], field.y, field.h);
        changed = true;
    }
    let spot = [
        field.x + field.w * picker.depth,
        field.y + field.h * (1.0 - picker.light),
    ];
    ui.draw.dot(spot, 7.0, Theme::text());
    ui.draw
        .dot(spot, 5.0, ink(to_rgb(picker.hue, picker.depth, picker.light)));
    rest.take_top(10.0);
    let strip = rest.take_top(16.0);
    let wide = strip.w / HUES as f32;
    for step in 0..HUES {
        let cell = Rect::new(strip.x + step as f32 * wide, strip.y, wide + 0.6, strip.h);
        ui.draw
            .fill(cell, 0.0, ink(to_rgb(step as f32 / HUES as f32, 0.85, 0.95)));
    }
    if ui.touch(id("color-hue"), strip).down {
        picker.hue = share(ui.pointer.at[0], strip.x, strip.w).min(0.999);
        changed = true;
    }
    let mark = Rect::new(
        strip.x + strip.w * picker.hue - 2.5,
        strip.y - 2.0,
        5.0,
        strip.h + 4.0,
    );
    ui.draw.fill(mark, 2.0, Theme::text());
    rest.take_top(10.0);
    let mut line = rest.take_top(20.0);
    for (index, ready) in READY.into_iter().enumerate() {
        let cell = line.take_left(23.0);
        let held = ui.touch(id(("color-ready", index)), cell);
        let radius = if held.over { 10.0 } else { 8.5 };
        ui.draw.dot(cell.center(), radius, ink(ready));
        if held.clicked {
            [picker.hue, picker.depth, picker.light] = from_rgb(ready);
            changed = true;
        }
    }
    ui.close_modal();
    if changed {
        let color = to_rgb(picker.hue, picker.depth, picker.light);
        let color = color.map(|value| (f64::from(value) * 1000.0).round() / 1000.0);
        work.change(&picker.part, &picker.field, json!(color), true);
    }
    work.picker = Some(picker);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_survive_the_way_to_hue_and_back() {
        for color in READY.into_iter().chain([[0.0; 3], [1.0, 0.0, 0.5]]) {
            let [hue, depth, light] = from_rgb(color);
            let again = to_rgb(hue, depth, light);
            let away = (0..3)
                .map(|side| (color[side] - again[side]).abs())
                .fold(0.0, f32::max);
            assert!(away < 1e-4, "{color:?} {again:?}");
        }
    }
}

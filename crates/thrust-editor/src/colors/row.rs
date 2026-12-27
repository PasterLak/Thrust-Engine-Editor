use super::{Form, hex, neat, read_hex};
use crate::work::Work;
use serde_json::{Value, json};
use thrust_ui::{Rect, Theme, Ui};

const GAP: f32 = 4.0;

pub fn alpha_of(work: &Work, part: &str) -> Option<f32> {
    if matches!(part, "Shader" | "Material" | "Folder" | "Graph") {
        return None;
    }
    let own = work.part(work.selection, part)?;
    let own = own.get("opacity").cloned();
    let own = own.unwrap_or_else(|| work.usual(part, "opacity"));
    own.as_f64().map(|own| own as f32)
}

pub fn most(part: &str) -> f32 {
    if matches!(part, "Shader" | "Graph") {
        64.0
    } else {
        1.0
    }
}

pub fn row(
    ui: &mut Ui,
    work: &mut Work,
    name: (&str, &str, u32),
    rect: Rect,
    color: [f32; 3],
) -> Option<Value> {
    let form = Form::of(&work.prefs.color);
    let alpha = alpha_of(work, name.0);
    if form == Form::Hex {
        let text = hex(color, alpha);
        let (next, clear) = read_hex(&ui.text_field((name, "hex"), rect, &text, "#")?)?;
        if let Some(clear) = clear.filter(|_| alpha.is_some()) {
            work.change(name.0, "opacity", json!(neat([clear; 3])[0]), true);
        }
        return Some(json!(neat(next)));
    }
    let count = if alpha.is_some() { 4.0 } else { 3.0 };
    let wide = (rect.w - GAP * (count - 1.0)) / count;
    let place = |index: usize| Rect::new(rect.x + index as f32 * (wide + GAP), rect.y, wide, rect.h);
    let shown = form.show(color);
    let mut out = None;
    for index in 0..3 {
        let mark = Theme::AXES.get(index).copied().filter(|_| form != Form::Hsv);
        if let Some(next) = ui.number((name, index), place(index), shown[index], form.step(), mark) {
            let mut sides = shown;
            sides[index] = next;
            let most = most(name.0);
            let next = form.read(sides).map(|side| side.clamp(0.0, most));
            out = Some(json!(neat(next)));
        }
    }
    if let Some(alpha) = alpha {
        let whole = match form {
            Form::Parts => 1.0,
            Form::Hsv => 100.0,
            _ => 255.0,
        };
        let own = (f64::from(alpha) * whole * 1000.0).round() / 1000.0;
        let own = if form == Form::Parts { own } else { own.round() };
        if let Some(next) = ui.number((name, 3), place(3), own, form.step(), Some(Theme::soft())) {
            let next = neat([(next / whole).clamp(0.0, 1.0) as f32; 3])[0];
            work.change(name.0, "opacity", json!(next), true);
        }
    }
    out
}

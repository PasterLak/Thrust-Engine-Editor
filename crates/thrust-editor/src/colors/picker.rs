use super::row::{alpha_of, most};
use super::{Form, from_rgb, hex, ink, neat, read_hex, to_rgb};
use crate::work::Work;
use serde_json::json;
use thrust_ui::{Color, Icon, Rect, Theme, Tone, Typed, Ui, id, with_alpha};

const WIDE: f32 = 304.0;
const FIELD: f32 = 172.0;
const COLUMNS: usize = 70;
const ROWS: usize = 43;
const HUES: usize = 140;
const RINGS: usize = 16;
const TURNS: usize = 90;
const STEPS: usize = 60;
const LINE: f32 = 25.0;
const KEPT: usize = 11;
const READY: [[f32; 3]; 11] = [
    [1.0, 1.0, 1.0],
    [0.5, 0.5, 0.5],
    [0.06, 0.06, 0.07],
    [0.85, 0.15, 0.13],
    [0.95, 0.42, 0.12],
    [0.98, 0.78, 0.2],
    [0.3, 0.65, 0.25],
    [0.15, 0.65, 0.68],
    [0.2, 0.42, 0.92],
    [0.5, 0.3, 0.85],
    [0.88, 0.35, 0.62],
];

pub struct Picker {
    pub part: String,
    pub field: String,
    pub dropping: bool,
    pub sample: Option<[f32; 3]>,
    at: [f32; 2],
    hue: f32,
    depth: f32,
    light: f32,
    power: f32,
    old: [f32; 3],
    high: f32,
}

impl Picker {
    pub fn new(part: &str, field: &str, near: Rect, color: [f32; 3]) -> Self {
        let mut own = Self {
            part: part.into(),
            field: field.into(),
            dropping: false,
            sample: None,
            at: [near.x - WIDE - 12.0, near.y - 60.0],
            hue: 0.0,
            depth: 0.0,
            light: 0.0,
            power: 1.0,
            old: color,
            high: 560.0,
        };
        own.take(color);
        own
    }

    pub fn color(&self) -> [f32; 3] {
        to_rgb(self.hue, self.depth, self.light).map(|side| side * self.power)
    }

    fn take(&mut self, color: [f32; 3]) {
        let color = color.map(|side| side.max(0.0));
        self.power = color.into_iter().fold(1.0, f32::max);
        let [hue, depth, light] = from_rgb(color.map(|side| side / self.power));
        if depth > 0.0 && light > 0.0 {
            self.hue = hue;
        }
        if light > 0.0 {
            self.depth = depth;
        }
        self.light = light;
    }
}

fn share(at: f32, from: f32, size: f32) -> f32 {
    ((at - from) / size).clamp(0.0, 1.0)
}

fn mark(ui: &mut Ui, spot: [f32; 2], color: Color) {
    ui.draw.dot(spot, 8.0, [20, 20, 24, 255]);
    ui.draw.dot(spot, 7.0, [255; 4]);
    ui.draw.dot(spot, 5.0, color);
}

fn square(ui: &mut Ui, picker: &mut Picker, field: Rect) -> bool {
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
    let down = ui.touch(id("color-field"), field).down;
    if down {
        picker.depth = share(ui.pointer.at[0], field.x, field.w);
        picker.light = 1.0 - share(ui.pointer.at[1], field.y, field.h);
    }
    let spot = [
        field.x + field.w * picker.depth,
        field.y + field.h * (1.0 - picker.light),
    ];
    mark(ui, spot, ink(to_rgb(picker.hue, picker.depth, picker.light)));
    down
}

fn wheel(ui: &mut Ui, picker: &mut Picker, mut field: Rect) -> bool {
    let bar = field.take_right(20.0);
    let ([x, y], radius) = (field.center(), field.h.min(field.w) * 0.5);
    let spot = |turn: f32, part: f32| {
        let angle = turn * std::f32::consts::TAU;
        [x + angle.cos() * radius * part, y - angle.sin() * radius * part]
    };
    for ring in 0..RINGS {
        let [low, high] = [ring, ring + 1].map(|ring| ring as f32 / RINGS as f32);
        for step in 0..TURNS {
            let [from, to] = [step, step + 1].map(|step| step as f32 / TURNS as f32);
            let color = ink(to_rgb((from + to) * 0.5, (low + high) * 0.5, picker.light));
            let [a, b, c, d] = [spot(from, low), spot(from, high), spot(to, high), spot(to, low)];
            ui.draw.triangle([a, b, c], color);
            ui.draw.triangle([a, c, d], color);
        }
    }
    let around = ui.touch(id("color-wheel"), field).down;
    if around {
        let [dx, dy] = [ui.pointer.at[0] - x, y - ui.pointer.at[1]];
        picker.hue = (dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0);
        picker.depth = (dx.hypot(dy) / radius).min(1.0);
    }
    let own = ink(to_rgb(picker.hue, picker.depth, picker.light));
    mark(ui, spot(picker.hue, picker.depth), own);
    let steps = STEPS as f32;
    for step in 0..STEPS {
        let light = 1.0 - step as f32 / (steps - 1.0);
        let place = Rect::new(
            bar.x,
            bar.y + step as f32 * bar.h / steps,
            bar.w,
            bar.h / steps + 0.6,
        );
        ui.draw
            .fill(place, 0.0, ink(to_rgb(picker.hue, picker.depth, light)));
    }
    let beside = ui.touch(id("color-light"), bar).down;
    if beside {
        picker.light = 1.0 - share(ui.pointer.at[1], bar.y, bar.h);
    }
    let line = Rect::new(
        bar.x - 2.0,
        bar.y + bar.h * (1.0 - picker.light) - 2.0,
        bar.w + 4.0,
        4.0,
    );
    ui.draw.fill(line, 2.0, Theme::text());
    around || beside
}

fn track(
    ui: &mut Ui,
    name: &'static str,
    place: Rect,
    part: f32,
    color: impl Fn(f32) -> Color,
) -> Option<f32> {
    let steps = STEPS as f32;
    let wide = place.w / steps;
    let clear = (0..STEPS).any(|step| color(step as f32 / steps)[3] < 255);
    for step in 0..STEPS {
        let cell = Rect::new(place.x + step as f32 * wide, place.y, wide + 0.6, place.h);
        if clear {
            let ground = |odd: bool| {
                if odd {
                    [120, 120, 126, 255]
                } else {
                    [80, 80, 86, 255]
                }
            };
            let mut low = cell;
            ui.draw
                .fill(low.take_top(place.h * 0.5), 0.0, ground(step % 2 == 0));
            ui.draw.fill(low, 0.0, ground(step % 2 == 1));
        }
        ui.draw.fill(cell, 0.0, color(step as f32 / (steps - 1.0)));
    }
    let down = ui.touch(id(("color-track", name)), place).down;
    let at = place.x + place.w * part.clamp(0.0, 1.0);
    let line = Rect::new(at - 2.5, place.y - 2.0, 5.0, place.h + 4.0);
    ui.draw.fill(line.inset(-1.0, -1.0), 3.0, [20, 20, 24, 255]);
    ui.draw.fill(line, 2.0, [255; 4]);
    down.then(|| share(ui.pointer.at[0], place.x, place.w))
}

fn slide(rest: &mut Rect, ui: &mut Ui, name: &str) -> (Rect, Rect) {
    let mut line = rest.take_top(LINE).inset(0.0, 3.0);
    let label = line.take_left(18.0);
    ui.draw.label(label, name, Theme::SMALL, Theme::soft(), 0.0);
    let number = line.take_right(62.0);
    line.take_right(9.0);
    (line.inset(2.0, 3.0), number)
}

fn sliders(ui: &mut Ui, picker: &mut Picker, form: Form, rest: &mut Rect) -> bool {
    let mut changed = false;
    let base = to_rgb(picker.hue, picker.depth, picker.light);
    let hsv = [picker.hue, picker.depth, picker.light];
    for index in 0..3 {
        let (place, number) = slide(rest, ui, form.names()[index]);
        let of = |part: f32| {
            if form == Form::Hsv {
                let mut own = hsv;
                own[index] = part;
                to_rgb(own[0].min(0.9999), own[1], own[2])
            } else {
                let mut own = base;
                own[index] = part;
                own
            }
        };
        let part = if form == Form::Hsv {
            hsv[index]
        } else {
            base[index]
        };
        let name = ["first", "second", "third"][index];
        let most = form.most()[index];
        let shown = if form == Form::Parts {
            (f64::from(part) * 1000.0).round() / 1000.0
        } else {
            (f64::from(part) * most).round()
        };
        let moved = track(ui, name, place, part, |part| ink(of(part)));
        let typed = ui.number(("color-number", name), number, shown, form.step(), None);
        let next = moved.or(typed.map(|typed| (typed / most).clamp(0.0, 1.0) as f32));
        if let Some(next) = next {
            if form == Form::Hsv {
                let mut own = hsv;
                own[index] = next;
                [picker.hue, picker.depth, picker.light] = [own[0].min(0.9999), own[1], own[2]];
            } else {
                let power = picker.power;
                picker.take(of(next));
                picker.power = power;
            }
            changed = true;
        }
    }
    changed
}

fn swatches(
    ui: &mut Ui,
    name: &'static str,
    rest: &mut Rect,
    title: &str,
    colors: &[[f32; 3]],
) -> (Option<usize>, Option<usize>) {
    let head = rest.take_top(17.0);
    ui.draw.label(head, title, 11.0, Theme::faint(), 0.0);
    let mut line = rest.take_top(24.0);
    let (mut picked, mut dropped) = (None, None);
    for (index, color) in colors.iter().enumerate() {
        let cell = line.take_left(25.0);
        let held = ui.touch(id(("color-swatch", name, index)), cell);
        let place = cell.inset(
            if held.over { 0.5 } else { 2.0 },
            if held.over { 0.5 } else { 2.0 },
        );
        ui.draw.fill(place, 5.0, ink(*color));
        ui.draw.frame(place, 5.0, 1.0, with_alpha(Theme::text(), 60));
        ui.tooltip(held, cell, &hex(*color, None));
        if held.clicked {
            picked = Some(index);
        }
        if ui.over(cell) && ui.right_clicked() {
            dropped = Some(index);
        }
    }
    (picked, dropped)
}

fn harmony(picker: &Picker) -> [[f32; 3]; 7] {
    let own = |shift: f32| to_rgb((picker.hue + shift).rem_euclid(1.0), picker.depth, picker.light);
    let third = 1.0 / 3.0;
    let light = |part: f32| to_rgb(picker.hue, picker.depth, (picker.light * part).min(1.0));
    [
        own(0.5),
        own(third),
        own(-third),
        own(1.0 / 12.0),
        own(-1.0 / 12.0),
        light(0.6),
        light(1.4),
    ]
}

fn drop_it(ui: &mut Ui, work: &mut Work, mut picker: Picker) {
    ui.open_modal(ui.screen);
    let [x, y] = ui.pointer.at;
    let place = Rect::new(
        if x + 144.0 > ui.screen.w {
            x - 140.0
        } else {
            x + 18.0
        },
        if y + 54.0 > ui.screen.h {
            y - 50.0
        } else {
            y + 18.0
        },
        122.0,
        32.0,
    );
    let color = picker.sample.unwrap_or_default();
    ui.draw.shadow(place, 8.0, 10.0);
    ui.draw.fill(place, 8.0, Theme::panel());
    let mut inner = place.inset(5.0, 5.0);
    ui.draw.fill(inner.take_left(30.0), 5.0, ink(color));
    inner.take_left(8.0);
    ui.draw
        .label(inner, &hex(color, None), Theme::SIZE, Theme::text(), 0.0);
    let stop = ui.take(Typed::Escape) || ui.right_pressed();
    let taken = ui.pressed().then_some(picker.sample).flatten();
    ui.close_modal();
    if let Some(color) = taken {
        picker.take(color);
        apply(work, &picker);
    }
    picker.dropping = !stop && taken.is_none();
    work.picker = Some(picker);
}

fn apply(work: &mut Work, picker: &Picker) {
    let color = neat(picker.color());
    if picker.part == "Folder" {
        return work.paint_folder(&picker.field, Some(picker.color()), false);
    }
    if picker.part == "Shade" {
        let Some((node, input)) = picker.field.split_once(':') else {
            return;
        };
        if let (Ok(node), Ok(input)) = (node.parse(), input.parse()) {
            work.easel.tinted = Some((node, input, picker.color()));
        }
        return;
    }
    work.change(&picker.part, &picker.field, json!(color), true);
}

pub fn show(ui: &mut Ui, work: &mut Work) {
    let Some(mut picker) = work.picker.take() else {
        return;
    };
    if picker.dropping {
        return drop_it(ui, work, picker);
    }
    let high = picker.high.min(ui.screen.h - 12.0);
    let place = Rect::new(
        picker.at[0].clamp(6.0, (ui.screen.w - WIDE - 6.0).max(6.0)),
        picker.at[1].min(ui.screen.h - high - 6.0).max(6.0),
        WIDE,
        high,
    );
    let away = (ui.pressed() || ui.right_pressed()) && !place.contains(ui.pointer.at);
    ui.open_modal(place);
    let done = !ui.is_typing() && (ui.take(Typed::Escape) || ui.take(Typed::Enter));
    if done || away {
        ui.stop_typing();
        ui.close_modal();
        if picker.color() != picker.old {
            if picker.part == "Folder" {
                work.paint_folder(&picker.field, Some(picker.color()), true);
            }
            work.recent_colors
                .retain(|known| ink(*known) != ink(picker.color()));
            work.recent_colors.insert(0, picker.color());
            work.recent_colors.truncate(KEPT);
        }
        return;
    }
    ui.draw.shadow(place, 10.0, 18.0);
    ui.draw.fill(place, 10.0, Theme::panel());
    ui.draw.frame(place, 10.0, 1.0, Theme::edge());
    let mut rest = place.inset(12.0, 12.0);
    let mut changed = false;
    let mut head = rest.take_top(28.0);
    for (icon, wheel, key) in [
        (Icon::Wheel, true, "color.wheel"),
        (Icon::Stop, false, "color.square"),
    ] {
        let own = work.prefs.wheel == wheel;
        let tone = if own { Tone::Main } else { Tone::Quiet };
        if ui.icon_button(key, head.take_right(28.0), icon, tone, work.t(key)) {
            work.prefs.wheel = wheel;
        }
        head.take_right(3.0);
    }
    let drop = head.take_right(28.0);
    if ui.icon_button("color.drop", drop, Icon::Pen, Tone::Quiet, work.t("color.drop")) {
        (picker.dropping, picker.sample) = (true, None);
    }
    let both = head.take_left(104.0);
    let mut new = both;
    let old = new.take_left(52.0);
    ui.draw.fill(old, 5.0, ink(picker.old));
    ui.draw.fill(new, 5.0, ink(picker.color()));
    ui.draw.frame(both, 5.0, 1.0, with_alpha(Theme::text(), 70));
    let held = ui.touch(id("color-old"), old);
    ui.tooltip(held, old, work.t("color.old"));
    if held.clicked {
        picker.take(picker.old);
        changed = true;
    }
    let mut moved = place;
    ui.carry("color-move", head, &mut moved);
    picker.at = [moved.x, moved.y];
    rest.take_top(9.0);
    let field = rest.take_top(FIELD);
    if work.prefs.wheel {
        changed |= wheel(ui, &mut picker, field);
    } else {
        changed |= square(ui, &mut picker, field);
        rest.take_top(10.0);
        let strip = rest.take_top(14.0);
        let hue = |part: f32| ink(to_rgb(part.min(0.9999), 0.9, 0.95));
        let fine = strip.w / HUES as f32;
        for step in 0..HUES {
            let cell = Rect::new(strip.x + step as f32 * fine, strip.y, fine + 0.6, strip.h);
            ui.draw.fill(cell, 0.0, hue(step as f32 / HUES as f32));
        }
        if let Some(next) = track(ui, "hue", strip, picker.hue, hue) {
            picker.hue = next.min(0.9999);
            changed = true;
        }
    }
    rest.take_top(10.0);
    let mut tabs = rest.take_top(24.0);
    let form = Form::of(&work.prefs.color);
    for (own, name, title) in Form::ALL {
        let tone = if own == form { Tone::Main } else { Tone::Plain };
        if ui.button(("color-form", name), tabs.take_left(66.0), title, tone) {
            name.clone_into(&mut work.prefs.color);
        }
        tabs.take_left(4.0);
    }
    rest.take_top(4.0);
    changed |= sliders(ui, &mut picker, form, &mut rest);
    if let Some(alpha) = alpha_of(work, &picker.part) {
        let (line, number) = slide(&mut rest, ui, "A");
        let own = ink(picker.color());
        let next = track(ui, "alpha", line, alpha, |part| {
            with_alpha(own, (part * 255.0) as u8)
        });
        let whole = if form == Form::Parts { 1.0 } else { 255.0 };
        let shown = (f64::from(alpha) * whole * 1000.0).round() / 1000.0;
        let shown = if form == Form::Parts { shown } else { shown.round() };
        let typed = ui.number("color-alpha", number, shown, form.step(), None);
        let next = next.or(typed.map(|typed| (typed / whole).clamp(0.0, 1.0) as f32));
        if let Some(next) = next {
            work.change(&picker.part, "opacity", json!(neat([next; 3])[0]), true);
        }
    }
    let limit = most(&picker.part);
    if limit > 1.0 {
        let (line, number) = slide(&mut rest, ui, "×");
        let base = to_rgb(picker.hue, picker.depth, picker.light);
        let part = (picker.power - 1.0) / 15.0;
        let next = track(ui, "power", line, part, |part| {
            ink(base.map(|side| side * (0.3 + part)))
        });
        let shown = (f64::from(picker.power) * 100.0).round() / 100.0;
        let typed = ui.number("color-power", number, shown, 0.05, None);
        let typed = typed.map(|typed| (typed as f32).clamp(1.0, limit));
        if let Some(next) = next.map(|part| 1.0 + part * 15.0).or(typed) {
            picker.power = next;
            changed = true;
        }
    }
    rest.take_top(3.0);
    let mut line = rest.take_top(26.0);
    let label = line.take_left(34.0);
    ui.draw.label(label, "Hex", Theme::SMALL, Theme::soft(), 0.0);
    let text = hex(picker.color(), None);
    if ui.icon_button(
        "color-copy",
        line.take_right(28.0),
        Icon::Copy,
        Tone::Quiet,
        work.t("act.copy"),
    ) {
        ui.clipboard.put(&text);
    }
    let typed = ui.text_field("color-hex", line, &text, "#");
    if let Some((color, _)) = typed.and_then(|typed| read_hex(&typed)) {
        picker.take(color);
        changed = true;
    }
    rest.take_top(6.0);
    let mates = harmony(&picker);
    let (one, _) = swatches(ui, "mates", &mut rest, work.t("color.mates"), &mates);
    let (two, _) = swatches(ui, "ready", &mut rest, work.t("color.ready"), &READY);
    let recent = work.recent_colors.clone();
    let three = if recent.is_empty() {
        None
    } else {
        swatches(ui, "recent", &mut rest, work.t("color.recent"), &recent).0
    };
    let kept = work.prefs.colors.clone();
    let top = rest;
    let (four, dropped) = swatches(ui, "kept", &mut rest, work.t("color.kept"), &kept);
    if kept.len() < KEPT {
        let place = Rect::new(top.x + kept.len() as f32 * 25.0, top.y + 17.0, 24.0, 24.0);
        let tip = work.t("color.keep");
        if ui.icon_button("color-keep", place, Icon::Plus, Tone::Quiet, tip) {
            work.prefs.colors.push(picker.color());
        }
    }
    if let Some(index) = dropped {
        work.prefs.colors.remove(index);
    }
    let picked = one
        .map(|index| mates[index])
        .or(two.map(|index| READY[index]))
        .or(three.map(|index| recent[index]))
        .or(four.map(|index| kept[index]));
    if let Some(color) = picked {
        picker.take(color);
        changed = true;
    }
    picker.high = rest.y - place.y + 12.0;
    ui.close_modal();
    if changed {
        apply(work, &picker);
    }
    work.picker = Some(picker);
}

use crate::hints;
use crate::words::{Language, find, tips};
use crate::work::Work;
use serde_json::{Value, json};
use thrust_ui::{Icon, Rect, Theme, Tone, Typed, Ui};
use thrust_wire::numbers;

pub mod own;

const ROW: f32 = 36.0;
const HEAD: f32 = 40.0;
const NARROW: f32 = 400.0;
pub const LIGHTS: [&str; 2] = ["plain", "traced"];
const UPSCALERS: [&str; 4] = ["none", "dlss", "fsr", "xess"];
const MIRRORS: [&str; 3] = ["off", "flat", "all"];
const SMOOTH: [&str; 4] = ["off", "30", "60", "120"];
const TURNED: [&str; 3] = ["free", "landscape", "portrait"];
const QUALITIES: [&str; 4] = ["low", "medium", "high", "ultra"];
pub const SCALES: [f32; 9] = [0.75, 0.85, 1.0, 1.15, 1.3, 1.5, 1.75, 2.0, 2.5];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Project,
    Export,
    Import,
    Render,
    Headset,
    Keys,
    Editor,
}

pub fn next_scale(own: f32, up: bool) -> f32 {
    let found = if up {
        SCALES.iter().find(|scale| **scale > own + 0.01)
    } else {
        SCALES.iter().rfind(|scale| **scale < own - 0.01)
    };
    found.copied().unwrap_or(own)
}

pub(crate) struct Form<'a> {
    pub ui: &'a mut Ui,
    pub rest: Rect,
    pub language: Language,
}

impl Form<'_> {
    pub fn say(&self, key: &str) -> &'static str {
        find(self.language, key).unwrap_or_default()
    }

    pub fn row(&mut self, key: &str) -> Rect {
        let title = find(self.language, key).unwrap_or(key);
        let mut row = self.rest.take_top(ROW).inset(0.0, 3.0);
        if let Some(tip) = tips::find(self.language, key).filter(|_| hints::rests(self.ui, row)) {
            hints::show(self.ui, row, title, tip);
        }
        let label = row.take_left(row.w * 0.42);
        self.ui.draw.label(label, title, Theme::SIZE, Theme::soft(), 0.0);
        row
    }

    pub fn head(&mut self, icon: Icon, title: &str) {
        let mut row = self.rest.take_top(HEAD);
        let line = Rect::new(row.x, row.y + 5.0, row.w, 1.0);
        self.ui.draw.fill(line, 0.0, Theme::edge());
        row.take_top(8.0);
        let mark = row.take_left(14.0);
        self.ui.icon(icon, mark.center(), 13.0, Theme::accent());
        row.take_left(8.0);
        self.ui.draw.label(row, title, Theme::SIZE, Theme::text(), 0.0);
    }

    pub fn number(&mut self, key: &str, value: f32, step: f64, [low, high]: [f32; 2]) -> Option<f32> {
        let row = self.row(key);
        let place = Rect::new(row.x, row.y, 110.0, row.h);
        let next = self
            .ui
            .number(("setting", key), place, f64::from(value), step, None)?;
        Some((next as f32).clamp(low, high))
    }

    pub fn toggle(&mut self, key: &str, on: bool) -> bool {
        let row = self.row(key);
        self.ui.toggle(("setting", key), row, on)
    }

    pub fn text(&mut self, key: &str, value: &str, hint: &str) -> Option<String> {
        let row = self.row(key);
        self.ui.text_field(("setting", key), row, value, hint)
    }

    pub fn choice(&mut self, key: &str, names: &[String], chosen: usize) -> Option<usize> {
        let row = self.row(key);
        let widths = names.iter().map(|name| self.ui.draw.width(name, Theme::SIZE));
        let widest = widths.fold(88.0, f32::max) + 22.0;
        let wide = widest.min(row.w / names.len() as f32);
        self.segments(key, row, wide, names, chosen)
    }

    fn segments(
        &mut self,
        key: &str,
        row: Rect,
        wide: f32,
        names: &[String],
        chosen: usize,
    ) -> Option<usize> {
        let mut picked = None;
        let track = Rect::new(row.x, row.y, wide * names.len() as f32, row.h);
        self.ui.draw.fill(track, Theme::RADIUS, Theme::field());
        for (index, name) in names.iter().enumerate() {
            let place = Rect::new(row.x + index as f32 * wide, row.y, wide, row.h).inset(2.0, 2.0);
            let tone = if index == chosen { Tone::Main } else { Tone::Quiet };
            if self.ui.button(("setting", key, index), place, name, tone) {
                picked = Some(index);
            }
        }
        picked
    }

    pub fn pick(&mut self, key: &str, names: &[String], chosen: usize) -> Option<usize> {
        if self.rest.w < NARROW {
            let title = find(self.language, key).unwrap_or(key);
            let label = self.rest.take_top(24.0);
            self.ui.draw.label(label, title, Theme::SMALL, Theme::soft(), 0.0);
            let row = self.rest.take_top(ROW).inset(0.0, 2.0);
            return self.segments(key, row, row.w / names.len() as f32, names, chosen);
        }
        let mut row = self.row(key);
        let (left, whole) = (row.x, row.w);
        let mut picked = None;
        for (index, name) in names.iter().enumerate() {
            let wide = (self.ui.draw.width(name, Theme::SIZE) + 16.0).min(whole);
            if wide > row.w && row.w < whole {
                let next = self.rest.take_top(ROW);
                row = Rect::new(left, next.y + 2.0, whole, row.h);
            }
            let place = row.take_left(wide);
            row.take_left(4.0);
            let tone = if index == chosen { Tone::Main } else { Tone::Plain };
            if self.ui.button(("setting", key, index), place, name, tone) {
                picked = Some(index);
            }
        }
        picked
    }

    pub fn note(&mut self, text: &str) {
        let place = self.rest.take_top(ROW);
        self.ui.draw.label(place, text, Theme::SMALL, Theme::soft(), 0.0);
    }
}

fn project(form: &mut Form, work: &mut Work) {
    let settings = &work.project.settings;
    let size = numbers::<2>(settings.get("window")).unwrap_or([1280.0, 720.0]);
    let steady = settings.get("vsync").and_then(Value::as_bool) != Some(false);
    let quality = settings.get("quality").and_then(Value::as_str).unwrap_or("high");
    let quality = QUALITIES.iter().position(|known| *known == quality).unwrap_or(2);
    let (start, mut change) = (work.project.scene_name(), None);
    form.head(Icon::Play, work.t("set.game"));
    if let Some(name) = form.text("set.name", &work.project.name, "")
        && !name.trim().is_empty()
    {
        change = Some(("name", json!(name.trim())));
    }
    for (index, key) in ["set.width", "set.height"].into_iter().enumerate() {
        if let Some(side) = form.number(key, size[index], 2.0, [320.0, 7680.0]) {
            let mut size = size.map(|side| side as u32);
            size[index] = side as u32;
            change = Some(("window", json!(size)));
        }
    }
    if form.toggle("set.vsync", steady) {
        change = Some(("vsync", json!(!steady)));
    }
    let turned = settings.get("screen").and_then(Value::as_str);
    let turned = TURNED.iter().position(|known| Some(*known) == turned);
    let names = TURNED.map(|name| work.word("turned", name));
    if let Some(index) = form.choice("set.turned", &names, turned.unwrap_or(0)) {
        change = Some(("screen", json!(TURNED[index])));
    }
    let names = QUALITIES.map(|name| work.word("quality", name));
    if let Some(index) = form.choice("set.quality", &names, quality) {
        change = Some(("quality", json!(QUALITIES[index])));
    }
    let mirrors = settings.get("reflections").and_then(Value::as_str);
    let mirrors = MIRRORS.iter().position(|known| Some(*known) == mirrors);
    let names = MIRRORS.map(|name| work.word("mirrors", name));
    if let Some(index) = form.choice("set.mirrors", &names, mirrors.unwrap_or(1)) {
        change = Some(("reflections", json!(MIRRORS[index])));
    }
    let smooth = settings.get("smooth").and_then(Value::as_str);
    let smooth = SMOOTH.iter().position(|known| Some(*known) == smooth);
    let names = SMOOTH.map(|name| work.word("smooth", name));
    if let Some(index) = form.choice("set.smooth", &names, smooth.unwrap_or(2)) {
        change = Some(("smooth", json!(SMOOTH[index])));
    }
    form.note(work.t("set.smooth.hint"));
    let traced = settings.get("light").and_then(Value::as_str) == Some("traced");
    let lights = LIGHTS.map(|name| work.word("light", name));
    if let Some(index) = form.choice("set.light", &lights, usize::from(traced)) {
        change = Some(("light", json!(LIGHTS[index])));
    }
    if traced {
        match work.light.as_str() {
            "traced" => form.note(work.t("set.light.hint")),
            _ if work.light_trouble.is_empty() => form.note(work.t("set.light.coming")),
            _ => form.note(&format!(
                "{}: {}",
                work.t("set.light.refused"),
                work.light_trouble
            )),
        }
        let known = settings.get("upscaler").and_then(Value::as_str);
        let known = UPSCALERS.iter().position(|own| Some(*own) == known);
        let names = UPSCALERS.map(|name| work.word("upscaler", name));
        if let Some(index) = form.choice("set.upscaler", &names, known.unwrap_or(0)) {
            change = Some(("upscaler", json!(UPSCALERS[index])));
        }
        form.note(work.t("set.upscaler.hint"));
    }
    let row = form.row("set.start");
    form.ui.draw.label(row, &start, Theme::SIZE, Theme::text(), 0.0);
    form.note(work.t("set.start.hint"));
    if let Some((name, value)) = change {
        work.set_project(name, value);
    }
}

pub fn show(ui: &mut Ui, work: &mut Work) {
    let Some(page) = work.settings else { return };
    let usual = ui
        .screen
        .middle(880f32.min(ui.screen.w - 30.0), 664f32.min(ui.screen.h - 30.0));
    let place = ui.sheet_now("settings", usual);
    let away = ui.pressed() && !place.contains(ui.pointer.at) && work.menu.is_none();
    ui.open_modal(place);
    ui.draw.fill(ui.screen, 0.0, [0, 0, 0, 110]);
    ui.draw.shadow(place, 12.0, 24.0);
    ui.draw.fill(place, 12.0, Theme::panel());
    ui.draw.frame(place, 12.0, 1.0, Theme::edge());
    let mut rest = place.inset(24.0, 18.0);
    let mut head = rest.take_top(32.0);
    let shut = ui.icon_button(
        "settings-close",
        head.take_right(30.0),
        Icon::Cross,
        Tone::Quiet,
        "",
    );
    let pages = [
        (Page::Project, "tab.project"),
        (Page::Export, "tab.export"),
        (Page::Import, "tab.import"),
        (Page::Render, "tab.render"),
        (Page::Keys, "tab.keys"),
        (Page::Headset, "tab.headset"),
        (Page::Editor, "tab.editor"),
    ];
    let pages = pages
        .into_iter()
        .filter(|(kind, _)| *kind != Page::Import || page == Page::Import);
    for (kind, key) in pages {
        let text = work.t(key);
        let wide = ui.sign_width(text);
        let icon = match kind {
            Page::Project => Icon::Sliders,
            Page::Export => Icon::Export,
            Page::Import => Icon::Picture,
            Page::Render => Icon::Camera,
            Page::Headset => Icon::Goggles,
            Page::Keys => Icon::Button,
            Page::Editor => Icon::Gear,
        };
        let tone = if kind == page { Tone::Main } else { Tone::Quiet };
        if ui.sign_button(("settings-page", key), head.take_left(wide), icon, text, tone) {
            ui.stop_typing();
            work.settings = Some(kind);
        }
        head.take_left(6.0);
    }
    rest.take_top(8.0);
    let language = work.language;
    let mut form = Form { ui, rest, language };
    match page {
        Page::Project => project(&mut form, work),
        Page::Export => crate::parcel::export(&mut form, work),
        Page::Import => crate::parcel::import(&mut form, work),
        Page::Render => crate::rendering::page(&mut form, work),
        Page::Headset => crate::goggles::page(&mut form, work),
        Page::Keys => crate::binding::page(&mut form, work),
        Page::Editor => {
            let view = form.rest;
            let tall = form.ui.scrolled("settings-tall").max(view.h);
            let offset = form.ui.scroll("settings-editor", view, tall);
            form.ui.draw.push_clip(view);
            form.rest = Rect::new(view.x, view.y - offset, view.w - 12.0, 4000.0);
            let top = form.rest.y;
            let next = own::page(&mut form, &mut work.prefs);
            work.speak = work.speak.or(next);
            crate::rooms::section(&mut form, work);
            let used = form.rest.y - top;
            form.ui.draw.pop_clip();
            form.ui.scroll_to("settings-tall", used);
        }
    }
    if shut || away || (!ui.is_typing() && ui.take(Typed::Escape)) {
        ui.stop_typing();
        work.settings = None;
    }
    ui.sheet("settings", usual, [480.0, 360.0]);
    ui.grip("settings", Rect::new(place.x, place.y, place.w, 50.0), place);
    ui.close_modal();
}

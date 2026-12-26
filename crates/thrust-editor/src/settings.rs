use crate::home::Prefs;
use crate::words::Language;
use crate::work::{Act, Work};
use serde_json::{Value, json};
use thrust_ui::{Icon, Rect, Theme, Tone, Typed, Ui};
use thrust_wire::numbers;

const ROW: f32 = 36.0;
const LIGHTS: [&str; 2] = ["plain", "traced"];
const QUALITIES: [&str; 4] = ["low", "medium", "high", "ultra"];
const SCALES: [f32; 5] = [0.85, 1.0, 1.15, 1.3, 1.5];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Project,
    Export,
    Import,
    Render,
    Headset,
    Editor,
}

pub(crate) struct Form<'a> {
    pub ui: &'a mut Ui,
    pub rest: Rect,
}

impl Form<'_> {
    pub fn row(&mut self, title: &str) -> Rect {
        let mut row = self.rest.take_top(ROW).inset(0.0, 3.0);
        let label = row.take_left(row.w * 0.46);
        self.ui.draw.label(label, title, Theme::SIZE, Theme::SOFT, 0.0);
        row
    }

    pub fn head(&mut self, icon: Icon, title: &str) {
        let mut row = self.rest.take_top(32.0);
        let mark = row.take_left(14.0);
        self.ui.icon(icon, mark.center(), 13.0, Theme::ACCENT);
        row.take_left(8.0);
        self.ui.draw.label(row, title, Theme::SMALL, Theme::ACCENT, 0.0);
    }

    pub fn number(&mut self, title: &str, value: f32, step: f64, [low, high]: [f32; 2]) -> Option<f32> {
        let row = self.row(title);
        let place = Rect::new(row.x, row.y, 110.0, row.h);
        let next = self
            .ui
            .number(("setting", title), place, f64::from(value), step, None)?;
        Some((next as f32).clamp(low, high))
    }

    pub fn toggle(&mut self, title: &str, on: bool) -> bool {
        let row = self.row(title);
        self.ui.toggle(("setting", title), row, on)
    }

    pub fn text(&mut self, title: &str, value: &str, hint: &str) -> Option<String> {
        let row = self.row(title);
        self.ui.text_field(("setting", title), row, value, hint)
    }

    pub fn choice(&mut self, title: &str, names: &[String], chosen: usize) -> Option<usize> {
        let row = self.row(title);
        let wide = (row.w / names.len() as f32).min(110.0);
        let mut picked = None;
        for (index, name) in names.iter().enumerate() {
            let place = Rect::new(row.x + index as f32 * wide, row.y, wide - 4.0, row.h);
            let tone = if index == chosen { Tone::Main } else { Tone::Plain };
            if self.ui.button(("setting", title, index), place, name, tone) {
                picked = Some(index);
            }
        }
        picked
    }

    pub fn pick(&mut self, title: &str, names: &[String], chosen: usize) -> Option<usize> {
        let mut row = self.row(title);
        let (left, whole) = (row.x, row.w);
        let mut picked = None;
        for (index, name) in names.iter().enumerate() {
            let wide = (self.ui.draw.width(name, Theme::SIZE) + 22.0).min(whole);
            if wide > row.w && row.w < whole {
                let next = self.rest.take_top(ROW);
                row = Rect::new(left, next.y + 2.0, whole, row.h);
            }
            let place = row.take_left(wide);
            row.take_left(4.0);
            let tone = if index == chosen { Tone::Main } else { Tone::Plain };
            if self.ui.button(("setting", title, index), place, name, tone) {
                picked = Some(index);
            }
        }
        picked
    }

    pub fn note(&mut self, text: &str) {
        let place = self.rest.take_top(ROW);
        self.ui.draw.label(place, text, Theme::SMALL, Theme::FAINT, 0.0);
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
    if let Some(name) = form.text(work.t("set.name"), &work.project.name, "")
        && !name.trim().is_empty()
    {
        change = Some(("name", json!(name.trim())));
    }
    for (index, key) in ["set.width", "set.height"].into_iter().enumerate() {
        if let Some(side) = form.number(work.t(key), size[index], 2.0, [320.0, 7680.0]) {
            let mut size = size.map(|side| side as u32);
            size[index] = side as u32;
            change = Some(("window", json!(size)));
        }
    }
    if form.toggle(work.t("set.vsync"), steady) {
        change = Some(("vsync", json!(!steady)));
    }
    let names = QUALITIES.map(|name| work.word("quality", name));
    if let Some(index) = form.choice(work.t("set.quality"), &names, quality) {
        change = Some(("quality", json!(QUALITIES[index])));
    }
    let traced = settings.get("light").and_then(Value::as_str) == Some("traced");
    let lights = LIGHTS.map(|name| work.word("light", name));
    if let Some(index) = form.choice(work.t("set.light"), &lights, usize::from(traced)) {
        change = Some(("light", json!(LIGHTS[index])));
    }
    if traced {
        form.note(work.t("set.light.hint"));
    }
    let row = form.row(work.t("set.start"));
    form.ui.draw.label(row, &start, Theme::SIZE, Theme::TEXT, 0.0);
    form.note(work.t("set.start.hint"));
    if let Some((name, value)) = change {
        work.set_project(name, value);
    }
}

fn editor(form: &mut Form, work: &mut Work) {
    let mut prefs: Prefs = work.prefs.clone();
    form.head(Icon::Paint, work.t("set.look"));
    let languages = ["English".to_owned(), "Русский".to_owned()];
    let own = usize::from(work.language == Language::Russian);
    if let Some(index) = form.choice(work.t("set.language"), &languages, own)
        && index != own
    {
        work.act(Act::Language);
    }
    let names = SCALES.map(|scale| format!("{:.0}%", scale * 100.0));
    let near = SCALES.iter().position(|scale| (scale - prefs.scale).abs() < 0.01);
    if let Some(index) = form.choice(work.t("set.scale"), &names, near.unwrap_or(9)) {
        prefs.scale = SCALES[index];
    }
    form.head(Icon::Film, work.t("set.scene"));
    if let Some(fly) = form.number(work.t("set.fly"), prefs.fly, 0.05, [0.5, 200.0]) {
        prefs.fly = fly;
    }
    if form.toggle(work.t("set.snap"), prefs.snap) {
        prefs.snap = !prefs.snap;
    }
    for (index, key) in ["set.snap.move", "set.snap.turn", "set.snap.size"]
        .into_iter()
        .enumerate()
    {
        let most = if index == 1 { 90.0 } else { 100.0 };
        if let Some(step) = form.number(work.t(key), prefs.steps[index], 0.05, [0.01, most]) {
            prefs.steps[index] = step;
        }
    }
    if form.toggle(work.t("set.grid"), prefs.grid) {
        prefs.grid = !prefs.grid;
    }
    if form.toggle(work.t("set.blender"), prefs.blender) {
        prefs.blender = !prefs.blender;
    }
    form.head(Icon::Code, work.t("set.files"));
    if form.toggle(work.t("set.autosave"), prefs.autosave) {
        prefs.autosave = !prefs.autosave;
    }
    if form.toggle(work.t("set.hints"), prefs.hints) {
        prefs.hints = !prefs.hints;
    }
    if let Some(code) = form.text(work.t("set.code"), &prefs.code, work.t("set.code.hint")) {
        prefs.code = code.trim().to_owned();
    }
    if let Some(letters) = form.number(work.t("set.letters"), prefs.letters, 0.05, [9.0, 28.0]) {
        prefs.letters = letters.round();
    }
    work.prefs = prefs;
}

pub fn show(ui: &mut Ui, work: &mut Work) {
    let Some(page) = work.settings else { return };
    let usual = ui
        .screen
        .middle(770f32.min(ui.screen.w - 30.0), 664f32.min(ui.screen.h - 30.0));
    let place = ui.sheet_now("settings", usual);
    let away = ui.pressed() && !place.contains(ui.pointer.at) && work.menu.is_none();
    ui.open_modal(place);
    ui.draw.fill(ui.screen, 0.0, [0, 0, 0, 110]);
    ui.draw.shadow(place, 12.0, 24.0);
    ui.draw.fill(place, 12.0, Theme::PANEL);
    ui.draw.frame(place, 12.0, 1.0, Theme::EDGE);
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
        (Page::Project, "set.project"),
        (Page::Export, "set.export"),
        (Page::Import, "set.import"),
        (Page::Render, "set.render"),
        (Page::Headset, "set.headset"),
        (Page::Editor, "set.editor"),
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
    let mut form = Form { ui, rest };
    match page {
        Page::Project => project(&mut form, work),
        Page::Export => crate::parcel::export(&mut form, work),
        Page::Import => crate::parcel::import(&mut form, work),
        Page::Render => crate::rendering::page(&mut form, work),
        Page::Headset => crate::goggles::page(&mut form, work),
        Page::Editor => editor(&mut form, work),
    }
    if shut || away || (!ui.is_typing() && ui.take(Typed::Escape)) {
        ui.stop_typing();
        work.settings = None;
    }
    ui.sheet("settings", usual, [480.0, 360.0]);
    ui.grip("settings", Rect::new(place.x, place.y, place.w, 50.0), place);
    ui.close_modal();
}

use super::{Form, SCALES};
use crate::colors::Form as Shades;
use crate::home::Prefs;
use crate::words::{Language, find};
use thrust_ui::{ACCENTS, Icon, Rect, Theme, Tone, Typed, Ui};

fn themes(form: &mut Form, prefs: &mut Prefs) {
    let whole = form.rest.take_top(66.0);
    let names: Vec<_> = Theme::names().collect();
    let wide = whole.w / names.len() as f32;
    for (index, name) in names.into_iter().enumerate() {
        let place = Rect::new(whole.x + index as f32 * wide, whole.y + 2.0, wide - 6.0, 58.0);
        let held = form.ui.touch(thrust_ui::id(("theme", name)), place);
        let [panel, raised, text] = Theme::sample(name);
        form.ui.draw.fill(place, Theme::RADIUS, panel);
        let line = |row: f32, share: f32| {
            Rect::new(
                place.x + 10.0,
                place.y + 10.0 + row * 9.0,
                (place.w - 20.0) * share,
                4.0,
            )
        };
        form.ui.draw.fill(line(0.0, 0.4), 2.0, Theme::accent());
        form.ui.draw.fill(line(1.0, 1.0), 2.0, raised);
        let label = Rect::new(place.x, place.y + 30.0, place.w, 24.0);
        let title = form.say(&format!("theme.{name}")).to_owned();
        form.ui.draw.label(label, &title, 11.0, text, 0.5);
        let (thick, ink) = if prefs.theme == name {
            (2.0, Theme::accent())
        } else if held.over {
            (1.0, Theme::soft())
        } else {
            (1.0, Theme::edge())
        };
        form.ui.draw.frame(place, Theme::RADIUS, thick, ink);
        if held.clicked {
            name.clone_into(&mut prefs.theme);
        }
    }
}

fn accents(form: &mut Form, prefs: &mut Prefs) {
    let mut row = form.row("set.accent");
    for (name, color) in ACCENTS {
        let place = row.take_left(34.0);
        let held = form.ui.touch(thrust_ui::id(("accent", name)), place);
        let center = place.center();
        if prefs.accent == name {
            form.ui.draw.dot(center, 12.0, Theme::text());
            form.ui.draw.dot(center, 10.0, Theme::panel());
        }
        form.ui.draw.dot(center, if held.over { 9.0 } else { 8.0 }, color);
        if held.clicked {
            name.clone_into(&mut prefs.accent);
        }
    }
}

pub fn page(form: &mut Form, prefs: &mut Prefs) -> Option<Language> {
    let mut next = None;
    form.head(Icon::Paint, form.say("set.look"));
    let languages = Language::ALL.map(|(.., name)| name.to_owned());
    let own = Language::ALL.iter().position(|(own, ..)| *own == form.language);
    let own = own.unwrap_or(0);
    if let Some(index) = form.choice("set.language", &languages, own)
        && index != own
    {
        next = Some(Language::ALL[index].0);
    }
    themes(form, prefs);
    accents(form, prefs);
    let names = SCALES.map(|scale| format!("{:.0}%", scale * 100.0));
    let near = SCALES.iter().position(|scale| (scale - prefs.scale).abs() < 0.01);
    if let Some(index) = form.pick("set.scale", &names, near.unwrap_or(99)) {
        prefs.scale = SCALES[index];
    }
    let forms = Shades::ALL.map(|(.., title)| title.to_owned());
    let own = Shades::of(&prefs.color);
    let own = Shades::ALL.iter().position(|(form, ..)| *form == own);
    if let Some(index) = form.choice("set.color", &forms, own.unwrap_or(0)) {
        Shades::ALL[index].1.clone_into(&mut prefs.color);
    }
    form.head(Icon::Film, form.say("set.scene"));
    if let Some(fly) = form.number("set.fly", prefs.fly, 0.05, [0.5, 200.0]) {
        prefs.fly = fly;
    }
    if form.toggle("set.snap", prefs.snap) {
        prefs.snap = !prefs.snap;
    }
    for (index, key) in ["set.snap.move", "set.snap.turn", "set.snap.size"]
        .into_iter()
        .enumerate()
    {
        let most = if index == 1 { 90.0 } else { 100.0 };
        if let Some(step) = form.number(key, prefs.steps[index], 0.05, [0.01, most]) {
            prefs.steps[index] = step;
        }
    }
    if form.toggle("set.grid", prefs.grid) {
        prefs.grid = !prefs.grid;
    }
    if form.toggle("set.blender", prefs.blender) {
        prefs.blender = !prefs.blender;
    }
    form.head(Icon::Code, form.say("set.files"));
    if form.toggle("set.autosave", prefs.autosave) {
        prefs.autosave = !prefs.autosave;
    }
    if form.toggle("set.ends", prefs.ends) {
        prefs.ends = !prefs.ends;
    }
    if form.toggle("set.hints", prefs.hints) {
        prefs.hints = !prefs.hints;
    }
    if let Some(code) = form.text("set.code", &prefs.code, form.say("set.code.hint")) {
        prefs.code = code.trim().to_owned();
    }
    if let Some(letters) = form.number("set.letters", prefs.letters, 0.05, [9.0, 28.0]) {
        prefs.letters = letters.round();
    }
    next
}

pub fn window(ui: &mut Ui, language: Language, prefs: &mut Prefs) -> (bool, Option<Language>) {
    let usual = ui
        .screen
        .middle(720f32.min(ui.screen.w - 30.0), 664f32.min(ui.screen.h - 30.0));
    let place = ui.sheet_now("settings-own", usual);
    let away = ui.pressed() && !place.contains(ui.pointer.at);
    ui.open_modal(place);
    ui.draw.fill(ui.screen, 0.0, [0, 0, 0, 110]);
    ui.draw.shadow(place, 12.0, 24.0);
    ui.draw.fill(place, 12.0, Theme::panel());
    ui.draw.frame(place, 12.0, 1.0, Theme::edge());
    let mut rest = place.inset(24.0, 18.0);
    let mut head = rest.take_top(32.0);
    let cross = head.take_right(30.0);
    let shut = ui.icon_button("settings-close", cross, Icon::Cross, Tone::Quiet, "");
    let title = find(language, "set.editor").unwrap_or_default();
    ui.draw.label(head, title, 15.0, Theme::text(), 0.0);
    rest.take_top(8.0);
    let tall = ui.scrolled("settings-own-tall").max(rest.h);
    let offset = ui.scroll("settings-own-page", rest, tall);
    ui.draw.push_clip(rest);
    let inner = Rect::new(rest.x, rest.y - offset, rest.w - 12.0, 4000.0);
    let mut form = Form {
        ui,
        rest: inner,
        language,
    };
    let next = page(&mut form, prefs);
    let used = form.rest.y - inner.y;
    ui.draw.pop_clip();
    ui.scroll_to("settings-own-tall", used);
    let shut = shut || away || (!ui.is_typing() && ui.take(Typed::Escape));
    if shut {
        ui.stop_typing();
    }
    ui.sheet("settings-own", usual, [420.0, 320.0]);
    ui.grip("settings-own", Rect::new(place.x, place.y, place.w, 50.0), place);
    ui.close_modal();
    (shut, next)
}

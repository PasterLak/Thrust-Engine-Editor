mod fresh;
mod shelf;

pub use shelf::{COVER, keep_cover};

use crate::home::Home;
use crate::launch;
use crate::thumbs::Thumbs;
use crate::words::{Language, find};
use fresh::Fresh;
use serde_json::Value;
use shelf::{Found, Kind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id, with_alpha};

const CARD: f32 = 252.0;
const GAP: f32 = 16.0;
const BELOW: f32 = 62.0;

#[derive(Clone, Default)]
pub enum Preparing {
    #[default]
    Ready,
    Busy(String, u32),
    Failed(String),
}

#[derive(Default)]
pub struct Start {
    path: String,
    sought: String,
    found: Option<Vec<Found>>,
    search: Option<Receiver<Vec<Found>>>,
    making: Option<bool>,
    fresh: Fresh,
    pub thumbs: Option<Thumbs>,
    pub sdk: Preparing,
    pub aside: Option<String>,
    pub warming: bool,
    pub trouble: Option<String>,
}

pub enum Wish {
    Create(PathBuf, String, &'static str, Value),
    Language,
    Settings,
    Theme,
    Open(PathBuf),
}

pub fn ink_of(kind: Kind) -> thrust_ui::Color {
    match kind {
        Kind::Space => Theme::AXES[2],
        Kind::Flat => Theme::live(),
        Kind::Headset => Theme::accent(),
        Kind::Code => Theme::soft(),
    }
}

fn icon_of(kind: Kind) -> Icon {
    match kind {
        Kind::Space => Icon::Box,
        Kind::Flat => Icon::Picture,
        Kind::Headset => Icon::Goggles,
        Kind::Code => Icon::Code,
    }
}

fn age(language: Language, days: Option<u64>) -> String {
    let t = |key: &'static str| find(language, key).unwrap_or(key);
    match days {
        None => String::new(),
        Some(0) => t("start.today").to_owned(),
        Some(1) => t("start.yesterday").to_owned(),
        Some(days @ 2..=59) => t("start.days").replace('#', &days.to_string()),
        Some(days) => t("start.months").replace('#', &(days / 30).to_string()),
    }
}

pub(crate) fn columns(wide: f32) -> (usize, f32) {
    let count = ((wide + GAP) / (CARD + GAP)).floor().max(1.0);
    (count as usize, (wide - GAP * (count - 1.0)) / count)
}

pub(crate) fn cover(ui: &mut Ui, thumbs: Option<&mut Thumbs>, file: Option<&Path>, place: Rect, icon: Icon) {
    ui.draw.fill(place, Theme::RADIUS, Theme::field());
    let shown = file.zip(thumbs).is_some_and(|(file, thumbs)| {
        let cells = thumbs.cover(file);
        let ready = cells.iter().all(Option::is_some);
        for (index, cell) in cells.into_iter().enumerate().filter(|_| ready) {
            let (wide, high) = (place.w / 3.0, place.h / 2.0);
            let at = [(index % 3) as f32 * wide, (index / 3) as f32 * high];
            let part = Rect::new(place.x + at[0], place.y + at[1], wide, high);
            ui.draw
                .thumb_part(part, cell.unwrap_or_default(), Thumbs::COVER_PART);
        }
        ready
    });
    if !shown {
        ui.icon(icon, place.center(), 34.0, with_alpha(Theme::faint(), 150));
    }
}

fn badge(ui: &mut Ui, right: f32, y: f32, text: &str, ink: thrust_ui::Color) {
    let wide = ui.draw.width(text, 11.0) + 16.0;
    let place = Rect::new(right - wide, y, wide, 20.0);
    ui.draw.fill(place, 10.0, with_alpha(Theme::ground(), 225));
    ui.draw.label(place, text, 11.0, ink, 0.5);
}

impl Start {
    pub fn again(&mut self) {
        (self.found, self.search, self.thumbs, self.making) = (None, None, None, None);
    }

    pub fn poll(&mut self, home: &Home) -> bool {
        if self.found.is_none() && self.search.is_none() {
            self.search = Some(shelf::look(
                home.projects.clone(),
                home.recent.clone(),
                home.hidden.clone(),
            ));
        }
        if self.thumbs.is_none() {
            self.thumbs = Thumbs::new().ok();
        }
        let mut news = self.thumbs.as_mut().is_some_and(Thumbs::poll);
        if let Some(found) = self.search.as_ref().and_then(|search| search.try_recv().ok()) {
            (self.found, self.search) = (Some(found), None);
            news = true;
        }
        news
    }

    pub fn show(&mut self, ui: &mut Ui, home: &mut Home) -> Option<Wish> {
        let language = home.language;
        let t = |key: &'static str| find(language, key).unwrap_or(key);
        ui.draw.fill(ui.screen, 0.0, Theme::ground());
        let none = self.found.as_ref().is_some_and(Vec::is_empty);
        let making = self.making.unwrap_or(none);
        let mut wish = None;
        let mut page = ui
            .screen
            .middle(1120f32.min(ui.screen.w - 48.0), ui.screen.h - 32.0);
        let mut head = page.take_top(56.0);
        let y = head.center()[1];
        let mark = [
            [head.x, y + 13.0],
            [head.x + 14.0, y - 14.0],
            [head.x + 28.0, y + 13.0],
        ];
        ui.draw.triangle(mark, Theme::accent());
        ui.draw
            .text(t("start.title"), [head.x + 42.0, y + 9.0], 26.0, Theme::text());
        let speech = t("start.language");
        let place = head.take_right(ui.sign_width(speech)).inset(0.0, 13.0);
        if ui.sign_button("speech", place, Icon::Globe, speech, Tone::Quiet) {
            wish = Some(Wish::Language);
        }
        let place = head.take_right(38.0).inset(3.0, 13.0);
        if ui.icon_button("theme", place, Icon::Paint, Tone::Quiet, t("start.theme")) {
            wish = Some(Wish::Theme);
        }
        let place = head.take_right(38.0).inset(3.0, 13.0);
        if ui.icon_button(
            "start-settings",
            place,
            Icon::Gear,
            Tone::Quiet,
            &format!("{}  Ctrl+,", t("set.editor")),
        ) {
            wish = Some(Wish::Settings);
        }
        page.take_top(10.0);
        let line = page.take_bottom(24.0);
        self.status(ui, line, language);
        page.take_bottom(8.0);
        let mut tabs = page.take_top(36.0);
        let list = [
            (false, "start.recent", Icon::Folder),
            (true, "start.new", Icon::Plus),
        ];
        for (own, key, icon) in list {
            let place = tabs.take_left(ui.sign_width(t(key)) + 8.0);
            tabs.take_left(6.0);
            let tone = if own == making { Tone::Main } else { Tone::Plain };
            if ui.sign_button(("start-tab", key), place, icon, t(key), tone) {
                ui.stop_typing();
                self.making = Some(own);
            }
        }
        if !making {
            let place = tabs.take_right(tabs.w.min(260.0));
            if let Some(sought) = ui.text_field("start-seek", place, &self.sought, t("start.seek")) {
                self.sought = sought;
            }
            if let Some(sought) = ui.typed_in("start-seek") {
                sought.clone_into(&mut self.sought);
            }
        }
        page.take_top(16.0);
        if making {
            let folder = home.projects.clone();
            let made = self
                .fresh
                .show(ui, home, self.thumbs.as_mut(), page, self.trouble.as_deref());
            if home.projects != folder {
                (self.found, self.search) = (None, None);
            }
            return made.or(wish);
        }
        self.projects(ui, home, page).or(wish)
    }

    fn status(&mut self, ui: &mut Ui, line: Rect, language: Language) {
        let t = |key: &'static str| find(language, key).unwrap_or(key);
        let (ink, text) = match &self.sdk {
            Preparing::Ready if self.warming => (Theme::warn(), t("sdk.warming").to_owned()),
            Preparing::Ready => match &self.aside {
                Some(name) => (Theme::live(), format!("{}  {name}", t("sdk.aside"))),
                None => (Theme::live(), t("sdk.ready").to_owned()),
            },
            Preparing::Busy(name, count) => (Theme::warn(), format!("{}  {count}  {name}", t("sdk.busy"))),
            Preparing::Failed(text) => (Theme::bad(), format!("{}: {text}", t("sdk.failed"))),
        };
        ui.draw.dot([line.x + 5.0, line.center()[1]], 4.0, ink);
        let mut words = line;
        words.take_left(16.0);
        ui.draw.label(words, &text, Theme::SMALL, Theme::soft(), 0.0);
    }

    fn projects(&mut self, ui: &mut Ui, home: &mut Home, mut page: Rect) -> Option<Wish> {
        let language = home.language;
        let t = |key: &'static str| find(language, key).unwrap_or(key);
        let mut wish = None;
        let path = page.take_bottom(34.0);
        if let Some(path) = ui.text_field("open-path", path, &self.path, t("start.open")) {
            self.path.clone_from(&path);
            wish = Some(Wish::Open(PathBuf::from(path)));
        }
        page.take_bottom(12.0);
        if let Some(trouble) = &self.trouble {
            ui.draw
                .label(page.take_bottom(24.0), trouble, Theme::SMALL, Theme::bad(), 0.0);
        }
        let Some(found) = &self.found else { return wish };
        let sought = self.sought.trim().to_lowercase();
        let fits = |one: &&Found| sought.is_empty() || one.name.to_lowercase().contains(sought.as_str());
        let shown: Vec<_> = found.iter().filter(fits).collect();
        if shown.is_empty() {
            let key = if found.is_empty() {
                "start.none"
            } else {
                "start.unknown"
            };
            ui.draw
                .label(page.take_top(60.0), t(key), Theme::SIZE, Theme::faint(), 0.5);
            return wish;
        }
        let measure = |width: f32| {
            let (count, wide) = columns(width);
            let high = wide * 9.0 / 16.0 + BELOW;
            let whole = shown.len().div_ceil(count) as f32 * (high + GAP);
            (count, wide, high, whole)
        };
        let mut sizes = measure(page.w);
        if sizes.3 > page.h {
            sizes = measure(page.w - 12.0);
        }
        let (count, wide, high, whole) = sizes;
        let offset = ui.scroll("projects", page, whole);
        let mut hide = None;
        ui.draw.push_clip(page);
        for (index, one) in shown.into_iter().enumerate() {
            let at = [
                page.x + (index % count) as f32 * (wide + GAP),
                page.y + (index / count) as f32 * (high + GAP) - offset,
            ];
            let card = Rect::new(at[0], at[1], wide, high);
            if card.bottom() < page.y || card.y > page.bottom() {
                continue;
            }
            let held = ui.touch(id(("project", &one.path)), card);
            let over = ui.over(card) && page.contains(ui.pointer.at);
            let glow = ui.glow(id(("project-glow", &one.path)), over);
            let ground = thrust_ui::mix(Theme::panel(), Theme::raised(), glow);
            ui.draw.fill(card, 9.0, ground);
            let mut inner = card.inset(6.0, 6.0);
            let top = inner.take_top(wide * 9.0 / 16.0 - 8.0);
            cover(
                ui,
                self.thumbs.as_mut(),
                one.cover.as_deref(),
                top,
                icon_of(one.kind),
            );
            badge(
                ui,
                top.right() - 7.0,
                top.y + 7.0,
                t(one.kind.word()),
                ink_of(one.kind),
            );
            if over {
                ui.draw.frame(card, 9.0, 1.5, Theme::accent());
            }
            let mut words = inner.inset(6.0, 5.0);
            let mut line = words.take_top(22.0);
            let mut used = false;
            if over {
                let place = line.take_right(26.0);
                if ui.icon_button(("hide", index), place, Icon::Cross, Tone::Quiet, t("start.hide")) {
                    (hide, used) = (Some(one.path.clone()), true);
                }
                let place = line.take_right(26.0);
                if ui.icon_button(
                    ("folder", index),
                    place,
                    Icon::Folder,
                    Tone::Quiet,
                    t("start.show"),
                ) {
                    launch::folder(&one.path);
                    used = true;
                }
            }
            ui.draw.label(line, &one.name, 15.0, Theme::text(), 0.0);
            let when = age(language, one.days);
            let place = words.take_right(ui.draw.width(&when, 11.0) + 4.0);
            ui.draw.label(place, &when, 11.0, Theme::faint(), 1.0);
            ui.draw
                .label(words, &one.tongues.join(" · "), 11.0, Theme::soft(), 0.0);
            ui.tooltip(held, card, &one.path.to_string_lossy());
            if held.clicked && !used {
                wish = Some(Wish::Open(one.path.clone()));
            }
        }
        ui.draw.pop_clip();
        if let Some(path) = hide {
            home.hide(path.clone());
            if let Some(found) = &mut self.found {
                found.retain(|one| one.path != path);
            }
        }
        wish
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fill_the_width() {
        assert_eq!(columns(100.0).0, 1);
        let (count, wide) = columns(1100.0);
        assert_eq!(count, 4);
        assert!((wide * 4.0 + GAP * 3.0 - 1100.0).abs() < 0.01);
    }

    #[test]
    fn ages_are_told_in_words() {
        assert_eq!(age(Language::English, Some(0)), "today");
        assert_eq!(age(Language::English, Some(5)), "5 days ago");
        assert_eq!(age(Language::English, Some(90)), "3 months ago");
        assert!(age(Language::English, None).is_empty());
    }
}

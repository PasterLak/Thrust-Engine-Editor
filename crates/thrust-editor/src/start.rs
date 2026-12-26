use crate::code::is_code;
use crate::home::Home;
use crate::project::{Project, TEMPLATES, change_light, light_of};
use crate::settings::LIGHTS;
use crate::signs;
use crate::words::find;
use std::path::PathBuf;
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id};

#[derive(Clone, Default)]
pub enum Preparing {
    #[default]
    Ready,
    Busy(String, u32),
    Failed(String),
}

#[derive(Default)]
pub struct Start {
    name: String,
    path: String,
    found: Vec<Found>,
    traced: bool,
    looked: bool,
    template: usize,
    pub sdk: Preparing,
    pub trouble: Option<String>,
}

struct Found {
    path: PathBuf,
    name: String,
    light: Option<&'static str>,
}

pub enum Wish {
    Create(PathBuf, String, &'static str, &'static str),
    Language,
    Open(PathBuf),
}

fn word_of(light: &str) -> &'static str {
    if light == LIGHTS[1] {
        "light.traced"
    } else {
        "light.plain"
    }
}

impl Start {
    fn look(&mut self, home: &Home) {
        self.looked = true;
        let inside = std::fs::read_dir(&home.projects).into_iter().flatten().flatten();
        let mut paths = home.recent.clone();
        for path in inside.map(|entry| entry.path()) {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        let known = paths
            .into_iter()
            .filter(|path| Project::is_here(path) || is_code(path));
        self.found = known
            .map(|path| {
                let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
                Found {
                    light: light_of(&path),
                    name: name.unwrap_or_default(),
                    path,
                }
            })
            .collect();
    }

    pub fn show(&mut self, ui: &mut Ui, home: &mut Home) -> Option<Wish> {
        if !self.looked {
            self.look(home);
        }
        let language = home.language;
        let t = |key: &'static str| find(language, key).unwrap_or(key);
        ui.draw.fill(ui.screen, 0.0, Theme::GROUND);
        let mut wish = None;
        let mut page = ui
            .screen
            .middle(880f32.min(ui.screen.w - 40.0), 780f32.min(ui.screen.h - 20.0));
        let title = page.take_top(64.0);
        let y = title.center()[1];
        let mark = [
            [title.x, y + 14.0],
            [title.x + 15.0, y - 16.0],
            [title.x + 30.0, y + 14.0],
        ];
        ui.draw.triangle(mark, Theme::ACCENT);
        ui.draw
            .text(t("start.title"), [title.x + 44.0, y + 10.0], 30.0, Theme::TEXT);
        page.take_top(12.0);
        let mut left = page.take_left(page.w * 0.44);
        page.take_left(24.0);
        ui.draw.fill(left, 12.0, Theme::PANEL);
        ui.draw.fill(page, 12.0, Theme::PANEL);
        left = left.inset(20.0, 18.0);
        ui.draw
            .label(left.take_top(28.0), t("start.new"), 17.0, Theme::TEXT, 0.0);
        left.take_top(8.0);
        ui.draw.label(
            left.take_top(20.0),
            t("start.name"),
            Theme::SMALL,
            Theme::SOFT,
            0.0,
        );
        if let Some(name) = ui.text_field("new-name", left.take_top(34.0), &self.name, "My Game") {
            self.name = name;
        }
        left.take_top(8.0);
        ui.draw.label(
            left.take_top(20.0),
            t("start.folder"),
            Theme::SMALL,
            Theme::SOFT,
            0.0,
        );
        let folder = home.projects.to_string_lossy().into_owned();
        if let Some(folder) = ui.text_field("new-folder", left.take_top(34.0), &folder, "") {
            home.projects = PathBuf::from(folder);
            self.looked = false;
        }
        left.take_top(8.0);
        ui.draw.label(
            left.take_top(20.0),
            t("set.light"),
            Theme::SMALL,
            Theme::SOFT,
            0.0,
        );
        let mut row = left.take_top(32.0);
        let wide = row.w / LIGHTS.len() as f32;
        for (index, light) in LIGHTS.into_iter().enumerate() {
            let place = row.take_left(wide);
            let place = Rect::new(place.x, place.y, place.w - 4.0, place.h);
            let tone = if usize::from(self.traced) == index {
                Tone::Main
            } else {
                Tone::Plain
            };
            if ui.button(("new-light", index), place, t(word_of(light)), tone) {
                self.traced = index == 1;
            }
        }
        left.take_top(12.0);
        let line = left.take_bottom(20.0);
        if let Some(trouble) = &self.trouble {
            ui.draw
                .label(left.take_bottom(24.0), trouble, Theme::SMALL, Theme::BAD, 0.0);
        }
        left.take_bottom(10.0);
        let create = left.take_bottom(38.0);
        left.take_bottom(8.0);
        let offset = ui.scroll("templates", left, TEMPLATES.len() as f32 * 58.0);
        ui.draw.push_clip(left);
        for (index, template) in TEMPLATES.iter().enumerate() {
            let top = left.y + index as f32 * 58.0 - offset;
            let row = Rect::new(left.x, top + 3.0, left.w - 8.0, 52.0);
            let held = ui.touch(id(("template", index)), row);
            let own = index == self.template;
            let ground = if held.over { Theme::HOVER } else { Theme::RAISED };
            ui.draw.fill(row, Theme::RADIUS, ground);
            if own {
                ui.draw.frame(row, Theme::RADIUS, 1.5, Theme::ACCENT);
            }
            let mut inner = row.inset(12.0, 5.0);
            let mark = inner.take_left(26.0);
            let ink = if own { Theme::ACCENT } else { Theme::SOFT };
            ui.icon(signs::of_template(template), mark.center(), 20.0, ink);
            inner.take_left(12.0);
            let word = |end: &str| find(language, &format!("template.{template}{end}")).unwrap_or(template);
            ui.draw
                .label(inner.take_top(22.0), word(""), Theme::SIZE, Theme::TEXT, 0.0);
            ui.draw.label(inner, word(".hint"), 11.0, Theme::SOFT, 0.0);
            if held.clicked {
                self.template = index;
            }
        }
        ui.draw.pop_clip();
        let name = ui.typed_in("new-name").unwrap_or(&self.name).trim().to_owned();
        if ui.sign_button("create", create, Icon::Plus, t("start.create"), Tone::Main) {
            let name = if name.is_empty() {
                "My Game".to_owned()
            } else {
                name
            };
            wish = Some(Wish::Create(
                home.projects.clone(),
                name,
                TEMPLATES[self.template],
                LIGHTS[usize::from(self.traced)],
            ));
        }
        let (ink, text) = match &self.sdk {
            Preparing::Ready => (Theme::LIVE, t("sdk.ready").to_owned()),
            Preparing::Busy(name, count) => (Theme::WARN, format!("{}  {count}  {name}", t("sdk.busy"))),
            Preparing::Failed(text) => (Theme::BAD, format!("{}: {text}", t("sdk.failed"))),
        };
        ui.draw.dot([line.x + 5.0, line.center()[1]], 4.0, ink);
        let mut words = line;
        words.take_left(16.0);
        ui.draw.label(words, &text, Theme::SMALL, Theme::SOFT, 0.0);
        let speech = Rect::new(ui.screen.right() - 110.0, 14.0, 96.0, 30.0);
        if ui.sign_button("speech", speech, Icon::Globe, t("start.language"), Tone::Quiet) {
            wish = Some(Wish::Language);
        }
        let mut right = page.inset(20.0, 18.0);
        ui.draw
            .label(right.take_top(28.0), t("start.recent"), 17.0, Theme::TEXT, 0.0);
        right.take_top(8.0);
        let path = right.take_bottom(34.0);
        if let Some(path) = ui.text_field("open-path", path, &self.path, t("start.open")) {
            self.path.clone_from(&path);
            wish = Some(Wish::Open(PathBuf::from(path)));
        }
        right.take_bottom(10.0);
        if self.found.is_empty() {
            ui.draw
                .label(right.take_top(40.0), t("start.none"), 13.0, Theme::FAINT, 0.0);
        }
        let offset = ui.scroll("recent", right, self.found.len() as f32 * 50.0);
        ui.draw.push_clip(right);
        for (index, found) in self.found.iter_mut().enumerate() {
            let row = Rect::new(
                right.x,
                right.y + index as f32 * 50.0 - offset,
                right.w - 8.0,
                46.0,
            );
            let (mut open, mut change) = (row, None);
            if let Some(light) = found.light {
                let side = open.take_right(118.0);
                let place = Rect::new(side.x, side.y + 9.0, side.w - 10.0, side.h - 18.0);
                change = Some((place, light));
            }
            let held = ui.touch(id(("recent", index)), open);
            ui.draw.fill(
                row,
                Theme::RADIUS,
                if held.over { Theme::HOVER } else { Theme::RAISED },
            );
            let mut inner = open.inset(12.0, 4.0);
            let mark = inner.take_left(20.0);
            ui.icon(Icon::Folder, mark.center(), 17.0, Theme::ACCENT);
            inner.take_left(12.0);
            ui.draw
                .label(inner.take_top(21.0), &found.name, Theme::SIZE, Theme::TEXT, 0.0);
            ui.draw
                .label(inner, &found.path.to_string_lossy(), 11.0, Theme::FAINT, 0.0);
            if held.clicked {
                wish = Some(Wish::Open(found.path.clone()));
            }
            if let Some((place, light)) = change
                && ui.button(("recent-light", index), place, t(word_of(light)), Tone::Plain)
            {
                let next = LIGHTS[usize::from(light == LIGHTS[0])];
                match change_light(&found.path, next) {
                    Ok(()) => found.light = Some(next),
                    Err(error) => self.trouble = Some(error.message),
                }
            }
        }
        ui.draw.pop_clip();
        wish
    }
}

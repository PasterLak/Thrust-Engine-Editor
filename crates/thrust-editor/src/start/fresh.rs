use super::shelf::Kind;
use super::{Wish, columns, cover, ink_of};
use crate::home::Home;
use crate::project::templates;
use crate::settings::{Form, LIGHTS};
use crate::signs;
use crate::thumbs::Thumbs;
use crate::words::find;
use serde_json::json;
use std::path::{Path, PathBuf};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id};

const GAP: f32 = 14.0;
const SIDE: f32 = 340.0;
const TITLE: f32 = 30.0;
type Shelf = &'static [&'static str];
const KINDS: [(Kind, Shelf, Shelf); 3] = [
    (Kind::Space, &["empty", "walk"], &["hero", "isle"]),
    (
        Kind::Flat,
        &["flat", "side"],
        &["jumper", "castle", "detective", "museum", "valley"],
    ),
    (Kind::Headset, &["bare", "vr"], &[]),
];
const WINDOWS: [(&str, [u32; 2]); 3] = [
    ("1280 × 720", [1280, 720]),
    ("1920 × 1080", [1920, 1080]),
    ("2560 × 1440", [2560, 1440]),
];
const QUALITIES: [&str; 4] = ["low", "medium", "high", "ultra"];

pub struct Fresh {
    name: String,
    kind: usize,
    chosen: &'static str,
    window: usize,
    quality: usize,
    light: usize,
    full: bool,
    headset: bool,
}

impl Default for Fresh {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: 0,
            chosen: KINDS[0].1[0],
            window: 0,
            quality: 2,
            light: 0,
            full: false,
            headset: true,
        }
    }
}

fn free_name(folder: &Path, name: &str) -> String {
    let named = |number: u32| match number {
        1 => name.to_owned(),
        number => format!("{name} {number}"),
    };
    let free = (1..1000).map(named).find(|name| !folder.join(name).exists());
    free.unwrap_or_else(|| name.to_owned())
}

fn wrap(ui: &mut Ui, text: &str, wide: f32, size: f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last().map(String::as_str).unwrap_or_default();
        let longer = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if line.is_empty() || ui.draw.width(&longer, size) <= wide {
            if let Some(last) = lines.last_mut() {
                *last = longer;
            }
        } else {
            lines.push(word.to_owned());
        }
    }
    lines
}

impl Fresh {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        home: &mut Home,
        thumbs: Option<&mut Thumbs>,
        mut page: Rect,
        trouble: Option<&str>,
    ) -> Option<Wish> {
        let language = home.language;
        let t = |key: &'static str| find(language, key).unwrap_or(key);
        let side = page.take_right(SIDE.min(page.w * 0.42));
        page.take_right(20.0);
        let mut kinds = page.take_top(72.0);
        let wide = (kinds.w - GAP * 2.0) / 3.0;
        for (index, (kind, scenes, _)) in KINDS.iter().enumerate() {
            let place = kinds.take_left(wide);
            kinds.take_left(GAP);
            let own = index == self.kind;
            let held = ui.touch(id(("kind", index)), place);
            ui.draw.fill(
                place,
                9.0,
                if held.over { Theme::hover() } else { Theme::panel() },
            );
            if own {
                ui.draw.frame(place, 9.0, 1.5, Theme::accent());
            }
            let mut inner = place.inset(14.0, 12.0);
            let mark = inner.take_left(30.0);
            ui.icon(super::icon_of(*kind), mark.center(), 24.0, ink_of(*kind));
            inner.take_left(12.0);
            ui.draw
                .label(inner.take_top(26.0), t(kind.word()), 17.0, Theme::text(), 0.0);
            let hint = match kind {
                Kind::Flat => t("kind.flat.hint"),
                Kind::Headset => t("kind.headset.hint"),
                _ => t("kind.space.hint"),
            };
            ui.draw.label(inner, hint, 11.0, Theme::soft(), 0.0);
            if held.clicked {
                (self.kind, self.chosen) = (index, scenes[0]);
            }
        }
        page.take_top(GAP);
        self.templates(ui, home, thumbs, page);
        self.settings(ui, home, side, trouble)
    }

    fn templates(&mut self, ui: &mut Ui, home: &Home, mut thumbs: Option<&mut Thumbs>, page: Rect) {
        let (_, scenes, games) = KINDS[self.kind];
        let shelves = [("start.scenes", scenes), ("start.games", games)];
        let shelves = shelves.into_iter().filter(|(_, list)| !list.is_empty());
        let (count, wide) = columns(page.w - 10.0);
        let high = wide * 9.0 / 16.0 + 40.0;
        let mut whole = 0.0;
        let mut cards = Vec::new();
        let mut titles = Vec::new();
        for (title, list) in shelves {
            titles.push((title, whole));
            whole += TITLE;
            for (index, template) in list.iter().enumerate() {
                let aside = (index % count) as f32 * (wide + GAP);
                cards.push((*template, aside, whole + (index / count) as f32 * (high + GAP)));
            }
            whole += list.len().div_ceil(count) as f32 * (high + GAP);
        }
        let offset = ui.scroll(("templates", self.kind), page, whole);
        ui.draw.push_clip(page);
        for (title, down) in titles {
            let line = Rect::new(page.x, page.y + down - offset, page.w, TITLE);
            let words = find(home.language, title).unwrap_or(title);
            ui.draw.label(line, words, Theme::SIZE, Theme::soft(), 0.0);
        }
        for (template, aside, down) in cards {
            let card = Rect::new(page.x + aside, page.y + down - offset, wide, high);
            let held = ui.touch(id(("template", template)), card);
            let ground = if held.over { Theme::hover() } else { Theme::panel() };
            ui.draw.fill(card, 9.0, ground);
            let mut inner = card.inset(6.0, 6.0);
            let top = inner.take_top(wide * 9.0 / 16.0 - 8.0);
            let file = templates().join("covers").join(format!("{template}.jpg"));
            let icon = signs::of_template(template);
            cover(ui, thumbs.as_deref_mut(), Some(&file), top, icon);
            let title = find(home.language, &format!("template.{template}")).unwrap_or(template);
            ui.draw
                .label(inner.inset(6.0, 0.0), title, Theme::SIZE, Theme::text(), 0.0);
            if template == self.chosen {
                ui.draw.frame(card, 9.0, 1.5, Theme::accent());
            }
            if held.clicked {
                self.chosen = template;
            }
        }
        ui.draw.pop_clip();
    }

    fn settings(&mut self, ui: &mut Ui, home: &mut Home, side: Rect, trouble: Option<&str>) -> Option<Wish> {
        let language = home.language;
        let t = |key: &'static str| find(language, key).unwrap_or(key);
        ui.draw.fill(side, 12.0, Theme::panel());
        let mut rest = side.inset(18.0, 14.0);
        let template = self.chosen;
        let title = find(language, &format!("template.{template}")).unwrap_or(template);
        ui.draw
            .label(rest.take_top(28.0), title, 17.0, Theme::text(), 0.0);
        let hint = find(language, &format!("template.{template}.hint")).unwrap_or_default();
        for line in wrap(ui, hint, rest.w, Theme::SMALL) {
            ui.draw
                .label(rest.take_top(17.0), &line, Theme::SMALL, Theme::soft(), 0.0);
        }
        rest.take_top(8.0);
        let create = rest.take_bottom(40.0);
        rest.take_bottom(8.0);
        if let Some(trouble) = trouble {
            let lines = wrap(ui, trouble, rest.w, Theme::SMALL);
            for line in lines.iter().rev().take(3) {
                ui.draw
                    .label(rest.take_bottom(17.0), line, Theme::SMALL, Theme::bad(), 0.0);
            }
        }
        let caption = |ui: &mut Ui, rest: &mut Rect, text: &str| {
            ui.draw
                .label(rest.take_top(20.0), text, Theme::SMALL, Theme::soft(), 0.0);
        };
        caption(ui, &mut rest, t("start.name"));
        let usual = free_name(&home.projects, t("start.usual"));
        if let Some(name) = ui.text_field("new-name", rest.take_top(32.0), &self.name, &usual) {
            self.name = name;
        }
        rest.take_top(6.0);
        caption(ui, &mut rest, t("start.folder"));
        let folder = home.projects.to_string_lossy().into_owned();
        if let Some(folder) = ui.text_field("new-folder", rest.take_top(32.0), &folder, "")
            && Path::new(folder.trim()).is_absolute()
        {
            home.projects = PathBuf::from(folder.trim());
        }
        rest.take_top(8.0);
        let mut form = Form { ui, rest, language };
        if self.kind == 2 && form.toggle("vr.on", self.headset) {
            self.headset = !self.headset;
        }
        let names = QUALITIES.map(|name| {
            let key = format!("quality.{name}");
            find(language, &key).unwrap_or(name).to_owned()
        });
        if let Some(index) = form.pick("set.quality", &names, self.quality) {
            self.quality = index;
        }
        let names = LIGHTS.map(|name| {
            find(language, &format!("light.{name}"))
                .unwrap_or(name)
                .to_owned()
        });
        if let Some(index) = form.pick("set.light", &names, self.light) {
            self.light = index;
        }
        let names = WINDOWS.map(|(name, _)| name.to_owned());
        if let Some(index) = form.pick("start.window", &names, self.window) {
            self.window = index;
        }
        if form.toggle("start.full", self.full) {
            self.full = !self.full;
        }
        if form.rest.h >= 24.0 {
            form.note(t("start.later"));
        }
        let pressed = ui.sign_button("create", create, Icon::Plus, t("start.create"), Tone::Main);
        if !pressed {
            return None;
        }
        let name = ui.typed_in("new-name").unwrap_or(&self.name).trim().to_owned();
        let name = if name.is_empty() { usual } else { name };
        ui.stop_typing();
        self.name.clear();
        let mut wanted = json!({
            "window": WINDOWS[self.window].1, "quality": QUALITIES[self.quality],
            "light": LIGHTS[self.light],
        });
        if self.full {
            wanted["fullscreen"] = true.into();
        }
        if self.kind == 2 {
            wanted["vr"] = self.headset.into();
        }
        Some(Wish::Create(home.projects.clone(), name, template, wanted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_has_its_words_and_its_folder() {
        for template in KINDS
            .iter()
            .flat_map(|(_, scenes, games)| scenes.iter().chain(*games))
        {
            assert!(templates().join(template).is_dir(), "{template}");
            for end in ["", ".hint"] {
                let key = format!("template.{template}{end}");
                assert!(find(crate::words::Language::English, &key).is_some(), "{key}");
            }
        }
    }

    #[test]
    fn a_person_of_a_template_is_moved_by_a_script_of_the_project() {
        for template in KINDS
            .iter()
            .flat_map(|(_, scenes, games)| scenes.iter().chain(*games))
        {
            let root = templates().join(template);
            for scene in std::fs::read_dir(root.join("scenes")).unwrap().flatten() {
                let scene = crate::home::read(&scene.path()).unwrap();
                let things = scene["things"].as_array().unwrap().iter();
                for _ in things.filter_map(|thing| thing["parts"].get("CharacterController")) {
                    assert!(root.join("scripts/player.lua").is_file(), "{template}");
                }
            }
        }
    }

    #[test]
    fn a_free_name_is_offered() {
        let root = std::env::temp_dir().join(format!("thrust-names-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Game")).unwrap();
        assert_eq!(free_name(&root, "Game"), "Game 2");
        assert_eq!(free_name(&root, "Other"), "Other");
        std::fs::remove_dir_all(&root).unwrap();
    }
}

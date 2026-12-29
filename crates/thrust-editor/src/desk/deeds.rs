use super::view::Paper;
use super::{Desk, Page};
use crate::builder::Problem;
use crate::checks::deeds::{Deeds, Doubt, made};
use crate::signs::MINDS;
use crate::tongue::Tongue;
use crate::words::{Language, find};
use std::path::PathBuf;
use thrust_core::Result;
use thrust_ui::{Icon, Rect, Theme, Ui, with_alpha};

#[derive(Default)]
pub struct Thoughts {
    pub deeds: Deeds,
    pub round: u64,
    pub running: Option<(PathBuf, u32)>,
}

pub(super) fn short(desk: &Desk, page: &Page) -> Option<String> {
    let own = page.path.strip_prefix(&desk.root).ok()?;
    Some(own.to_string_lossy().replace('\\', "/"))
}

fn at_end(text: &str, lua: bool) -> usize {
    let bare = text.trim_end();
    let start = bare.rfind('\n').map_or(0, |at| at + 1);
    if lua && bare[start..].starts_with("return") {
        start
    } else {
        text.len()
    }
}

impl Desk {
    pub(super) fn is_minded(&self) -> bool {
        let page = self.pages.get(self.shown);
        page.is_some_and(|page| Tongue::of(&page.path) == Tongue::Minds)
    }

    pub(super) fn deed_here(&self) -> Option<(PathBuf, u32)> {
        let page = self.pages.get(self.shown).filter(|_| self.is_minded())?;
        let [from, to] = page.text.word_at(page.text.caret);
        let own = short(self, page)?;
        let origin = self.thoughts.deeds.origin(&own, &page.text.text[from..to])?;
        Some((self.root.join(&origin.file), origin.line))
    }

    pub(super) fn go_to_deed(&mut self) -> Result<()> {
        let Some((file, line)) = self.deed_here() else {
            return Ok(());
        };
        let Some(page) = self.pages.get(self.shown) else {
            return Ok(());
        };
        let here = (page.path.clone(), page.text.line_of(page.text.caret) as u32 + 1);
        self.save()?;
        self.open(&file, line)?;
        self.thought.past.push(here);
        Ok(())
    }

    fn doubts(&self) -> Vec<Doubt> {
        let page = self.pages.get(self.shown).filter(|_| self.is_minded());
        let Some((page, own)) = page.and_then(|page| Some((page, short(self, page)?))) else {
            return Vec::new();
        };
        let all = self.thoughts.deeds.doubts.iter();
        let still = |doubt: &&Doubt| {
            let line = (doubt.line as usize).saturating_sub(1);
            doubt.file == own && line < page.text.lines() && page.text.line(line).contains(&doubt.deed)
        };
        all.filter(still)
            .filter(|doubt| doubt.script.is_some())
            .cloned()
            .collect()
    }

    fn make_deed(&mut self, doubt: &Doubt, now: f64) -> Result<()> {
        let Some(script) = &doubt.script else {
            return Ok(());
        };
        let path = self.root.join(script);
        let page = self.pages.get(self.shown);
        let here = page.map(|page| (page.path.clone(), page.text.line_of(page.text.caret) as u32 + 1));
        self.save()?;
        self.open(&path, 1)?;
        self.thought.past.extend(here);
        let Some(page) = self.page().filter(|page| !page.locked) else {
            return Ok(());
        };
        let Some(body) = doubt.body(&page.text.text) else {
            return Ok(());
        };
        let place = at_end(&page.text.text, script.ends_with(".lua"));
        let before = &page.text.text[..place];
        let gap = match before.chars().rev().take_while(|letter| *letter == '\n').count() {
            _ if before.is_empty() => "",
            0 => "\n\n",
            1 => "\n",
            _ => "",
        };
        let after = if place < page.text.text.len() { "\n" } else { "" };
        page.text.place(place, false);
        page.text.put(&format!("{gap}{body}{after}"), now);
        let line = page.text.line_of(place + gap.len()) + 1;
        let inside = page.text.start(line) + page.text.line(line).len();
        page.text.place(inside, false);
        (page.touched, page.follow) = (now, true);
        Ok(())
    }
}

#[derive(Clone)]
pub(super) enum Aim {
    Make(Doubt),
    Caller(PathBuf, u32, u32),
    Tail(usize),
}

pub(super) struct Button {
    pub rect: Rect,
    pub text: String,
    pub aim: Aim,
}

impl Desk {
    pub(super) fn meet_names(&mut self) {
        let page = self.pages.get(self.shown);
        let own = page.and_then(|page| short(self, page));
        let names = own.map(|own| self.thoughts.deeds.names(&own)).unwrap_or_default();
        if let Some(page) = self.page().filter(|page| page.names != names) {
            page.names = names;
            page.repaint();
        }
        self.meet_bridges();
    }

    pub(super) fn follow(&mut self, aim: Aim, now: f64) -> Result<()> {
        match aim {
            Aim::Make(doubt) => self.make_deed(&doubt, now),
            Aim::Tail(index) => self.follow_tail(index),
            Aim::Caller(path, line, from) => {
                let here = self.pages.get(self.shown).map(|page| (page.path.clone(), from));
                self.save()?;
                self.open(&path, line)?;
                self.thought.past.extend(here);
                Ok(())
            }
        }
    }
}

pub(super) fn buttons(
    ui: &mut Ui,
    desk: &Desk,
    paper: &Paper,
    problems: &[Problem],
    language: Language,
) -> Vec<Button> {
    let Some(page) = desk.pages.get(desk.shown) else {
        return Vec::new();
    };
    let words = find(language, "deed.make").unwrap_or_default();
    let mut found: Vec<Button> = Vec::new();
    for doubt in desk.doubts() {
        let script = doubt.script.as_deref().unwrap_or_default();
        let file = script.rsplit('/').next().unwrap_or_default();
        let text = format!("{words} {file}");
        let wide = ui.draw.width(&text, Theme::SMALL) + 34.0;
        let y = paper.y(doubt.line as usize - 1, page.scroll);
        let rect = Rect::new(paper.right() - wide - 8.0, y + 1.0, wide, paper.row - 2.0);
        let taken = found.iter().any(|button| button.rect.y == rect.y);
        if !taken && paper.holds(rect) {
            let aim = Aim::Make(doubt);
            found.push(Button { rect, text, aim });
        }
    }
    found.extend(marks(desk, page, paper, language));
    found.extend(super::bridge::buttons(ui, page, paper, problems, language));
    found
}

fn marks(desk: &Desk, page: &Page, paper: &Paper, language: Language) -> Vec<Button> {
    let own = short(desk, page).filter(|_| !desk.is_minded() && !page.names.is_empty());
    let Some(own) = own else {
        return Vec::new();
    };
    let words = find(language, "deed.called").unwrap_or_default();
    let mut found = Vec::new();
    for line in 0..page.text.lines() {
        let whole = paper.whole(line, page.scroll);
        if !paper.holds(whole) {
            continue;
        }
        let name = made(page.text.line(line)).unwrap_or_default();
        let callers = desk.thoughts.deeds.callers(&own, name);
        let Some((first, at)) = callers.first() else {
            continue;
        };
        let all = callers.iter().map(|(file, line)| {
            let file = file.rsplit('/').next().unwrap_or_default();
            format!("{file}:{line}")
        });
        found.push(Button {
            rect: Rect::new(whole.x + 2.0, whole.y, 14.0, whole.h),
            text: format!("{words} {}", all.collect::<Vec<_>>().join(", ")),
            aim: Aim::Caller(desk.root.join(first), *at, line as u32 + 1),
        });
    }
    found
}

pub(super) fn press(ui: &Ui, buttons: &[Button]) -> Option<Aim> {
    let own = buttons.iter().find(|button| ui.over(button.rect));
    own.map(|button| button.aim.clone())
}

pub(super) fn paint(ui: &mut Ui, desk: &Desk, paper: &Paper, buttons: &[Button]) {
    let Some(page) = desk.pages.get(desk.shown) else {
        return;
    };
    let running = desk.thoughts.running.as_ref();
    if let Some((_, line)) = running.filter(|(path, _)| super::same(path, &page.path)) {
        let line = (*line as usize).saturating_sub(1);
        if line < page.text.lines() {
            let bar = paper.whole(line, page.scroll);
            ui.draw.fill(bar, 0.0, with_alpha(Theme::live(), 34));
            ui.draw
                .fill(Rect::new(bar.x, bar.y, 3.0, bar.h), 0.0, Theme::live());
        }
    }
    for Button { rect, text, aim } in buttons {
        let over = ui.over(*rect);
        if matches!(aim, Aim::Tail(_)) {
            let ink = if over { Theme::text() } else { Theme::faint() };
            ui.draw.label(*rect, text, Theme::SMALL, ink, 0.0);
            continue;
        }
        if matches!(aim, Aim::Caller(..)) {
            let ink = if over { Theme::text() } else { Theme::tint(MINDS) };
            ui.icon(Icon::Spark, rect.center(), 11.0, ink);
            let held = thrust_ui::Held {
                over,
                ..Default::default()
            };
            ui.tooltip(held, *rect, text);
            continue;
        }
        let ground = if over { Theme::accent() } else { Theme::raised() };
        let ink = if over { Theme::ground() } else { Theme::text() };
        ui.draw.fill(*rect, Theme::RADIUS, ground);
        let mut inner = rect.inset(8.0, 0.0);
        let mark = inner.take_left(12.0);
        ui.icon(Icon::Plus, mark.center(), 10.0, ink);
        inner.take_left(4.0);
        ui.draw.label(inner, text, Theme::SMALL, ink, 0.0);
    }
}

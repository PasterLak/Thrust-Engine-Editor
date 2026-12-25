use super::ink::Ink;
use super::{Desk, Page};
use crate::builder::Problem;
use crate::words::{Language, find};
use thrust_core::Result;
use thrust_ui::{Color, Icon, Rect, Theme, Tone, Typed, Ui, id, with_alpha};

const GUTTER: f32 = 52.0;

fn color(ink: Ink) -> Color {
    match ink {
        Ink::Plain => [208, 212, 222, 255],
        Ink::Key => [255, 138, 76, 255],
        Ink::Kind => [104, 200, 214, 255],
        Ink::Call => [236, 206, 120, 255],
        Ink::Number => [190, 150, 255, 255],
        Ink::Words => [140, 206, 122, 255],
        Ink::Note => [106, 114, 130, 255],
        Ink::Mark => [240, 120, 160, 255],
    }
}

fn tabs(ui: &mut Ui, desk: &mut Desk, mut head: Rect, language: Language) -> Result<()> {
    let t = |key: &'static str| find(language, key).unwrap_or(key);
    if ui.icon_button(
        "desk-hide",
        head.take_right(28.0),
        Icon::Cross,
        Tone::Quiet,
        t("desk.hide"),
    ) {
        desk.save()?;
        (desk.visible, desk.focused) = (false, false);
    }
    if ui.icon_button(
        "desk-find",
        head.take_right(28.0),
        Icon::Search,
        Tone::Quiet,
        t("desk.find"),
    ) {
        desk.seeking = !desk.seeking;
        desk.asking = desk.seeking;
    }
    if ui.icon_button(
        "desk-save",
        head.take_right(28.0),
        Icon::Save,
        Tone::Quiet,
        t("desk.save"),
    ) {
        desk.save()?;
    }
    let (mut shut, mut dragged, mut aimed) = (None, None, None);
    let wide = (head.w / desk.pages.len().max(1) as f32).min(170.0);
    for index in 0..desk.pages.len() {
        let (name, changed) = (desk.pages[index].name(), desk.pages[index].is_changed());
        let place = head.take_left(wide).inset(1.0, 0.0);
        let mut inner = place.inset(8.0, 0.0);
        let cross = inner.take_right(18.0);
        let over = ui.over(place);
        let held = ui.touch(id(("desk-close", index)), cross);
        if held.clicked {
            shut = Some(index);
        }
        let own = ui.touch(id(("desk-tab", &desk.pages[index].path)), place);
        if own.down && ui.travelled() {
            dragged = Some(index);
        }
        if place.contains(ui.pointer.at) {
            aimed = Some(index);
        }
        if own.started && index != desk.shown {
            desk.save()?;
            (desk.shown, desk.offer) = (index, None);
        }
        let ground = if index == desk.shown {
            Theme::GROUND
        } else if over {
            Theme::RAISED
        } else {
            Theme::PANEL
        };
        ui.draw.fill(place, Theme::RADIUS, ground);
        let mark = inner.take_left(14.0);
        let icon = crate::signs::of_script(&desk.pages[index].path);
        ui.icon(icon, mark.center(), 12.0, Theme::ACCENT);
        inner.take_left(6.0);
        ui.draw.label(inner, &name, 13.0, Theme::TEXT, 0.0);
        if changed && !held.over {
            ui.draw.dot(cross.center(), 3.5, Theme::WARN);
        } else if over {
            ui.icon(Icon::Cross, cross.center(), 9.0, Theme::SOFT);
        }
    }
    if let (Some(from), Some(to)) = (dragged, aimed)
        && from != to
    {
        let page = desk.pages.remove(from);
        desk.pages.insert(to, page);
        desk.shown = to;
    }
    shut.map_or(Ok(()), |index| desk.close(index))
}

fn seek(ui: &mut Ui, desk: &mut Desk, bar: Rect, language: Language) {
    let hint = find(language, "desk.find").unwrap_or_default();
    ui.draw.fill(bar, 0.0, Theme::PANEL);
    let mut rest = bar.inset(8.0, 4.0);
    let mut turn = None;
    for (icon, back) in [(Icon::Down, false), (Icon::Up, true)] {
        if ui.icon_button(("desk-seek", back), rest.take_right(28.0), icon, Tone::Quiet, "") {
            turn = Some(back);
        }
    }
    let field = rest.take_left(260f32.min(rest.w));
    if std::mem::take(&mut desk.asking) {
        ui.focus("desk-wanted", &desk.wanted);
        desk.focused = false;
    }
    let typing = ui.typed_in("desk-wanted").is_some();
    if typing && ui.take(Typed::Escape) {
        ui.stop_typing();
        (desk.seeking, desk.focused) = (false, true);
        return;
    }
    let enter = typing && ui.pointer.typed.iter().any(|stroke| stroke.typed == Typed::Enter);
    if enter {
        turn = Some(ui.pointer.modifiers.shift);
        ui.take(Typed::Enter);
    }
    let changed = ui.live_field("desk-wanted", field, hint);
    if let Some(wanted) = ui.typed_in("desk-wanted") {
        wanted.clone_into(&mut desk.wanted);
    }
    let wanted = desk.wanted.clone();
    let Some(page) = desk.page() else { return };
    if changed {
        page.text.place(page.text.range()[0], false);
        turn = Some(false);
    }
    let count = if wanted.is_empty() {
        0
    } else {
        page.text.text.matches(&wanted).count()
    };
    if let Some(back) = turn {
        page.text.find(&wanted, back);
        page.follow = true;
    }
    rest.take_left(10.0);
    ui.draw
        .label(rest, &count.to_string(), Theme::SMALL, Theme::FAINT, 0.0);
}

struct Paper {
    rect: Rect,
    cell: f32,
    row: f32,
    size: f32,
    shift: f32,
}

impl Paper {
    fn x(&self, column: usize) -> f32 {
        self.rect.x + GUTTER + column as f32 * self.cell - self.shift
    }

    fn y(&self, line: usize, scroll: f32) -> f32 {
        self.rect.y + 6.0 + line as f32 * self.row - scroll
    }
}

fn mouse(ui: &mut Ui, page: &mut Page, paper: &Paper) -> bool {
    let held = ui.touch(id("desk-paper"), paper.rect);
    if !held.down && !held.clicked {
        return false;
    }
    let [x, y] = ui.pointer.at;
    let line = ((y - paper.rect.y - 6.0 + page.scroll) / paper.row).max(0.0) as usize;
    let column = ((x - paper.x(0)) / paper.cell + 0.5).max(0.0) as usize;
    let place = page.text.at(line, column);
    if held.doubled {
        let word = page.text.word_at(place);
        page.text.choose(word);
    } else if held.started {
        page.text.place(place, ui.pointer.modifiers.shift);
    } else if held.down && ui.travelled() {
        page.text.place(place, true);
        page.follow = true;
    }
    held.started
}

fn rows(ui: &mut Ui, page: &mut Page, paper: &Paper, problems: &[Problem], wanted: &str, focused: bool) {
    let (scroll, text) = (page.scroll, &page.text);
    let first = (scroll / paper.row) as usize;
    let last = (first + (paper.rect.h / paper.row) as usize + 2).min(text.lines());
    let own = text.line_of(text.caret);
    let [from, to] = text.range();
    for line in first..last {
        let (y, words, start) = (paper.y(line, scroll), text.line(line), text.start(line));
        let baseline = y + paper.row * 0.5 + paper.size * 0.34;
        let columns = |bytes: usize| words[..bytes].chars().count();
        if line == own && from == to {
            let bar = Rect::new(paper.rect.x + GUTTER - 8.0, y, paper.rect.w, paper.row);
            ui.draw.fill(bar, 0.0, [255, 255, 255, 9]);
        }
        if from < to && from <= start + words.len() && to > start {
            let left = columns(from.saturating_sub(start));
            let right = columns((to - start).min(words.len()));
            let past = if to > start + words.len() { 0.6 } else { 0.0 };
            let wide = ((right - left) as f32 + past) * paper.cell;
            let bar = Rect::new(paper.x(left), y, wide, paper.row);
            ui.draw.fill(bar, 2.0, with_alpha(Theme::ACCENT, 76));
        }
        if !wanted.is_empty() {
            for (index, _) in words.match_indices(wanted) {
                let wide = wanted.chars().count() as f32 * paper.cell;
                let bar = Rect::new(paper.x(columns(index)), y + 1.0, wide, paper.row - 2.0);
                ui.draw.frame(bar, 3.0, 1.0, Theme::WARN);
            }
        }
        let mut depth = 4;
        while words.len() > depth && words.as_bytes()[..=depth].iter().all(|letter| *letter == b' ') {
            let x = paper.x(depth);
            ui.draw
                .fill(Rect::new(x, y, 1.0, paper.row), 0.0, [255, 255, 255, 12]);
            depth += 4;
        }
        for (from, to, ink) in page.painted.1.get(line).into_iter().flatten() {
            let place = [paper.x(columns(*from)), baseline];
            ui.draw.code(&words[*from..*to], place, paper.size, color(*ink));
        }
        let problem = problems
            .iter()
            .find(|problem| page.owns(problem) && problem.line as usize == line + 1);
        if let Some(problem) = problem {
            let ink = if problem.severe { Theme::BAD } else { Theme::WARN };
            let left = paper.x(words.chars().count() + 2);
            let bar = Rect::new(paper.rect.x + GUTTER - 8.0, y, paper.rect.w, paper.row);
            ui.draw.fill(bar, 0.0, with_alpha(ink, 26));
            let room = Rect::new(left, y, paper.rect.right() - left - 12.0, paper.row);
            let note = format!("{}  {}", problem.text, problem.detail);
            if room.w > 40.0 {
                ui.draw.label(room, note.trim(), Theme::SMALL, ink, 0.0);
            }
            if ui.over(bar) {
                let held = thrust_ui::Held {
                    over: true,
                    ..Default::default()
                };
                ui.tooltip(held, bar, note.trim());
            }
        }
        if line == own && focused {
            let x = paper.x(text.column(text.caret));
            ui.draw.fill(
                Rect::new(x - 1.0, y + 1.0, 2.0, paper.row - 2.0),
                0.0,
                Theme::ACCENT,
            );
        }
    }
    let edge = Rect::new(paper.rect.x, paper.rect.y, GUTTER - 8.0, paper.rect.h);
    ui.draw.fill(edge, 0.0, Theme::GROUND);
    for line in first..last {
        let number = (line + 1).to_string();
        let bad = problems
            .iter()
            .any(|problem| page.owns(problem) && problem.line as usize == line + 1);
        let ink = if bad {
            Theme::BAD
        } else if line == own {
            Theme::SOFT
        } else {
            with_alpha(Theme::FAINT, 150)
        };
        let y = paper.y(line, scroll);
        let x = edge.right() - 8.0 - number.len() as f32 * paper.cell;
        ui.draw.code(
            &number,
            [x, y + paper.row * 0.5 + paper.size * 0.34],
            paper.size,
            ink,
        );
    }
}

fn offers(ui: &mut Ui, desk: &mut Desk, paper: &Paper) {
    let (Some(offer), Some(page)) = (&mut desk.offer, desk.pages.get(desk.shown)) else {
        return;
    };
    let text = &page.text;
    let line = text.line_of(text.caret);
    let left = paper.x(text.column(text.word_at(text.caret)[0])) - 8.0;
    let long = offer
        .words
        .iter()
        .map(|word| word.chars().count())
        .max()
        .unwrap_or(0);
    let (wide, high) = (
        long as f32 * paper.cell + 44.0,
        offer.words.len() as f32 * paper.row + 8.0,
    );
    let below = paper.y(line + 1, page.scroll) + 3.0;
    let top = if below + high > ui.screen.h {
        below - high - paper.row - 6.0
    } else {
        below
    };
    let place = Rect::new(left.min(ui.screen.w - wide - 6.0), top, wide, high);
    offer.place = Some(place);
    let was = ui.draw.lift(true);
    ui.draw.push_clip(ui.screen);
    ui.draw.shadow(place, 6.0, 12.0);
    ui.draw.fill(place, 6.0, Theme::RAISED);
    ui.draw.frame(place, 6.0, 1.0, Theme::EDGE);
    let mut rest = place.inset(4.0, 4.0);
    for (index, word) in offer.words.iter().enumerate() {
        let row = rest.take_top(paper.row);
        if index == offer.chosen {
            ui.draw.fill(row, 4.0, with_alpha(Theme::ACCENT, 70));
        }
        let kind = word.starts_with(|letter: char| letter.is_uppercase());
        let (icon, ink) = if kind {
            (Icon::Box, Ink::Kind)
        } else {
            (Icon::Tag, Ink::Call)
        };
        ui.icon(icon, [row.x + 12.0, row.center()[1]], 11.0, color(ink));
        let place = [row.x + 26.0, row.center()[1] + paper.size * 0.34];
        ui.draw.code(word, place, paper.size, Theme::TEXT);
    }
    ui.draw.pop_clip();
    ui.draw.lift(was);
}

pub fn show(
    ui: &mut Ui,
    desk: &mut Desk,
    rect: Rect,
    problems: &[Problem],
    language: Language,
) -> Result<Option<Rect>> {
    ui.draw.fill(rect, 0.0, Theme::GROUND);
    let mut rest = rect;
    let head = rest.take_top(38.0);
    ui.draw.fill(head, 0.0, Theme::PANEL);
    ui.draw
        .fill(Rect::new(rect.x, rect.y, 1.0, rect.h), 0.0, Theme::EDGE);
    tabs(ui, desk, head.inset(6.0, 5.0), language)?;
    if let Some(mistake) = desk.page().and_then(Page::mistake) {
        let Some(mistake) = mistake.map(str::to_owned) else {
            return Ok(Some(rest));
        };
        let bar = rest.take_top(30.0);
        ui.draw
            .label(bar.inset(12.0, 0.0), &mistake, Theme::SMALL, Theme::BAD, 0.0);
    }
    if desk.seeking {
        seek(ui, desk, rest.take_top(36.0), language);
    }
    let foot = rest.take_bottom(22.0);
    let size = desk.size;
    let mut paper = Paper {
        rect: rest,
        cell: ui.draw.code_cell(size),
        row: (size * 1.55).round(),
        size,
        shift: 0.0,
    };
    let seen = ((rest.h / paper.row) as usize).max(2);
    if (ui.pressed() || ui.right_pressed()) && !ui.over(rect) {
        (desk.focused, desk.offer) = (false, None);
    }
    if desk.focused && !ui.blocked() && !ui.is_typing() {
        let now = ui.now();
        for stroke in std::mem::take(&mut ui.pointer.typed) {
            if !desk.type_in(stroke, seen - 1, &mut ui.clipboard, now)? {
                ui.pointer.typed.push(stroke);
            }
        }
    }
    let spot = desk.offer.as_mut().and_then(|offer| {
        let place = offer.place.filter(|place| place.contains(ui.pointer.at))?;
        let row = ((ui.pointer.at[1] - place.y - 4.0) / paper.row).max(0.0) as usize;
        offer.chosen = row.min(offer.words.len() - 1);
        Some(place)
    });
    if spot.is_some() && ui.pressed() && !ui.blocked() {
        desk.accept(ui.now());
        if let Some(page) = desk.page() {
            page.touched = ui.now();
        }
    }
    let (focused, wanted) = (desk.focused, desk.wanted.clone());
    let wanted = if desk.seeking { wanted } else { String::new() };
    let Some(page) = desk.pages.get_mut(desk.shown) else {
        return Ok(None);
    };
    page.paint();
    let line = page.text.line_of(page.text.caret);
    let column = page.text.column(page.text.caret);
    let past = column as f32 * paper.cell - (rest.w - GUTTER - 60.0);
    paper.shift = past.max(0.0);
    let content = (page.text.lines() + seen / 2) as f32 * paper.row;
    let name = ("desk", page.path.clone());
    if std::mem::take(&mut page.follow) {
        let top = line as f32 * paper.row;
        let low = top - rest.h + paper.row * 3.0;
        let next = page.scroll.clamp(low.max(0.0), top.max(low.max(0.0)));
        ui.scroll_to(&name, next);
    }
    page.scroll = ui.scroll(&name, rest, content);
    if spot.is_none() && mouse(ui, page, &paper) {
        ui.stop_typing();
        (desk.focused, desk.offer) = (true, None);
    }
    let Some(page) = desk.pages.get_mut(desk.shown) else {
        return Ok(None);
    };
    ui.draw.push_clip(rest);
    rows(ui, page, &paper, problems, &wanted, focused);
    ui.draw.pop_clip();
    let state = if page.is_changed() {
        "desk.changed"
    } else {
        "desk.saved"
    };
    let note = format!(
        "{}:{}   {}",
        line + 1,
        column + 1,
        find(language, state).unwrap_or(state)
    );
    ui.draw.fill(foot, 0.0, Theme::PANEL);
    let mut foot = foot.inset(12.0, 0.0);
    ui.draw
        .label(foot.take_right(190f32.min(foot.w)), &note, 11.0, Theme::SOFT, 1.0);
    let keys = find(language, "desk.keys").unwrap_or_default();
    ui.draw.label(foot, keys, 11.0, Theme::FAINT, 0.0);
    offers(ui, desk, &paper);
    Ok(None)
}

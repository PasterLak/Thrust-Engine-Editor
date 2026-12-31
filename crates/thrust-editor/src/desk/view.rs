use super::deeds;
use super::float::{SHOWN, about, call, offers};
use super::ink::Ink;
use super::mind::State;
use super::{Desk, Drawing, Page};
use crate::builder::Problem;
use crate::tongue::Tongue;
use crate::words::{Language, find};
use thrust_core::Result;
use thrust_ui::{Color, Cursor, Icon, Rect, Theme, Tone, Typed, Ui, id, mix, with_alpha};

const GUTTER: f32 = 52.0;

pub(super) fn color(ink: Ink) -> Color {
    Theme::tint(match ink {
        Ink::Plain => return mix(Theme::text(), Theme::soft(), 0.15),
        Ink::Key => [255, 138, 76, 255],
        Ink::Kind => [104, 200, 214, 255],
        Ink::Call => [236, 206, 120, 255],
        Ink::Number => [190, 150, 255, 255],
        Ink::Words => [140, 206, 122, 255],
        Ink::Note => [106, 114, 130, 255],
        Ink::Mark => [240, 120, 160, 255],
        Ink::Rule => crate::signs::RULES,
        Ink::Mind => crate::signs::MINDS,
        Ink::Shared => crate::signs::SHARED,
    })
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
            (desk.shown, desk.offer) = (index, None);
            desk.save()?;
        }
        let ground = if index == desk.shown {
            Theme::ground()
        } else if over {
            Theme::raised()
        } else {
            Theme::panel()
        };
        ui.draw.fill(place, Theme::RADIUS, ground);
        let mark = inner.take_left(14.0);
        let tongue = Tongue::of(&desk.pages[index].path);
        let ink = Theme::tint(crate::signs::ink_of_tongue(tongue));
        ui.icon(crate::signs::of_tongue(tongue), mark.center(), 14.0, ink);
        inner.take_left(6.0);
        ui.draw.label(inner, &name, 13.0, Theme::text(), 0.0);
        if changed && !held.over {
            ui.draw.dot(cross.center(), 3.5, Theme::warn());
        } else if over {
            ui.icon(Icon::Cross, cross.center(), 9.0, Theme::soft());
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
    ui.draw.fill(bar, 0.0, Theme::panel());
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
        .label(rest, &count.to_string(), Theme::SMALL, Theme::faint(), 0.0);
}

pub(super) struct Paper {
    rect: Rect,
    pub cell: f32,
    pub row: f32,
    pub size: f32,
    shift: f32,
}

impl Paper {
    pub fn right(&self) -> f32 {
        self.rect.right()
    }

    pub fn holds(&self, own: Rect) -> bool {
        own.y >= self.rect.y && own.bottom() <= self.rect.bottom()
    }

    pub fn whole(&self, line: usize, scroll: f32) -> Rect {
        Rect::new(self.rect.x, self.y(line, scroll), self.rect.w, self.row)
    }

    pub fn x(&self, column: usize) -> f32 {
        self.rect.x + GUTTER + column as f32 * self.cell - self.shift
    }

    pub fn y(&self, line: usize, scroll: f32) -> f32 {
        self.rect.y + 6.0 + line as f32 * self.row - scroll
    }
}

fn under(ui: &Ui, page: &Page, paper: &Paper) -> Option<usize> {
    let [x, y] = ui.pointer.at;
    let line = ((y - paper.rect.y - 6.0 + page.scroll) / paper.row).max(0.0) as usize;
    let column = (x - paper.x(0)) / paper.cell;
    let own = (line < page.text.lines()).then(|| page.text.line(line).chars().count())?;
    (column >= 0.0 && (column as usize) < own).then(|| page.text.at(line, column as usize))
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
            ui.draw.fill(bar, 0.0, with_alpha(Theme::text(), 10));
        }
        if from < to && from <= start + words.len() && to > start {
            let left = columns(from.saturating_sub(start));
            let right = columns((to - start).min(words.len()));
            let past = if to > start + words.len() { 0.6 } else { 0.0 };
            let wide = ((right - left) as f32 + past) * paper.cell;
            let bar = Rect::new(paper.x(left), y, wide, paper.row);
            ui.draw.fill(bar, 2.0, with_alpha(Theme::accent(), 76));
        }
        if !wanted.is_empty() {
            for (index, _) in words.match_indices(wanted) {
                let wide = wanted.chars().count() as f32 * paper.cell;
                let bar = Rect::new(paper.x(columns(index)), y + 1.0, wide, paper.row - 2.0);
                ui.draw.frame(bar, 3.0, 1.0, Theme::warn());
            }
        }
        let mut depth = 4;
        while words.len() > depth && words.as_bytes()[..=depth].iter().all(|letter| *letter == b' ') {
            let x = paper.x(depth);
            ui.draw.fill(
                Rect::new(x, y, 1.0, paper.row),
                0.0,
                with_alpha(Theme::text(), 14),
            );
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
            let ink = if problem.severe {
                Theme::bad()
            } else {
                Theme::warn()
            };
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
                Theme::accent(),
            );
        }
    }
    let edge = Rect::new(paper.rect.x, paper.rect.y, GUTTER - 8.0, paper.rect.h);
    ui.draw.fill(edge, 0.0, Theme::ground());
    for line in first..last {
        let number = (line + 1).to_string();
        let bad = problems
            .iter()
            .any(|problem| page.owns(problem) && problem.line as usize == line + 1);
        let ink = if bad {
            Theme::bad()
        } else if line == own {
            Theme::soft()
        } else {
            with_alpha(Theme::faint(), 150)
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

fn helper(ui: &mut Ui, desk: &mut Desk, foot: &mut Rect, language: Language) {
    let (key, asks) = match desk.state() {
        Some(State::Starting) => ("desk.hints.starting", false),
        Some(State::Installing) => ("desk.hints.installing", false),
        Some(State::Missing) => ("desk.hints.missing", true),
        Some(State::Lost) => ("desk.hints.lost", true),
        Some(State::Ready) | None => return,
    };
    let text = find(language, key).unwrap_or(key);
    let wide = ui.draw.width(text, 11.0) + 16.0;
    let place = foot.take_left(wide.min(foot.w));
    let held = ui.touch(id("desk-hints"), place);
    let ink = match (asks, held.over) {
        (true, true) => Theme::text(),
        (true, false) => Theme::accent(),
        _ => Theme::warn(),
    };
    ui.draw.label(place, text, 11.0, ink, 0.0);
    if asks && held.clicked {
        desk.install();
    }
}

pub fn show(
    ui: &mut Ui,
    desk: &mut Desk,
    rect: Rect,
    problems: &[Problem],
    language: Language,
) -> Result<Option<Rect>> {
    ui.draw.fill(rect, 0.0, Theme::ground());
    let mut rest = rect;
    let head = rest.take_top(38.0);
    ui.draw.fill(head, 0.0, Theme::panel());
    ui.draw
        .fill(Rect::new(rect.x, rect.y, 1.0, rect.h), 0.0, Theme::edge());
    tabs(ui, desk, head.inset(6.0, 5.0), language)?;
    if let Some(mistake) = desk.page().and_then(Page::mistake) {
        let Some(mistake) = mistake.map(str::to_owned) else {
            return Ok(Some(rest));
        };
        let bar = rest.take_top(30.0);
        ui.draw
            .label(bar.inset(12.0, 0.0), &mistake, Theme::SMALL, Theme::bad(), 0.0);
    }
    let turning = desk.turning.take();
    desk.turning = turning.filter(|own| desk.page().is_some_and(|page| own.fits(page)));
    if desk.turning.is_some() {
        return Ok(Some(rest));
    }
    crate::convert::offer(ui, desk, &mut rest, language);
    if super::visual::switch(ui, desk, &mut rest, language) {
        return Ok(Some(rest));
    }
    super::menus::preview(ui, desk, &mut rest);
    let drawing = desk.page().map(Page::drawing).unwrap_or_default();
    match drawing {
        Drawing::Whole => return Ok(Some(rest)),
        Drawing::None => {}
        _ => {
            let mut bar = rest.take_top(32.0).inset(6.0, 3.0);
            let (words, key) = if drawing == Drawing::Changed {
                ("shades.changed", "shades.back")
            } else {
                ("shades.written", "shades.make")
            };
            let say = |key: &'static str| find(language, key).unwrap_or(key);
            let wide = ui.sign_width(say(key));
            if ui.sign_button(
                "draw-shader",
                bar.take_right(wide),
                Icon::Stack,
                say(key),
                Tone::Plain,
            ) {
                desk.drawn = Some(drawing);
            }
            ui.draw
                .label(bar.inset(6.0, 0.0), say(words), Theme::SMALL, Theme::faint(), 0.0);
        }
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
    for stroke in std::mem::take(&mut desk.due) {
        let now = ui.now();
        desk.type_in(stroke, seen - 1, &mut ui.clipboard, now)?;
    }
    let peeking = desk.is_peeking_at(ui.pointer.at);
    if ui.pressed() && !ui.blocked() && !peeking {
        desk.peek = None;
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
        offer.chosen = (offer.first + row.min(SHOWN - 1)).min(offer.words.len() - 1);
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
    desk.meet_names();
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
    page.scroll = if peeking {
        ui.scrolled(&name)
    } else {
        ui.scroll(&name, rest, content)
    };
    let buttons = deeds::buttons(ui, desk, &paper, problems, language);
    let aimed = deeds::press(ui, &buttons).filter(|_| spot.is_none() && !ui.blocked());
    let pressed = aimed.clone().filter(|_| ui.pressed());
    let mut leaves = false;
    let Some(page) = desk.pages.get_mut(desk.shown) else {
        return Ok(None);
    };
    if ui.over(rest) && ui.right_clicked() && !peeking {
        if let Some(place) = under(ui, page, &paper) {
            let [from, to] = page.text.range();
            if from == to || !(from..=to).contains(&place) {
                page.text.place(place, false);
            }
        }
        desk.asks_menu = true;
    }
    let Some(page) = desk.pages.get_mut(desk.shown) else {
        return Ok(None);
    };
    if spot.is_none() && !peeking && aimed.is_none() && mouse(ui, page, &paper) {
        ui.stop_typing();
        desk.focused = true;
        desk.quiet_down();
        if ui.pointer.modifiers.control {
            leaves = true;
        }
    }
    let place = desk.pages.get(desk.shown).and_then(|page| {
        let still = !ui.pointer.down && !ui.blocked() && ui.over(rest) && desk.peek.is_none();
        still.then(|| under(ui, page, &paper)).flatten()
    });
    if !peeking && spot.is_none() && ui.over(rest) {
        let link = ui.pointer.modifiers.control && place.is_some();
        ui.cursor = if link { Cursor::Hand } else { Cursor::Text };
    }
    desk.aim_at(place, ui.now());
    desk.aim_at_bridge(place, ui.now(), language);
    let Some(page) = desk.pages.get_mut(desk.shown) else {
        return Ok(None);
    };
    ui.draw.push_clip(rest);
    rows(ui, page, &paper, problems, &wanted, focused);
    deeds::paint(ui, desk, &paper, &buttons);
    ui.draw.pop_clip();
    let Some(page) = desk.pages.get(desk.shown) else {
        return Ok(None);
    };
    let state = if page.locked {
        "desk.locked"
    } else if page.is_changed() {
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
    ui.draw.fill(foot, 0.0, Theme::panel());
    let mut foot = foot.inset(12.0, 0.0);
    ui.draw.label(
        foot.take_right(190f32.min(foot.w)),
        &note,
        11.0,
        Theme::soft(),
        1.0,
    );
    helper(ui, desk, &mut foot, language);
    let keys = find(language, "desk.keys").unwrap_or_default();
    ui.draw.label(foot, keys, 11.0, Theme::faint(), 0.0);
    about(ui, desk, &paper);
    call(ui, desk, &paper);
    offers(ui, desk, &paper);
    super::peek::show(ui, desk, &paper, language)?;
    if let Some(aim) = pressed {
        desk.follow(aim, ui.now())?;
    } else if leaves {
        desk.go_to_origin()?;
    }
    Ok(None)
}

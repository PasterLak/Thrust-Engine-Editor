use crate::blocks::frame::{dots, fitted};
use crate::blocks::{View, draw_program};
use crate::desk::{Desk, Page, paint_all, paint_line};
use crate::tongue::Tongue;
use crate::words::{Language, find};
use crate::work::Work;
use std::path::PathBuf;
use thrust_play_build::blocks::from_lua::{Turned, from_lua};
use thrust_play_build::blocks::to_lua::{Told, to_lua};
use thrust_play_build::blocks::{Program, part_name};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id};

const HEAD: f32 = 36.0;
const ROW: f32 = 21.0;
const SIZE: f32 = 13.0;

pub struct Preview {
    path: PathBuf,
    edition: u64,
    turned: Result<Turned, String>,
    sight: Option<([f32; 2], f32)>,
}

impl Preview {
    pub fn of(page: &Page) -> Self {
        Self {
            path: page.path.clone(),
            edition: page.text.edition,
            turned: from_lua(&page.text.text),
            sight: None,
        }
    }

    pub fn fits(&self, page: &Page) -> bool {
        self.path == page.path && self.edition == page.text.edition
    }
}

pub struct Listing {
    path: PathBuf,
    edition: u64,
    told: Told,
    paint: Vec<Vec<crate::desk::ink::Piece>>,
}

impl Listing {
    pub fn of(path: PathBuf, edition: u64, program: &Program) -> Self {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let told = to_lua(&part_name(&name), program);
        let paint = paint_all(told.text.lines(), Tongue::Lua);
        Self {
            path,
            edition,
            told,
            paint,
        }
    }

    pub fn fits(&self, path: &std::path::Path, edition: u64) -> bool {
        self.path == path && self.edition == edition
    }
}

fn renames(list: &[(String, String)], word: &str) -> String {
    let list = list.iter().map(|(old, new)| format!("{old} → {new}"));
    let list: Vec<_> = list.collect();
    if list.is_empty() {
        String::new()
    } else {
        format!("  ·  {word}: {}", list.join(", "))
    }
}

pub fn offer(ui: &mut Ui, desk: &mut Desk, rest: &mut Rect, language: Language) {
    let Some(page) = desk.page() else { return };
    let is_part = |page: &Page| page.text.text.lines().any(|line| line.contains("= part"));
    if page.locked || Tongue::of(&page.path) != Tongue::Lua || !is_part(page) {
        return;
    }
    let say = |key: &'static str| find(language, key).unwrap_or(key);
    let mut bar = rest.take_top(32.0).inset(6.0, 3.0);
    let wide = ui.sign_width(say("turn.blocks"));
    let button = bar.take_right(wide);
    if ui.sign_button("turn", button, Icon::Blocks, say("turn.blocks"), Tone::Plain) {
        desk.turning = desk.page().map(|page| Preview::of(page));
    }
    ui.draw.label(
        bar.inset(6.0, 0.0),
        say("turn.about"),
        Theme::SMALL,
        Theme::faint(),
        0.0,
    );
}

pub fn listing(ui: &mut Ui, work: &Work, own: &Listing, mut rect: Rect) -> bool {
    let bar = rect.take_top(HEAD);
    ui.draw.fill(bar, 0.0, Theme::panel());
    let mut line = bar.inset(8.0, 4.0);
    let title = work.t("turn.lua");
    let wide = ui.sign_width(title);
    let pressed = ui.sign_button("turn", line.take_right(wide), Icon::Code, title, Tone::Main);
    let about = work.t("turn.same").to_owned() + &renames(&own.told.renamed, work.t("turn.renamed"));
    ui.draw
        .label(line.inset(8.0, 0.0), &about, Theme::SMALL, Theme::faint(), 0.0);
    let offset = ui.scroll("bench-code", rect, own.paint.len() as f32 * ROW + 40.0);
    ui.draw.push_clip(rect);
    for (index, (line, pieces)) in own.told.text.lines().zip(&own.paint).enumerate() {
        let y = rect.y + 22.0 + index as f32 * ROW - offset;
        if y > rect.y - ROW && y < rect.bottom() + ROW {
            paint_line(ui, line, pieces, [rect.x + 18.0, y], SIZE);
        }
    }
    ui.draw.pop_clip();
    pressed
}

pub fn show(ui: &mut Ui, work: &mut Work, mut rest: Rect) {
    let Some(mut own) = work.desk.turning.take() else {
        return;
    };
    let bar = rest.take_top(HEAD);
    ui.draw.fill(bar, 0.0, Theme::panel());
    let mut line = bar.inset(8.0, 4.0);
    let mut turn = false;
    if own.turned.is_ok() {
        let title = work.t("turn.do");
        let wide = ui.sign_width(title);
        turn = ui.sign_button("turn-do", line.take_right(wide), Icon::Check, title, Tone::Main);
        line.take_right(6.0);
    }
    let title = work.t("turn.back");
    let wide = ui.sign_width(title);
    let back = ui.sign_button("turn-back", line.take_right(wide), Icon::Left, title, Tone::Plain);
    let (about, ink) = match &own.turned {
        Ok(turned) => {
            let first = if turned.pieces == 0 {
                work.t("turn.whole").to_owned()
            } else {
                format!("{}: {}", work.t("turn.pieces"), turned.pieces)
            };
            let more = renames(&turned.renamed, work.t("turn.renamed"));
            (first + &more, Theme::faint())
        }
        Err(wrong) => (format!("{}: {wrong}", work.t("turn.wrong")), Theme::bad()),
    };
    ui.draw
        .label(line.inset(8.0, 0.0), &about, Theme::SMALL, ink, 0.0);
    ui.draw.fill(rest, 0.0, Theme::ground());
    if let Ok(turned) = &own.turned {
        let program = &turned.program;
        let (pan, zoom) = match own.sight {
            Some(sight) => sight,
            None => fitted(ui, program, (false, &[]), rest, work.language),
        };
        let mut view = View { rest, pan, zoom };
        if ui.over(rest) && ui.pointer.scroll != 0.0 {
            view.scale(ui.pointer.at, ui.pointer.scroll);
        }
        let held = ui.touch(id("turn-pan"), rest);
        if held.down {
            view.pan = [0, 1].map(|axis| view.pan[axis] + held.moved[axis]);
        }
        ui.draw.push_clip(rest);
        dots(ui, rest, [view.pan, [view.zoom; 2]]);
        draw_program(ui, program, &view, work.language);
        ui.draw.pop_clip();
        own.sight = Some((view.pan, view.zoom));
    }
    if turn {
        work.turn_script(&own.path);
    } else if !back {
        work.desk.turning = Some(own);
    }
}

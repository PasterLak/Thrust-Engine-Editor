mod cards;
mod clauses;
mod edits;
mod field;
mod hands;
mod paint;
mod plan;
mod plans;
mod read;
mod show;
mod strip;
mod tokens;
mod tree;

#[cfg(test)]
mod tests;

use super::{Desk, Page};
use crate::tongue::Tongue;
use crate::words::{Language, find};
use field::{Field, New, Target};
use plan::Plan;
use read::{Sheet, Trail};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use thrust_ui::{Icon, Rect, Theme, Tone, Ui};
use tokens::Dialect;

pub use show::show;

struct Draft {
    path: PathBuf,
    target: Target,
    text: String,
    told: &'static str,
}

struct Kinds {
    near: Rect,
    rows: Vec<(New, Trail, usize)>,
    place: Option<Rect>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Hit {
    Node(Trail, usize),
    Link(String),
    Plus(usize),
    Kin(usize),
}

#[derive(Default)]
pub struct Visual {
    path: PathBuf,
    edition: Option<u64>,
    sheet: Sheet,
    key: u64,
    plan: Plan,
    chosen: Option<Trail>,
    target: Option<String>,
    field: Option<Field>,
    drafts: Vec<Draft>,
    kinds: Option<Kinds>,
    pressed: Option<Hit>,
    sights: HashMap<PathBuf, ([f32; 2], f32)>,
    lit: (Option<(u64, u32)>, Vec<Trail>),
    sight: ([f32; 2], f32),
    travel: Option<bool>,
    homing: bool,
    reveal: bool,
}

pub fn dialect_of(page: &Page) -> Option<Dialect> {
    match Tongue::of(&page.path) {
        Tongue::Minds => Some(Dialect::Minds),
        Tongue::Rules => Some(Dialect::Rules),
        _ => None,
    }
}

pub fn switch(ui: &mut Ui, desk: &mut Desk, rest: &mut Rect, language: Language) -> bool {
    let known = desk.pages.get(desk.shown).and_then(dialect_of);
    let (Some(on), Some(_)) = (desk.pictured, known) else {
        return false;
    };
    let say = |key: &'static str| find(language, key).unwrap_or(key);
    let mut bar = rest.take_top(34.0);
    ui.draw.fill(bar, 0.0, Theme::panel());
    ui.draw.fill(bar.take_bottom(1.0), 0.0, Theme::edge());
    let mut bar = bar.inset(6.0, 3.0);
    let mut wanted = on;
    for (own, icon, key, tip) in [
        (false, Icon::Rows, "visual.text", "visual.text.tip"),
        (true, Icon::Child, "visual.picture", "visual.picture.tip"),
    ] {
        let tone = if own == on { Tone::Main } else { Tone::Plain };
        let wide = ui.sign_width(say(key));
        let place = bar.take_left(wide);
        if ui.sign_button(("visual-switch", own), place, icon, say(key), tone) {
            wanted = own;
        }
        if ui.over(place) {
            ui.tip = Some((place, say(tip).to_owned()));
        }
        bar.take_left(4.0);
    }
    if on {
        let place = bar.take_right(28.0);
        if ui.icon_button(
            "visual-home",
            place,
            Icon::Target,
            Tone::Quiet,
            say("blocks.home"),
        ) {
            desk.visual.homing = true;
        }
        for (icon, back, key) in [(Icon::Redo, false, "act.redo"), (Icon::Undo, true, "act.undo")] {
            let place = bar.take_right(28.0);
            if ui.icon_button(("visual-travel", back), place, icon, Tone::Quiet, say(key)) {
                desk.visual.travel = Some(back);
            }
        }
    }
    if wanted != on {
        desk.pictured = Some(wanted);
        desk.quiet_down();
        desk.turn_page(wanted);
    }
    wanted
}

impl Desk {
    fn turn_page(&mut self, on: bool) {
        self.focused = true;
        let chosen = self.visual.chosen.take();
        let same = self.visual.edition;
        let place = chosen.and_then(|trail| Some(self.visual.sheet.at(&trail)?.whole[0]));
        let path = self.visual.path.clone();
        let Some(page) = self.page() else { return };
        page.follow = true;
        if !on
            && page.path == path
            && same == Some(page.text.edition)
            && let Some(place) = place
        {
            page.text.place(place, false);
        }
    }
}

impl Visual {
    fn is_draft_here(&self, draft: &Draft) -> bool {
        let anchored = matches!(draft.target, Target::Change { .. });
        draft.path == self.path && anchored && draft.target.is_here(&self.sheet)
    }

    pub fn describe(&self) -> Value {
        let ([x, y], zoom) = self.sight;
        let nodes = self.plan.nodes.iter().map(|node| {
            json!({
                "is": format!("{:?}", node.is), "text": node.text, "line": node.line + 1,
                "at": [x + node.place.x * zoom, y + node.place.y * zoom],
                "lit": self.lit.1.contains(&node.trail),
                "wrong": node.wrong.as_ref().map(|(_, lines, _)| lines.join(" ")),
            })
        });
        let kept = self.drafts.iter().map(|draft| &draft.text);
        json!({
            "nodes": nodes.collect::<Vec<_>>(), "count": self.plan.nodes.len(),
            "groups": self.plan.groups.iter().map(|group| &group.name).collect::<Vec<_>>(),
            "chosen": self.chosen.as_ref().and_then(|own| {
                self.plan.nodes.iter().find(|node| node.trail == *own).map(|node| &node.text)
            }),
            "lit": self.lit.1.len(), "target": self.target, "kept": kept.collect::<Vec<_>>(),
            "field": self.field.as_ref().map(|field| &field.text),
            "offers": self.field.as_ref().map(|field| field.offers().to_vec()),
        })
    }
}

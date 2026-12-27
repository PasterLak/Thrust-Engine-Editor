mod code;
mod deeds;
mod fields;
mod finder;
mod graph;
mod hands;
mod kinds;
mod library;
mod result;
mod scene;
mod shelf;
mod starts;
mod tidy;
mod view;

use crate::blocks::View;
use crate::blocks::frame::dots;
use crate::colors::Picker;
use crate::words::{Language, find};
use crate::work::Work;
use finder::Finder;
pub use graph::Graph;
use hands::{Hold, Spot};
use serde_json::{Value, json};
pub use starts::{is_recipe, start, wrapped};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thrust_ui::{Baked, Batch, Icon, Rect, Theme, Tile, Tone, Ui};
use view::Card;

pub struct Easel {
    pub batch: Option<Batch>,
    pub tinted: Option<(u32, usize, [f32; 3])>,
    graph: Graph,
    path: PathBuf,
    edition: u64,
    dirty: bool,
    sights: HashMap<PathBuf, ([f32; 2], f32)>,
    listing: bool,
    shelved: bool,
    shut: Vec<usize>,
    picked: Vec<u32>,
    hold: Hold,
    last: Option<Spot>,
    finder: Option<Finder>,
    typing: Option<(u32, usize, usize)>,
    naming: Option<u32>,
    homing: bool,
    fitted: bool,
    copied: Option<Graph>,
    watched: Option<u32>,
    shows: bool,
    shape: i32,
    turn: [f32; 2],
    away: f32,
    big: bool,
    still: bool,
    time: f32,
    wanted: String,
    sent: String,
    changed_at: f64,
    cooked_at: f64,
    seen_at: f64,
    moves: bool,
    knobs: Vec<[f32; 4]>,
    tiles: Vec<Tile>,
    cells: HashMap<u32, [u32; 4]>,
    baked: Baked,
    ready: bool,
    flaws: Vec<(u32, String)>,
    rest: Rect,
}

impl Default for Easel {
    fn default() -> Self {
        Self {
            batch: None,
            tinted: None,
            graph: Graph::default(),
            path: PathBuf::new(),
            edition: 0,
            dirty: false,
            sights: HashMap::new(),
            listing: false,
            shelved: false,
            shut: Vec::new(),
            picked: Vec::new(),
            hold: Hold::None,
            last: None,
            finder: None,
            typing: None,
            naming: None,
            homing: false,
            fitted: false,
            copied: None,
            watched: None,
            shows: true,
            shape: 1,
            turn: [0.5, -0.35],
            away: 4.0,
            big: false,
            still: false,
            time: 0.0,
            wanted: String::new(),
            sent: String::new(),
            changed_at: 0.0,
            cooked_at: 0.0,
            seen_at: -10.0,
            moves: false,
            knobs: Vec::new(),
            tiles: Vec::new(),
            cells: HashMap::new(),
            baked: Baked::Nothing,
            ready: false,
            flaws: Vec::new(),
            rest: Rect::default(),
        }
    }
}

fn socket_word(language: Language, key: &'static str) -> &'static str {
    find(language, key).unwrap_or(key)
}

impl Easel {
    fn home(&self, cards: &[Card], only: &[u32], rest: Rect) -> ([f32; 2], f32) {
        let Some(bounds) = view::bounds(cards, only) else {
            return ([rest.w * 0.5, rest.h * 0.5], 1.0);
        };
        let free = result::place_of(self, Rect::new(0.0, 0.0, rest.w, rest.h));
        let room = free.map_or(rest.w, |place| place.x).max(rest.w * 0.5);
        let zoom = ((room - 50.0) / bounds.w.max(1.0))
            .min((rest.h - 50.0) / bounds.h.max(1.0))
            .clamp(0.3, 1.0);
        let left = ((room - bounds.w * zoom) * 0.5).max(25.0);
        let top = ((rest.h - bounds.h * zoom) * 0.5).max(25.0);
        ([left - bounds.x * zoom, top - bounds.y * zoom], zoom)
    }

    pub fn describe(&self) -> Value {
        let sight = self.sights.get(&self.path).copied();
        let (pan, zoom) = sight.unwrap_or(([0.0; 2], 1.0));
        let view = View {
            rest: self.rest,
            pan,
            zoom,
        };
        let origin = view.origin();
        let spot = |at: [f32; 2]| [0, 1].map(|axis| origin[axis] + at[axis] * zoom);
        let nodes = self.graph.nodes.iter().map(|node| {
            let card = view::card(node);
            let ends = |ends: &[[f32; 2]]| ends.iter().map(|at| spot(*at)).collect::<Vec<_>>();
            json!({
                "is": node.kind.id, "id": node.id, "pick": node.kind.picks.get(node.pick).map(|pick| pick.0),
                "at": spot([card.rect.x + 40.0, card.rect.y + 10.0]), "ins": ends(&card.ins), "outs": ends(&card.outs),
                "values": node.values, "off": node.off, "shut": node.shut, "name": node.name,
                "picked": self.picked.contains(&node.id),
            })
        });
        let baked = match self.baked {
            Baked::Nothing => "nothing",
            Baked::Waiting => "waiting",
            Baked::Fresh => "fresh",
            Baked::Broken(_) => "broken",
        };
        json!({
            "nodes": nodes.collect::<Vec<_>>(), "wires": self.graph.wires.len(), "frames": self.graph.frames.len(),
            "baked": baked, "flaws": self.flaws, "zoom": zoom, "settled": self.wanted == self.sent,
            "watched": self.watched, "moves": self.moves,
        })
    }

    fn take(&mut self, path: &Path, edition: u64, text: &str) -> bool {
        if self.path == path && self.edition == edition {
            return true;
        }
        let Some((graph, true)) = Graph::read(text) else {
            return false;
        };
        if self.path != path {
            self.picked.clear();
            self.watched = None;
            self.fitted = false;
            self.listing = false;
        }
        let known: Vec<u32> = graph.nodes.iter().map(|node| node.id).collect();
        self.picked.retain(|id| known.contains(id));
        (self.graph, self.edition, self.dirty) = (graph, edition, false);
        self.path = path.to_owned();
        (self.hold, self.typing, self.finder) = (Hold::None, None, None);
        true
    }

    fn tools(&mut self, ui: &mut Ui, work: &Work, mut bar: Rect) -> (Option<bool>, bool) {
        ui.draw.fill(bar, 0.0, Theme::panel());
        let mut rest = bar.inset(6.0, 4.0);
        let tone = if self.shelved { Tone::Quiet } else { Tone::Main };
        if ui.icon_button(
            "shades-shelf",
            rest.take_left(28.0),
            Icon::Stack,
            tone,
            work.t("shades.shelf"),
        ) {
            self.shelved = !self.shelved;
        }
        rest.take_left(8.0);
        for (listing, key) in [(false, "blocks.nodes"), (true, "shades.glsl")] {
            let tone = if self.listing == listing {
                Tone::Main
            } else {
                Tone::Plain
            };
            if ui.button(("shades-look", listing), rest.take_left(66.0), work.t(key), tone) {
                self.listing = listing;
            }
            rest.take_left(4.0);
        }
        let mut by_hand = false;
        if self.listing {
            let words = work.t("shades.byhand");
            let wide = ui.sign_width(words);
            by_hand = ui.sign_button("shades-hand", rest.take_left(wide), Icon::Pen, words, Tone::Plain);
        }
        let tone = if self.shows { Tone::Main } else { Tone::Quiet };
        if ui.icon_button(
            "shades-shows",
            rest.take_right(28.0),
            Icon::Ball,
            tone,
            work.t("shades.shows"),
        ) {
            self.shows = !self.shows;
        }
        if ui.icon_button(
            "shades-home",
            rest.take_right(28.0),
            Icon::Target,
            Tone::Quiet,
            work.t("blocks.home"),
        ) {
            self.homing = true;
        }
        let mut travel = None;
        for (icon, back, key) in [(Icon::Redo, false, "act.redo"), (Icon::Undo, true, "act.undo")] {
            if ui.icon_button(
                ("shades-travel", back),
                rest.take_right(28.0),
                icon,
                Tone::Quiet,
                work.t(key),
            ) {
                travel = Some(back);
            }
        }
        ui.draw.fill(bar.take_bottom(1.0), 0.0, Theme::edge());
        (travel, by_hand)
    }
}

fn listing(ui: &mut Ui, text: &str, rect: Rect) {
    let row = 20.0;
    ui.draw.fill(rect, 0.0, Theme::ground());
    let offset = ui.scroll("shades-code", rect, text.lines().count() as f32 * row + 40.0);
    let painted = crate::desk::paint_all(text.lines(), crate::tongue::Tongue::Shader);
    ui.draw.push_clip(rect);
    for (index, (line, pieces)) in text.lines().zip(painted).enumerate() {
        let y = rect.y + 24.0 + index as f32 * row - offset;
        if y > rect.y - row && y < rect.bottom() + row {
            crate::desk::paint_line(ui, line, &pieces, [rect.x + 18.0, y], 13.0);
        }
    }
    ui.draw.pop_clip();
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect) {
    let mut easel = std::mem::take(&mut work.easel);
    let now = ui.now();
    let Some(page) = work.desk.page() else {
        work.easel = easel;
        return;
    };
    let path = page.path.clone();
    if !easel.take(&path, page.text.edition, &page.text.text) {
        work.easel = easel;
        return;
    }
    easel.seen_at = now;
    let mut rest = rect;
    let (mut travel, by_hand) = easel.tools(ui, work, rest.take_top(36.0));
    if let Some((id, input, color)) = easel.tinted.take()
        && let Some(value) = easel
            .graph
            .node_mut(id)
            .and_then(|node| node.values.get_mut(input))
    {
        *value = view::from_screen(color);
        easel.dirty = true;
    }
    if easel.listing {
        listing(ui, code::build(&easel.graph).as_str(), rest);
    } else {
        let taken = (!easel.shelved && rest.w > 760.0)
            .then(|| rest.take_left(shelf::WIDE))
            .and_then(|list| shelf::show(ui, work, &mut easel, list));
        let resized = (easel.rest.w - rest.w).abs() > 40.0 || (easel.rest.h - rest.h).abs() > 40.0;
        easel.homing |= easel.fitted && resized;
        easel.rest = rest;
        if let Some(kind) = taken {
            easel.hold = Hold::New(kind);
        }
        let cards: Vec<Card> = easel.graph.nodes.iter().map(view::card).collect();
        let sight = easel.sights.get(&path).copied();
        let homing = std::mem::take(&mut easel.homing) || sight.is_none();
        let (pan, zoom) = match sight {
            Some(sight) if !homing => sight,
            _ => easel.home(&cards, &easel.picked, rest),
        };
        easel.fitted |= homing;
        let mut view = View { rest, pan, zoom };
        ui.draw.fill(rest, 0.0, Theme::ground());
        ui.draw.push_clip(rest);
        let panel = result::place_of(&easel, rest);
        if let Some(panel) = panel {
            ui.covers.push(panel);
        }
        if ui.over(rest) && ui.pointer.scroll != 0.0 {
            view.scale(ui.pointer.at, ui.pointer.scroll);
        }
        dots(ui, rest, [view.pan, [view.zoom; 2]]);
        easel.work_on(ui, work, &mut view);
        if panel.is_some() {
            ui.covers.pop();
        }
        if let Some(panel) = panel {
            result::show(ui, work, &mut easel, panel);
        }
        ui.draw.pop_clip();
        if (ui.pressed() || ui.right_pressed()) && !ui.over(rect) && easel.finder.is_none() {
            work.desk.focused = false;
        }
        if let Some(finder) = easel.finder.take() {
            let (left, answer) = finder.show(ui, work.language);
            easel.finder = left;
            if let Some((want, answer)) = answer {
                easel.follow(ui, work, want, answer, &view);
            }
        }
        if work.desk.focused && !ui.is_typing() && !ui.blocked() && easel.finder.is_none() {
            travel = travel.or(easel.keys(ui, work, &view));
        }
        easel.fitted &= view.pan == pan && view.zoom == zoom;
        easel.sights.insert(path, (view.pan, view.zoom));
        let origin = view.origin();
        let cards: Vec<Card> = easel.graph.nodes.iter().map(view::card).collect();
        easel.cook(now, &cards, |card| {
            let place = card.rect;
            let left = origin[0] + place.x * view.zoom;
            let top = origin[1] + place.y * view.zoom;
            left < rest.right()
                && top < rest.bottom()
                && left + place.w * view.zoom > rest.x
                && top + place.h * view.zoom > rest.y
        });
    }
    let quiet = !ui.pointer.down && work.picker.is_none() && matches!(easel.hold, Hold::None);
    if let Some(page) = work.desk.page() {
        if by_hand {
            page.put_whole(&code::build(&easel.graph), now);
            easel.path = PathBuf::new();
        } else if let Some(back) = travel {
            page.travel(back, now);
        } else if easel.dirty && quiet {
            let text = easel.graph.write(&code::build(&easel.graph));
            page.put_whole(&text, now);
            (easel.dirty, easel.edition) = (false, page.text.edition);
        }
    }
    work.easel = easel;
}

pub fn painted(graph: &Graph) -> String {
    graph.write(&code::build(graph))
}

fn pick_color(work: &mut Work, (id, input): (u32, usize), near: Rect, color: [f32; 3]) {
    let field = format!("{id}:{input}");
    work.picker = Some(Picker::new("Shade", &field, near, view::to_screen(color)));
}

#[cfg(test)]
mod tests;

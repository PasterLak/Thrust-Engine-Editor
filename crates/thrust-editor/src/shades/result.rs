use super::code::{self, LINES};
use super::view::Card;
use super::{Easel, socket_word};
use crate::work::Work;
use thrust_ui::{Baked, Batch, Icon, Rect, Theme, Tile, Tone, Ui, id};

const RESULT: [u32; 4] = [0, 0, 560, 560];
const CELL: [u32; 2] = [160, 112];
const COLUMNS: u32 = 10;
const ROWS: u32 = 11;
const PAUSE: f64 = 0.12;
const BEAT: f64 = 0.03;
const FAR: f32 = 4.0;

pub fn cell(index: usize) -> Option<[u32; 4]> {
    let mut left = index as u32;
    for row in 0..ROWS {
        let first = if row < 5 { 4 } else { 0 };
        let room = COLUMNS - first;
        if left < room {
            let [w, h] = CELL;
            return Some([(first + left) * w, row * h, w, h]);
        }
        left -= room;
    }
    None
}

impl Easel {
    pub(super) fn cook(&mut self, now: f64, cards: &[Card], seen: impl Fn(&Card) -> bool) {
        let preview = code::preview(&self.graph);
        if preview.source != self.wanted {
            self.wanted.clone_from(&preview.source);
            self.changed_at = now;
        }
        self.moves = preview.moves && !self.still;
        if self.moves {
            self.time += (now - self.cooked_at).clamp(0.0, 0.1) as f32;
        }
        self.cells.clear();
        let mut tiles = Vec::new();
        for (index, card) in cards.iter().filter(|card| card.picture.is_some()).enumerate() {
            let Some(place) = cell(index) else { break };
            self.cells.insert(card.id, place);
            if seen(card) {
                let round = preview.round.contains(&card.id);
                tiles.push(Tile {
                    place,
                    chosen: card.id as i32,
                    shape: i32::from(round),
                    camera: [0.0, 0.0, FAR],
                });
            }
        }
        let watched = self.watched.filter(|id| self.graph.node(*id).is_some());
        self.watched = watched;
        tiles.push(Tile {
            place: RESULT,
            chosen: watched.map_or(-1, |id| id as i32),
            shape: self.shape,
            camera: [self.turn[0], self.turn[1], self.away],
        });
        let source = (self.wanted != self.sent && now - self.changed_at >= PAUSE).then(|| {
            self.sent.clone_from(&self.wanted);
            self.wanted.clone()
        });
        let settled = self.wanted == self.sent;
        let waits = self.baked == Baked::Waiting;
        let changed = self.knobs != preview.knobs || self.tiles != tiles;
        let beat = self.moves && now - self.cooked_at >= BEAT;
        if source.is_some() || (settled && (waits || changed || beat)) {
            self.knobs.clone_from(&preview.knobs);
            self.tiles.clone_from(&tiles);
            self.cooked_at = now;
            self.batch = Some(Batch {
                source,
                knobs: preview.knobs,
                tiles,
                time: self.time,
            });
        }
    }

    pub fn hear(&mut self, baked: Baked) {
        match &baked {
            Baked::Broken(log) => {
                let flaws = thrust_play::shade::flaws(log);
                self.flaws = flaws
                    .into_iter()
                    .map(|flaw| (flaw.line / LINES, flaw.text))
                    .collect();
                if self.flaws.is_empty() {
                    let first = log.lines().next().unwrap_or_default();
                    self.flaws.push((0, first.to_owned()));
                }
            }
            Baked::Fresh => {
                self.flaws.clear();
                self.ready = true;
            }
            _ => {}
        }
        self.baked = baked;
    }

    pub fn wakes(&self, now: f64) -> bool {
        let shown = now - self.seen_at < 0.5;
        shown
            && (self.baked == Baked::Waiting
                || self.wanted != self.sent
                || (self.moves && now - self.cooked_at >= BEAT))
    }

    pub fn is_left(&self, now: f64) -> bool {
        now - self.seen_at > 2.0 && !self.sent.is_empty()
    }

    pub fn forget(&mut self) {
        self.sent.clear();
        self.wanted.clear();
        self.tiles.clear();
        self.baked = Baked::Nothing;
        self.ready = false;
    }
}

pub fn place_of(easel: &Easel, rest: Rect) -> Option<Rect> {
    if !easel.shows || rest.w < 420.0 || rest.h < 260.0 {
        return None;
    }
    let side: f32 = if easel.big { 440.0 } else { 220.0 };
    let share = if easel.big { 0.5 } else { 0.3 };
    let side = side.min((rest.w * share).max(130.0)).min(rest.h - 70.0);
    Some(Rect::new(
        rest.right() - side - 12.0,
        rest.y + 12.0,
        side,
        side + 30.0,
    ))
}

pub fn show(ui: &mut Ui, work: &Work, easel: &mut Easel, place: Rect) {
    ui.draw.shadow(place, 8.0, 12.0);
    ui.draw.fill(place, 8.0, Theme::panel());
    ui.draw.frame(place, 8.0, 1.0, Theme::edge());
    let mut rest = place;
    let mut head = rest.take_top(30.0).inset(6.0, 3.0);
    for (icon, shape, key) in [
        (Icon::Ball, 1, "shades.ball"),
        (Icon::Box, 2, "shades.box"),
        (Icon::Plane, 3, "shades.plane"),
    ] {
        let tone = if easel.shape == shape {
            Tone::Main
        } else {
            Tone::Quiet
        };
        if ui.icon_button(key, head.take_left(25.0), icon, tone, work.t(key)) {
            easel.shape = shape;
            if shape == 3 {
                easel.turn[1] = easel.turn[1].min(-0.7);
            }
        }
        head.take_left(2.0);
    }
    if ui.icon_button(
        "shades-big",
        head.take_right(25.0),
        Icon::Wide,
        if easel.big { Tone::Main } else { Tone::Quiet },
        work.t("shades.big"),
    ) {
        easel.big = !easel.big;
    }
    let (icon, key) = if easel.still {
        (Icon::Play, "shades.run")
    } else {
        (Icon::Pause, "shades.stop")
    };
    if ui.icon_button(
        "shades-time",
        head.take_right(27.0),
        icon,
        Tone::Quiet,
        work.t(key),
    ) {
        easel.still = !easel.still;
    }
    if let Some(id) = easel.watched {
        let node = easel.graph.node(id);
        let name = node.map_or("", |node| super::view::title(work.language, node.kind));
        let label = Rect::new(head.x + 4.0, head.y, head.w - 8.0, head.h);
        ui.draw.label(label, name, Theme::SMALL, Theme::accent(), 0.5);
    }
    let picture = rest.inset(1.0, 0.0);
    if easel.ready {
        let place = Rect::new(picture.x, picture.y, picture.w, picture.h - 1.0);
        ui.draw.baked(place, 7.0, RESULT);
    }
    if let Some((node, flaw)) = easel.flaws.first() {
        let mut bar = picture;
        let bar = bar.take_bottom(24.0);
        ui.draw.fill(bar, 0.0, [70, 20, 22, 235]);
        let name = easel
            .graph
            .node(*node)
            .map(|node| format!("{}: ", super::view::title(work.language, node.kind)));
        let text = format!("{}{flaw}", name.unwrap_or_default());
        ui.draw
            .label(bar.inset(8.0, 0.0), &text, Theme::SMALL, Theme::text(), 0.0);
    } else if !easel.ready {
        let text = socket_word(work.language, "shades.waiting");
        ui.draw.label(picture, text, Theme::SMALL, Theme::faint(), 0.5);
    }
    let held = ui.touch(id("shades-result"), picture);
    ui.tooltip(held, picture, work.t("shades.result"));
    if held.down {
        easel.turn[0] -= held.moved[0] * 0.012;
        easel.turn[1] = (easel.turn[1] - held.moved[1] * 0.012).clamp(-1.5, 1.5);
    }
    if held.doubled {
        (easel.turn, easel.away) = ([0.5, -0.35], FAR);
    }
    if held.over && ui.pointer.scroll != 0.0 {
        easel.away = (easel.away * 0.9f32.powf(ui.pointer.scroll)).clamp(2.0, 9.0);
        ui.pointer.scroll = 0.0;
    }
}

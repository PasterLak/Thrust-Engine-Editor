mod craft;
mod snap;
mod tools;

use crate::carry;
use crate::library::Cargo;
use crate::work::Work;
pub use craft::Craft;
use craft::Edge;
use serde_json::{Value, json};
use snap::{Guide, moved, settle, sized};
use thrust_core::math::Vec2;
use thrust_play::SCREEN;
use thrust_ui::{Rect, Theme, Typed, Ui, id, with_alpha};
pub use tools::{frame, sign};

const GRIPS: [[f32; 2]; 8] = [
    [-1.0, -1.0],
    [0.0, -1.0],
    [1.0, -1.0],
    [-1.0, 0.0],
    [1.0, 0.0],
    [-1.0, 1.0],
    [0.0, 1.0],
    [1.0, 1.0],
];
const REACH: f32 = 8.0;
const WORDS: &str = "board-words";

enum Hold {
    Move(Vec<(u32, Rect)>, Rect),
    Size(Sizing),
}

struct Sizing {
    id: u32,
    grip: [f32; 2],
    start: Rect,
    letters: f32,
}

#[derive(Default)]
pub struct Board {
    screen: usize,
    rect: Rect,
    hold: Option<Hold>,
    boxing: Option<[f32; 2]>,
    writing: Option<u32>,
    begin: Option<u32>,
    twice: Option<u32>,
    bringing: Option<&'static str>,
    loose: bool,
}

fn around(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    rects.reduce(|one, two| {
        let (x, y) = (one.x.min(two.x), one.y.min(two.y));
        Rect::new(
            x,
            y,
            one.right().max(two.right()) - x,
            one.bottom().max(two.bottom()) - y,
        )
    })
}

fn between([x, y]: [f32; 2], [across, down]: [f32; 2]) -> Rect {
    Rect::new(x.min(across), y.min(down), (x - across).abs(), (y - down).abs())
}

fn touches(one: &Rect, two: &Rect) -> bool {
    one.x < two.right() && two.x < one.right() && one.y < two.bottom() && two.y < one.bottom()
}

fn spot(rect: Rect, [x, y]: [f32; 2]) -> Vec2 {
    let [across, down] = rect.center();
    Vec2::new(x - across, down - y) * SCREEN / rect.w.min(rect.h).max(1.0)
}

fn grips(place: Rect) -> [Rect; 8] {
    let [x, y] = place.center();
    GRIPS.map(|[across, down]| {
        let center = [x + across * place.w * 0.5, y + down * place.h * 0.5];
        Rect::new(center[0] - 4.0, center[1] - 4.0, 8.0, 8.0)
    })
}

impl Work {
    pub fn is_board(&self) -> bool {
        self.board.is_some() && !self.running
    }

    pub fn open_board(&mut self) {
        if !self.running {
            self.board.get_or_insert_default();
            self.through_game = true;
        }
    }

    fn can_size(&self, id: u32) -> bool {
        let rows = self.part(id, "Rows");
        let fits = rows.is_some_and(|rows| rows.get("fits").and_then(Value::as_bool) == Some(true));
        let laid = matches!(self.laid.get(&id), Some(thrust_play::Laid::At(_, shrink)) if *shrink < 1.0);
        !fits && !laid
    }

    fn resize(&mut self, sizing: &Sizing, to: Rect, rect: Rect) {
        let unit = rect.w.min(rect.h).max(1.0) / SCREEN;
        let id = sizing.id;
        let tidy = |value: f32| (f64::from(value) * 100.0).round() / 100.0;
        if self.has_part(id, "Sprite") {
            let parent = self.document.state.find(id).map_or(0, |thing| thing.parent);
            let (above, ..) = self.global(parent).to_scale_rotation_translation();
            let above = above.abs().max(thrust_core::math::Vec3::splat(1e-4));
            let Some(place) = self.part(id, "Place") else {
                return;
            };
            let deep = place["scale"][2].as_f64().unwrap_or(1.0);
            let scale = json!([tidy(to.w / unit / above.x), tidy(to.h / unit / above.y), deep]);
            self.set_field(id, "Place", "scale", scale, "size");
        } else {
            let size = sizing.letters * to.h / sizing.start.h.max(1.0);
            self.set_field(id, "Text", "size", json!(tidy(size.max(0.05))), "size");
        }
        if !self.has_part(id, "Dock") && self.list_around(id).is_none() {
            self.haul(id, spot(rect, to.center()), rect, 100.0, "size");
        }
    }

    fn write_words(&mut self, id: u32, words: &str) {
        if self.has_part(id, "Text") {
            self.set_field(id, "Text", "words", words.into(), "");
        }
    }
}

fn bring(ui: &mut Ui, work: &mut Work, board: &mut Board, rect: Rect) {
    let Some(kind) = board.bringing else { return };
    let at = ui.pointer.at;
    if ui.pointer.down {
        if ui.travelled() {
            let name = work.word("add", kind);
            let wide = ui.draw.width(&name, Theme::SIZE) + 24.0;
            let place = Rect::new(at[0] - wide * 0.5, at[1] - 14.0, wide, 28.0);
            let was = ui.draw.lift(true);
            ui.draw.push_clip(ui.screen);
            ui.draw.fill(place, 6.0, with_alpha(Theme::accent(), 220));
            ui.draw
                .label(place, &name, Theme::SIZE, Theme::on(Theme::accent()), 0.5);
            ui.draw.pop_clip();
            ui.draw.lift(was);
        }
        return;
    }
    board.bringing = None;
    let dropped = ui.travelled();
    if dropped && !rect.contains(at) {
        return;
    }
    work.add_gui(kind);
    if dropped && !matches!(kind, "menu") {
        work.haul(work.selection, spot(rect, at), rect, 10.0, "haul");
    }
}

fn writes(ui: &mut Ui, work: &mut Work, board: &mut Board, rect: Rect) -> bool {
    if let Some(own) = board.begin.take()
        && let Some(text) = work.part(own, "Text")
    {
        ui.focus(WORDS, thrust_wire::text(&text, "words"));
        board.writing = Some(own);
        return true;
    }
    let Some(own) = board.writing else {
        return false;
    };
    let Some(place) = work.piece_box(own, rect) else {
        board.writing = None;
        ui.stop_typing();
        return false;
    };
    let field = place.middle(place.w.clamp(200.0, 520.0), 32.0);
    let away = ui.pressed() && !field.contains(ui.pointer.at);
    let words = ui.typed_in(WORDS).map(str::to_owned);
    let left = ui.take(Typed::Escape) || words.is_none();
    let done = ui.take(Typed::Enter) || away;
    if left || done {
        if let Some(words) = words.filter(|_| done) {
            work.write_words(own, &words);
        }
        ui.stop_typing();
        board.writing = None;
        return away;
    }
    ui.live_field(WORDS, field, "");
    true
}

fn nudge(ui: &mut Ui, work: &mut Work, chosen: &[(u32, Rect)], rect: Rect) {
    let step = if ui.pointer.modifiers.shift { 1.0 } else { 0.1 };
    for (key, way) in [
        (Typed::Left, [-1.0, 0.0]),
        (Typed::Right, [1.0, 0.0]),
        (Typed::Up, [0.0, 1.0]),
        (Typed::Down, [0.0, -1.0]),
    ] {
        if ui.take(key) {
            for (id, place) in chosen {
                let to = spot(rect, place.center()) + Vec2::from(way) * step;
                work.haul(*id, to, rect, 100.0, "haul");
            }
        }
    }
}

fn lines(ui: &mut Ui, rect: Rect, guides: &[Guide]) {
    for guide in guides {
        let line = match guide {
            Guide::Across(y) => Rect::new(rect.x, *y - 0.5, rect.w, 1.0),
            Guide::Down(x) => Rect::new(*x - 0.5, rect.y, 1.0, rect.h),
        };
        ui.draw.fill(line, 0.0, Theme::accent());
    }
}

fn pull(ui: &mut Ui, work: &mut Work, board: &mut Board, seen: &[(u32, Rect)], rect: Rect) {
    let Some(hold) = &board.hold else { return };
    let from = ui.pressed_place();
    let at = ui.pointer.at;
    let way = [at[0] - from[0], at[1] - from[1]];
    if !ui.travelled() {
        return;
    }
    let own: Vec<u32> = match hold {
        Hold::Move(held, _) => held.iter().map(|(id, _)| *id).collect(),
        Hold::Size(sizing) => vec![sizing.id],
    };
    let family = work.document.state.families(&own);
    let others = seen.iter().filter(|(id, _)| !family.contains(id));
    let others: Vec<_> = others.map(|(_, place)| *place).collect();
    let snaps = board.loose == ui.pointer.modifiers.control;
    match hold {
        Hold::Move(held, bounds) => {
            let wanted = moved(*bounds, way);
            let (shift, guides) = settle(wanted, &others, rect, snaps);
            for (id, place) in held {
                let place = moved(moved(*place, way), shift);
                work.haul(*id, spot(rect, place.center()), rect, 100.0, "haul");
            }
            lines(ui, rect, &guides);
        }
        Hold::Size(sizing) => {
            let keep = ui.pointer.modifiers.shift || !work.has_part(sizing.id, "Sprite");
            let (to, guides) = sized(
                sizing.start,
                sizing.grip,
                way,
                (&others, rect),
                (snaps && !keep, keep),
            );
            work.resize(sizing, to, rect);
            lines(ui, rect, &guides);
        }
    }
}

fn mark(ui: &mut Ui, work: &Work, own: u32, place: Rect, rect: Rect) {
    let name = work.document.state.find(own).map_or("", |thing| thing.name());
    let unit = rect.w.min(rect.h).max(1.0) / SCREEN;
    let text = format!("{name}   {:.1} × {:.1}", place.w / unit, place.h / unit);
    let wide = ui.draw.width(&text, 11.0) + 12.0;
    let y = if place.y - 26.0 > rect.y {
        place.y - 26.0
    } else {
        place.bottom() + 8.0
    };
    let plate = Rect::new(place.x - 3.0, y, wide, 18.0);
    ui.draw.fill(plate, 4.0, Theme::accent());
    ui.draw.label(plate, &text, 11.0, Theme::on(Theme::accent()), 0.5);
}

fn start(ui: &Ui, work: &mut Work, board: &mut Board, seen: &[(u32, Rect)], rect: Rect) {
    let at = ui.pointer.at;
    let single = work.chosen().len() == 1;
    if single
        && work.can_size(work.selection)
        && let Some(place) = work.piece_box(work.selection, rect)
    {
        let near = |spot: &Rect| {
            let [x, y] = spot.center();
            (x - at[0]).hypot(y - at[1])
        };
        let corners = grips(place).into_iter().enumerate();
        let best = corners.min_by(|(_, one), (_, two)| near(one).total_cmp(&near(two)));
        if let Some((index, _)) = best.filter(|(_, spot)| near(spot) < REACH) {
            let text = work.part(work.selection, "Text");
            let size = text.and_then(|text| text.get("size")?.as_f64());
            board.hold = Some(Hold::Size(Sizing {
                id: work.selection,
                grip: GRIPS[index],
                start: place,
                letters: size.unwrap_or(0.5) as f32,
            }));
            return;
        }
    }
    let more = ui.pointer.modifiers.shift || ui.pointer.modifiers.control;
    let Some((own, _)) = work.piece_at(at, rect) else {
        if !more {
            work.select(0);
        }
        board.boxing = Some(at);
        return;
    };
    if more {
        work.select_more(own);
    } else if !work.chosen().contains(&own) {
        work.select(own);
    }
    let tops = work.tops();
    let held: Vec<_> = seen.iter().filter(|(id, _)| tops.contains(id)).copied().collect();
    if let Some(bounds) = around(held.iter().map(|(_, place)| *place)) {
        board.hold = Some(Hold::Move(held, bounds));
    }
}

fn outlines(ui: &mut Ui, work: &Work, seen: &[(u32, Rect)], rect: Rect, free: bool) {
    let chosen = work.chosen();
    if free
        && let Some((own, place)) = work.piece_at(ui.pointer.at, rect)
        && !chosen.contains(&own)
    {
        ui.draw.frame(place.inset(-2.0, -2.0), 3.0, 1.5, Theme::hover());
        ui.draw.fill(place, 2.0, with_alpha(Theme::accent(), 26));
    }
    for (own, place) in seen.iter().filter(|(id, _)| chosen.contains(id)) {
        let halo = with_alpha(Theme::ground(), 150);
        ui.draw.frame(place.inset(-2.5, -2.5), 2.0, 4.5, halo);
        ui.draw.frame(place.inset(-1.0, -1.0), 1.0, 1.5, Theme::accent());
        if *own != work.selection {
            continue;
        }
        mark(ui, work, *own, *place, rect);
        if chosen.len() == 1 && work.can_size(*own) {
            for grip in grips(*place) {
                ui.draw.fill(grip, 2.0, Theme::text());
                ui.draw.frame(grip, 2.0, 1.5, Theme::accent());
            }
        }
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect) {
    let Some(mut board) = work.board.take() else {
        return;
    };
    board.rect = rect;
    let half = thrust_play::half_screen(rect.w, rect.h);
    work.laid = work.plan(half);
    if let Some(cargo) = carry::accept(ui, work, rect, |cargo| matches!(cargo, Cargo::Texture(_)))
        && let Cargo::Texture(path) = cargo
    {
        work.add_gui("image");
        work.set_field(work.selection, "Sprite", "picture", path.into(), "");
        work.haul(work.selection, spot(rect, ui.pointer.at), rect, 10.0, "haul");
    }
    bring(ui, work, &mut board, rect);
    let writing = writes(ui, work, &mut board, rect);
    let seen = work.seen_pieces(rect);
    let held = ui.touch(id("board"), rect);
    if held.started && !writing {
        ui.stop_typing();
        work.desk.focused = false;
        start(ui, work, &mut board, &seen, rect);
    }
    if held.doubled
        && !ui.travelled()
        && let Some((own, _)) = work.piece_at(ui.pointer.at, rect)
        && work.has_part(own, "Text")
    {
        board.twice = Some(own);
    }
    pull(ui, work, &mut board, &seen, rect);
    if let Some(from) = board.boxing {
        let area = between(from, ui.pointer.at);
        if ui.travelled() {
            ui.draw.fill(area, 0.0, with_alpha(Theme::accent(), 30));
            ui.draw.frame(area, 0.0, 1.0, Theme::accent());
        }
        if !ui.pointer.down {
            let inside = seen.iter().filter(|(_, place)| touches(place, &area));
            let ids: Vec<_> = inside
                .filter(|(_, place)| place.w < rect.w * 0.98)
                .map(|(id, _)| *id)
                .collect();
            if ui.travelled() && !ids.is_empty() {
                work.choose(ids);
            }
            board.boxing = None;
        }
    }
    if !ui.pointer.down {
        board.hold = None;
        board.begin = board.twice.take().filter(|_| !ui.travelled());
    }
    let quiet = !ui.is_typing() && !ui.blocked() && !work.desk.focused && work.palette.is_none();
    if quiet && work.menu.is_none() {
        let tops = work.tops();
        let chosen: Vec<_> = seen.iter().filter(|(id, _)| tops.contains(id)).copied().collect();
        nudge(ui, work, &chosen, rect);
    }
    let seen = work.seen_pieces(rect);
    let free = held.over && !ui.pointer.down && board.writing.is_none();
    if board.writing.is_none() {
        outlines(ui, work, &seen, rect, free);
    }
    if seen.is_empty() && board.bringing.is_none() {
        let place = rect.middle(rect.w.min(520.0), 40.0);
        ui.draw.fill(place, 8.0, with_alpha(Theme::panel(), 225));
        ui.draw
            .label(place, work.t("board.empty"), Theme::SIZE, Theme::text(), 0.5);
    }
    if ui.over(rect) && ui.right_clicked() {
        let found = work.piece_at(ui.pointer.at, rect).map_or(0, |(own, _)| own);
        if !work.chosen().contains(&found) {
            work.select(found);
        }
        work.menu = Some(craft::menu(work, ui.pointer.at));
    }
    work.board = Some(board);
}

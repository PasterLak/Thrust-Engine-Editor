use super::canvas::Canvas;
use super::nodes::{Graph, links::Seated};
use super::{Bench, Look};
use crate::work::Work;
use thrust_play_build::blocks::{Program, pretty};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, with_alpha};

pub fn fitted(
    ui: &mut Ui,
    program: &Program,
    (nodes, picked): (bool, &[Seated]),
    rect: Rect,
) -> ([f32; 2], f32) {
    ui.draw.push_clip(Rect::new(rect.x, rect.y, 0.0, 0.0));
    let mut canvas = Canvas::new(ui, [0.0; 2], 1.0).knowing(program);
    let places: Vec<Rect> = if nodes {
        let graph = Graph::of(&mut canvas, program);
        let some = graph.cards.iter().any(|card| picked.contains(&card.at));
        let cards = graph.cards.iter();
        let cards = cards.filter(|card| !some || picked.contains(&card.at));
        cards.map(|card| card.rect()).collect()
    } else {
        canvas.stacks(program);
        canvas.hits.iter().map(|(place, _)| *place).collect()
    };
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for place in &places {
        low = [low[0].min(place.x), low[1].min(place.y)];
        high = [high[0].max(place.right()), high[1].max(place.bottom())];
    }
    ui.draw.pop_clip();
    if low[0] > high[0] {
        return ([30.0; 2], 1.0);
    }
    let whole = (rect.w - 60.0) / (high[0] - low[0]).max(1.0);
    let whole = whole.min((rect.h - 60.0) / (high[1] - low[1]).max(1.0));
    let zoom = whole.clamp(if nodes { 0.45 } else { 0.85 }, 1.0);
    ([30.0 - low[0] * zoom, 30.0 - low[1] * zoom], zoom)
}

pub fn tools(ui: &mut Ui, bench: &mut Bench, work: &Work, mut bar: Rect) -> (Option<bool>, bool) {
    ui.draw.fill(bar, 0.0, Theme::panel());
    let mut rest = bar.inset(6.0, 4.0);
    let mut travel = None;
    let tone = if bench.hidden { Tone::Quiet } else { Tone::Main };
    if ui.icon_button(
        "bench-shelf-switch",
        rest.take_left(28.0),
        Icon::Stack,
        tone,
        work.t("blocks.shelf"),
    ) {
        bench.hidden = !bench.hidden;
    }
    rest.take_left(8.0);
    for (look, key) in [
        (Look::Blocks, "blocks.stacks"),
        (Look::Nodes, "blocks.nodes"),
        (Look::Code, "blocks.code"),
    ] {
        let tone = if bench.look == look {
            Tone::Main
        } else {
            Tone::Plain
        };
        if ui.button(key, rest.take_left(66.0), work.t(key), tone) {
            bench.look = look;
        }
        rest.take_left(4.0);
    }
    let home = ui.icon_button(
        "bench-home",
        rest.take_right(28.0),
        Icon::Target,
        Tone::Quiet,
        work.t("blocks.home"),
    );
    for (icon, back, key) in [(Icon::Redo, false, "act.redo"), (Icon::Undo, true, "act.undo")] {
        if ui.icon_button(
            ("bench-travel", back),
            rest.take_right(28.0),
            icon,
            Tone::Quiet,
            work.t(key),
        ) {
            travel = Some(back);
        }
    }
    ui.draw.fill(bar.take_bottom(1.0), 0.0, Theme::edge());
    (travel, home)
}

pub fn listing(ui: &mut Ui, program: &Program, rect: Rect) {
    let text = pretty(program);
    let size = 13.0;
    let row = 21.0;
    let offset = ui.scroll("bench-code", rect, text.lines().count() as f32 * row + 40.0);
    ui.draw.push_clip(rect);
    for (index, line) in text.lines().enumerate() {
        let y = rect.y + 22.0 + index as f32 * row - offset;
        let place = [rect.x + 18.0, y];
        let ink = if line.starts_with("when") || line == "}" {
            Theme::accent()
        } else {
            Theme::text()
        };
        ui.draw.code(line, place, size, ink);
    }
    ui.draw.pop_clip();
}

pub fn dots(ui: &mut Ui, rect: Rect, [pan, zoom]: [[f32; 2]; 2]) {
    let step = 32.0 * zoom[0].max(0.5);
    let (left, top) = (rect.x + pan[0].rem_euclid(step), rect.y + pan[1].rem_euclid(step));
    let mut y = top;
    while y < rect.bottom() {
        let mut x = left;
        while x < rect.right() {
            ui.draw
                .fill(Rect::new(x, y, 2.0, 2.0), 1.0, with_alpha(Theme::text(), 26));
            x += step;
        }
        y += step;
    }
}

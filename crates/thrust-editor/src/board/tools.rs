use super::craft::EDGES;
use super::{Craft, Edge};
use crate::menu::Menu;
use crate::signs;
use crate::work::{Act, Work};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id};

const SHELF: f32 = 176.0;
const BAR: f32 = 42.0;
const ROW: f32 = 34.0;
const PIECES: [&str; 28] = [
    "button", "label", "image", "panel", "switch", "checkbox", "radio", "choice", "dropdown", "slider",
    "field", "number", "notes", "bar", "ring", "hearts", "corner", "list", "roll", "grid", "bag", "data",
    "tabs", "menu", "window", "notice", "hinted", "typing",
];
const SCREENS: [(&str, f32); 6] = [
    ("", 0.0),
    ("16 : 9", 16.0 / 9.0),
    ("4 : 3", 4.0 / 3.0),
    ("21 : 9", 21.0 / 9.0),
    ("9 : 16", 9.0 / 16.0),
    ("9 : 20", 9.0 / 20.0),
];

pub fn sign(edge: Edge) -> Icon {
    match edge {
        Edge::Left => Icon::LineLeft,
        Edge::Center => Icon::LineCenter,
        Edge::Right => Icon::LineRight,
        Edge::Top => Icon::LineTop,
        Edge::Middle => Icon::LineMiddle,
        Edge::Bottom => Icon::LineBottom,
    }
}

fn shelf(ui: &mut Ui, work: &mut Work, rect: Rect) {
    ui.draw.fill(rect, 0.0, Theme::panel());
    ui.draw.fill(
        Rect::new(rect.right() - 1.0, rect.y, 1.0, rect.h),
        0.0,
        Theme::edge(),
    );
    let mut rest = rect.inset(8.0, 6.0);
    let title = rest.take_top(24.0);
    ui.draw
        .label(title, work.t("board.pieces"), Theme::SMALL, Theme::soft(), 0.0);
    let offset = ui.scroll("board-shelf", rest, PIECES.len() as f32 * ROW);
    ui.draw.push_clip(rest);
    for (index, kind) in PIECES.into_iter().enumerate() {
        let row = Rect::new(rest.x, rest.y + index as f32 * ROW - offset, rest.w, ROW - 4.0);
        let held = ui.touch(id(("board-piece", kind)), row);
        let ground = if held.over {
            Theme::hover()
        } else {
            Theme::raised()
        };
        ui.draw.fill(row, Theme::RADIUS, ground);
        let mut inner = row.inset(8.0, 0.0);
        let mark = inner.take_left(18.0);
        ui.icon(signs::of_kind(kind), mark.center(), 14.0, Theme::accent());
        inner.take_left(8.0);
        let name = work.word("add", kind);
        ui.draw.label(inner, &name, Theme::SMALL, Theme::text(), 0.0);
        let about = format!("{name}\n{}\n{}", work.word("piece", kind), work.t("board.take"));
        ui.tooltip(held, row, &about);
        if held.started
            && let Some(board) = &mut work.board
        {
            board.bringing = Some(kind);
        }
    }
    ui.draw.pop_clip();
}

fn bar(ui: &mut Ui, work: &mut Work, rect: Rect, screen: usize) {
    ui.draw.fill(rect, 0.0, Theme::panel());
    ui.draw.fill(
        Rect::new(rect.x, rect.bottom() - 1.0, rect.w, 1.0),
        0.0,
        Theme::edge(),
    );
    let mut rest = rect.inset(8.0, 6.0);
    let done = work.t("board.done");
    let wide = ui.sign_width(done);
    if ui.sign_button("board-done", rest.take_right(wide), Icon::Check, done, Tone::Main) {
        work.act(Act::Board(Craft::Toggle));
    }
    rest.take_right(8.0);
    let name = match SCREENS[screen].0 {
        "" => work.t("board.window"),
        name => name,
    };
    let wide = ui.sign_width(name).max(96.0);
    let place = rest.take_left(wide);
    let held = ui.sign_button("board-screen", place, Icon::Wide, name, Tone::Plain);
    let over = ui.over(place);
    if over {
        ui.tip = Some((place, work.t("board.screen").to_owned()));
    }
    if held {
        let choices = SCREENS.iter().enumerate().map(|(index, (name, _))| {
            let name = if name.is_empty() {
                work.t("board.window")
            } else {
                name
            };
            (name.to_owned(), Act::Board(Craft::Screen(index)), index == screen)
        });
        let choices = choices.collect();
        work.menu = Some(Menu::choices(place, choices));
    }
    rest.take_left(8.0);
    let loose = work.board.as_ref().is_some_and(|board| board.loose);
    let tone = if loose { Tone::Quiet } else { Tone::Main };
    let tip = work.t("board.snap");
    let turned = ui.icon_button("board-snap", rest.take_left(30.0), Icon::Magnet, tone, tip);
    if let Some(board) = &mut work.board {
        board.loose ^= turned;
    }
    if !work.is_piece(work.selection) {
        rest.take_left(14.0);
        ui.draw
            .label(rest, work.t("board.hint"), Theme::SMALL, Theme::faint(), 0.0);
        return;
    }
    let mut marks: Vec<_> = EDGES
        .iter()
        .map(|(edge, key)| (sign(*edge), *key, Craft::Line(*edge)))
        .collect();
    marks.push((Icon::Front, "board.front", Craft::Front));
    marks.push((Icon::Behind, "board.back", Craft::Back));
    if work.has_part(work.selection, "Text") {
        marks.push((Icon::Pen, "board.words", Craft::Words));
    }
    let docked = work.has_part(work.selection, "Dock");
    if docked {
        marks.push((Icon::Pin, "board.free", Craft::Free));
    } else if work.list_around(work.selection).is_none() {
        marks.push((Icon::Pin, "board.stick", Craft::Stick));
    }
    for (index, (icon, key, craft)) in marks.into_iter().enumerate() {
        if rest.w < 34.0 {
            break;
        }
        if index == 0 || index == 3 || index == 6 {
            let line = rest.take_left(13.0);
            ui.draw.fill(line.middle(1.0, line.h - 8.0), 0.0, Theme::edge());
        }
        let tone = if craft == Craft::Free {
            Tone::Main
        } else {
            Tone::Quiet
        };
        if ui.icon_button(("board-tool", key), rest.take_left(30.0), icon, tone, work.t(key)) {
            work.act(Act::Board(craft));
        }
    }
}

pub fn frame(ui: &mut Ui, work: &mut Work, mut rect: Rect) -> Rect {
    let screen = work.board.as_ref().map_or(0, |board| board.screen);
    work.through_game = true;
    ui.draw.push_clip(rect);
    bar(ui, work, rect.take_top(BAR), screen);
    shelf(ui, work, rect.take_left(SHELF));
    ui.draw.fill(rect, 0.0, Theme::ground());
    ui.draw.pop_clip();
    let aspect = SCREENS[screen].1;
    let room = rect.inset(10.0, 10.0);
    if aspect == 0.0 {
        return room;
    }
    let high = room.h.min(room.w / aspect);
    room.middle(high * aspect, high)
}

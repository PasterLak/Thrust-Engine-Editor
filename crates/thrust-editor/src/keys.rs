use crate::arrange::Order;
use crate::dock::Pane;
use crate::grasp::{Kind, latin};
use crate::menu::{self, Menu, item};
use crate::palette::Mode;
use crate::work::{Act, Work};
use std::f32::consts::{FRAC_PI_2, PI};
use thrust_ui::{Icon, Rect, Theme, Tone, Typed, Ui};

const TURN: f32 = PI / 12.0;
const ROW: f32 = 23.0;

const GENERAL: [(&str, &str); 24] = [
    ("Ctrl K", "act.palette"),
    ("Ctrl Shift F", "drawer.search"),
    ("Ctrl S", "act.save"),
    ("F5  ·  Shift F5", "keys.play"),
    ("F10", "act.step"),
    ("F6", "act.game"),
    ("Shift F6", "act.here"),
    ("F4", "act.code"),
    ("F7", "act.build"),
    ("F8", "act.log"),
    ("F9", "drawer.files"),
    ("F11", "act.full"),
    ("F2", "act.rename"),
    ("F", "act.focus"),
    ("Delete", "act.delete"),
    ("End", "act.drop"),
    ("Ctrl Z  ·  Ctrl Y", "keys.undo"),
    ("Ctrl C  ·  Ctrl V", "keys.copy"),
    ("Ctrl D", "act.duplicate"),
    ("Ctrl A", "act.all"),
    ("Ctrl G", "set.snap"),
    ("Ctrl ,", "set.editor"),
    ("Ctrl `", "keys.shell"),
    ("Ctrl =  ·  -  ·  0", "keys.size"),
];
const CODE: [(&str, &str); 7] = [
    ("F12  ·  Shift F12", "keys.go"),
    ("Alt F12", "desk.peek"),
    ("F2", "desk.rename"),
    ("Ctrl F  ·  F3", "keys.find"),
    ("Ctrl Q", "desk.comment"),
    ("Ctrl D", "desk.twice"),
    ("Ctrl W  ·  Ctrl Tab", "keys.pages"),
];
const VIEW: [(&str, &str); 6] = [
    ("keys.hand.right", "keys.fly"),
    ("keys.hand.middle", "keys.orbit"),
    ("keys.hand.shift", "keys.pan"),
    ("keys.hand.control", "keys.zoom"),
    ("keys.hand.drag", "keys.frame"),
    ("Shift  ·  Ctrl", "keys.more"),
];
const BLENDER: [(&str, &str); 25] = [
    ("G  ·  R  ·  S", "keys.grasp"),
    ("X  Y  Z", "keys.axis"),
    ("Shift X Y Z", "keys.plane"),
    ("0 … 9  -  .", "keys.number"),
    ("Shift  ·  Ctrl", "keys.fine"),
    ("Alt G  ·  R  ·  S", "keys.clear"),
    ("Shift D", "keys.twin"),
    ("X", "act.delete"),
    ("Shift A", "things.add"),
    ("A  ·  Alt A", "keys.all"),
    ("Ctrl I", "keys.invert"),
    ("B", "keys.box"),
    ("H  ·  Alt H", "keys.hide"),
    ("Shift H", "keys.alone"),
    ("Ctrl P  ·  Alt P", "keys.parent"),
    ("I  ·  Alt I", "keys.key"),
    ("M", "arrange.group"),
    ("Shift G", "arrange.alike"),
    ("1  ·  3  ·  7", "keys.sides"),
    ("9", "keys.back"),
    ("2 4 6 8", "keys.turn"),
    ("0", "act.game"),
    (".  ·  Home", "keys.near"),
    ("N", "pane.inspector"),
    ("F3  ·  Space", "keys.search"),
];

fn plain(ui: &Ui, work: &mut Work, letter: char) -> bool {
    let at = ui.pointer.at;
    let modifiers = ui.pointer.modifiers;
    let chosen = work.selected().is_some();
    let (yaw, pitch) = (work.flight.yaw, work.flight.pitch);
    let turned = |work: &mut Work, yaw: f32, pitch: f32| {
        if !work.flat {
            work.orbit(work.pivot(), yaw, pitch);
        }
    };
    match latin(letter) {
        'g' => work.grasp(Kind::Move, at),
        'r' => work.grasp(Kind::Turn, at),
        's' => work.grasp(Kind::Scale, at),
        'D' if chosen => {
            work.duplicate_here();
            work.grasp(Kind::Move, at);
        }
        'x' if chosen => {
            let title = work.t("act.delete");
            let list = vec![vec![item(title, "Enter", Act::Delete)]];
            work.menu = Some(Menu::new(at, 170.0, list).picked());
        }
        'A' => work.menu = Some(menu::top(work, 1, at)),
        'a' => work.act(Act::SelectAll),
        'b' => work.framing = true,
        'h' if chosen => work.hide(&work.document.state.families(&work.chosen()), true),
        'm' if chosen => work.arrange(Order::Group),
        'G' if chosen => work.arrange(Order::Alike),
        'H' if chosen => {
            let chosen = work.document.state.families(&work.chosen());
            let others = work.document.state.things.iter().map(|thing| thing.id);
            let others: Vec<_> = others.filter(|id| !chosen.contains(id)).collect();
            work.hide(&others, true);
        }
        'i' if chosen => work.act(Act::Key),
        'n' => work.act(Act::Pane(Pane::Inspector)),
        '1' => work.act(Act::LookFrom(0.0, 0.0)),
        '3' => work.act(Act::LookFrom(FRAC_PI_2, 0.0)),
        '7' => work.act(Act::LookFrom(0.0, -1.55)),
        '9' => work.act(Act::LookFrom(yaw + PI, -pitch)),
        '4' => turned(work, -TURN, 0.0),
        '6' => turned(work, TURN, 0.0),
        '8' => turned(work, 0.0, -TURN),
        '2' => turned(work, 0.0, TURN),
        '0' => work.act(Act::Game),
        '.' | ',' if chosen => work.act(Act::Focus),
        ' ' if !modifiers.shift => work.act(Act::Play),
        _ => return false,
    }
    true
}

fn with_alt(work: &mut Work, letter: char) -> bool {
    match letter {
        'a' => work.select(0),
        'g' => work.clear_place("position", 0.0),
        'r' => work.clear_place("rotation", 0.0),
        's' => work.clear_place("scale", 1.0),
        'h' => {
            let all: Vec<_> = work.document.state.things.iter().map(|thing| thing.id).collect();
            work.hide(&all, false);
        }
        'p' => work.act(Act::SetParent(0)),
        'i' => work.act(Act::Unkey),
        _ => return false,
    }
    true
}

pub fn blender(ui: &mut Ui, work: &mut Work) {
    if ui.pointer.right || (work.through_game && work.running) {
        return;
    }
    let strokes = std::mem::take(&mut ui.pointer.typed);
    let mut strokes = strokes.into_iter();
    for stroke in strokes.by_ref() {
        let modifiers = stroke.modifiers;
        let used = match stroke.typed {
            Typed::Text(letter) => plain(ui, work, letter),
            Typed::Shortcut(letter) if modifiers.alt && !modifiers.control => with_alt(work, letter),
            Typed::Shortcut('i') if modifiers.control => {
                let chosen = work.chosen();
                let all = work.document.state.things.iter().map(|thing| thing.id);
                let others = all.filter(|id| !chosen.contains(id)).collect();
                work.choose(others);
                true
            }
            Typed::Home => {
                work.frame_all();
                true
            }
            Typed::Shortcut('p') if modifiers.control && work.chosen().len() > 1 => {
                work.act(Act::SetParent(work.selection));
                true
            }
            Typed::Function(3) => {
                work.act(Act::Ask(Mode::All));
                true
            }
            _ => false,
        };
        if !used {
            ui.pointer.typed.push(stroke);
        }
        if work.grasp.is_some() || work.menu.is_some() || work.palette.is_some() {
            break;
        }
    }
    ui.pointer.typed.extend(strokes);
}

fn column(
    ui: &mut Ui,
    work: &Work,
    mut rest: Rect,
    lists: &[(&'static str, &[(&'static str, &'static str)])],
) {
    for (title, list) in lists {
        ui.draw.label(
            rest.take_top(28.0),
            work.t(title),
            Theme::SIZE,
            Theme::accent(),
            0.0,
        );
        for (keys, key) in *list {
            let mut row = rest.take_top(ROW);
            let mark = row.take_left(142.0);
            let keys = if keys.starts_with("keys.") {
                work.t(keys)
            } else {
                keys
            };
            ui.draw.label(mark, keys, Theme::SMALL, Theme::text(), 0.0);
            ui.draw.label(row, work.t(key), Theme::SMALL, Theme::soft(), 0.0);
        }
        rest.take_top(10.0);
    }
}

pub fn show(ui: &mut Ui, work: &mut Work) {
    if !work.helping {
        return;
    }
    let place = ui
        .screen
        .middle(860f32.min(ui.screen.w - 30.0), 660f32.min(ui.screen.h - 30.0));
    let away = ui.pressed() && !place.contains(ui.pointer.at);
    let mut shut = away || ui.take(Typed::Escape) || ui.take(Typed::Function(1));
    ui.open_modal(place);
    ui.draw.fill(ui.screen, 0.0, [0, 0, 0, 110]);
    ui.draw.shadow(place, 12.0, 24.0);
    ui.draw.fill(place, 12.0, Theme::panel());
    ui.draw.frame(place, 12.0, 1.0, Theme::edge());
    let mut rest = place.inset(24.0, 16.0);
    let mut head = rest.take_top(34.0);
    let cross = head.take_right(30.0);
    shut |= ui.icon_button("keys-close", cross, Icon::Cross, Tone::Quiet, "");
    ui.draw.label(head, work.t("keys"), 17.0, Theme::text(), 0.0);
    let blender = if work.prefs.blender { BLENDER.len() } else { 0 };
    let usual = GENERAL.len() + VIEW.len() + CODE.len();
    let tall = (114.0 + ROW * usual as f32).max(38.0 + ROW * blender as f32);
    let view = rest;
    let offset = ui.scroll("keys-rows", view, tall);
    ui.draw.push_clip(view);
    rest = Rect::new(view.x, view.y - offset, view.w - 12.0, tall);
    let left = rest.take_left(rest.w * 0.5);
    let (general, view, code): (&[_], &[_], &[_]) = (&GENERAL, &VIEW, &CODE);
    column(
        ui,
        work,
        left,
        &[
            ("keys.general", general),
            ("keys.view", view),
            ("keys.code", code),
        ],
    );
    if work.prefs.blender {
        column(ui, work, rest, &[("keys.blender", &BLENDER)]);
    } else {
        let hint = rest.take_top(28.0);
        ui.draw
            .label(hint, work.t("keys.off"), Theme::SMALL, Theme::faint(), 0.0);
    }
    ui.draw.pop_clip();
    ui.close_modal();
    work.helping = !shut;
}

#[cfg(test)]
pub fn words() -> impl Iterator<Item = &'static str> {
    let lists = GENERAL.iter().chain(&VIEW).chain(&CODE).chain(&BLENDER);
    lists
        .flat_map(|(keys, key)| [Some(*key), keys.starts_with("keys.").then_some(*keys)])
        .flatten()
}

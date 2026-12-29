use crate::library::Cargo;
use crate::menu::for_selection;
use crate::palette::Mode;
use crate::tree::{Row, branch};
use crate::work::{Act, Bond, Work};
use crate::{carry, signs};
use serde_json::Value;
use std::collections::HashSet;
use std::ops::Range;
use thrust_ui::{Icon, Rect, Theme, Tone, Typed, Ui, id, with_alpha};
use thrust_wire::text;

const STEP: f32 = 16.0;
const ARROW: f32 = 14.0;
const MARK: f32 = 18.0;
const BAR: f32 = 11.0;

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect, filter: &mut String) {
    ui.draw.fill(rect, 0.0, Theme::panel());
    ui.draw.fill(
        Rect::new(rect.right() - 1.0, rect.y, 1.0, rect.h),
        0.0,
        Theme::edge(),
    );
    let mut rest = rect.inset(10.0, 10.0);
    let mut head = rest.take_top(28.0);
    if ui.icon_button(
        "add",
        head.take_right(28.0),
        Icon::Plus,
        Tone::Plain,
        work.t("things.add"),
    ) {
        work.act(Act::Ask(Mode::Add));
    }
    head.take_right(6.0);
    let newest = work.document.newest();
    if std::mem::replace(&mut work.newest, newest) < newest {
        filter.clear();
    }
    let wanted = ui.search_field("find", head, filter, work.t("things.find"), work.t("find.clear"));
    rest.take_top(8.0);
    let world = rest.take_top(Theme::ROW);
    let held = ui.touch(id("world"), world);
    if work.selection == 0 {
        ui.draw
            .fill(world, Theme::RADIUS, with_alpha(Theme::accent(), 46));
    } else if held.over {
        ui.draw.fill(world, Theme::RADIUS, Theme::raised());
    }
    let mut line = world.inset(8.0, 0.0);
    let total = work.document.state.things.len().to_string();
    ui.draw
        .label(line.take_right(40.0), &total, Theme::SMALL, Theme::faint(), 1.0);
    let mark = line.take_left(18.0);
    ui.icon(Icon::Globe, mark.center(), 13.0, Theme::accent());
    line.take_left(6.0);
    ui.draw
        .label(line, work.t("world"), Theme::SIZE, Theme::text(), 0.0);
    if held.clicked {
        work.select(0);
    }
    rest.take_top(4.0);
    let spawned = work.status.get("spawned").cloned().unwrap_or(Value::Null);
    let count = spawned.get("count").and_then(Value::as_u64).unwrap_or(0);
    let foreign = spawned.get("rows").and_then(Value::as_array).map_or(0, Vec::len);
    let list = work.listed(&wanted);
    let extra = if count > 0 { foreign + 1 } else { 0 };
    follow(ui, work, &list, rest);
    let offset = ui.scroll("things", rest, (list.len() + extra) as f32 * Theme::ROW);
    ui.draw.push_clip(rest);
    let scrolls = (list.len() + extra) as f32 * Theme::ROW > rest.h;
    let wide = rest.w - if scrolls { BAR } else { 0.0 };
    let place = |index: usize| {
        Rect::new(
            rest.x,
            rest.y + index as f32 * Theme::ROW - offset,
            wide,
            Theme::ROW,
        )
    };
    let first = (offset / Theme::ROW) as usize;
    let seen = (rest.h / Theme::ROW) as usize + 2;
    let mut dropped = None;
    let mut eyes = Vec::new();
    let mut renaming = false;
    let active = branch(&list, work.selection);
    if list.is_empty() && !wanted.is_empty() {
        let line = place(0).inset(8.0, 0.0);
        ui.draw
            .label(line, work.t("things.none"), Theme::SIZE, Theme::faint(), 0.0);
    }
    for (index, row) in list.iter().enumerate().skip(first).take(seen) {
        let rect = place(index);
        let own = id(("thing", row.id, row.crowd.is_some()));
        let mut line = rect.inset(8.0, 0.0);
        line.take_left(row.depth as f32 * STEP);
        if work.rename == Some(row.id) && row.crowd.is_none() {
            renaming = true;
            let name = ("rename", row.id);
            if ui.typed_in(name).is_none() {
                ui.focus(name, &row.name);
            }
            let away = ui.pressed() && !line.contains(ui.pointer.at);
            let ends = away
                || ui
                    .pointer
                    .typed
                    .iter()
                    .any(|stroke| matches!(stroke.typed, Typed::Enter | Typed::Escape));
            if let Some(text) = ui.text_field(name, line, &row.name, "") {
                work.set_field(row.id, "Name", "text", text.into(), "");
            }
            if ends {
                work.rename = None;
            }
            continue;
        }
        if let Some(hidden) = row.look.filter(|hidden| *hidden || ui.over(rect)) {
            let eye = line.take_right(20.0);
            let over = ui.touch(id(("eye", row.id)), eye);
            if over.clicked {
                let all = work.is_chosen(row.id) && row.ids.iter().all(|id| work.is_chosen(*id));
                let ids = if all { work.chosen() } else { row.ids.clone() };
                work.hide(&ids, !hidden);
            }
            ui.tooltip(over, eye, work.t("things.eye"));
            let ink = if over.over { Theme::text() } else { Theme::faint() };
            eyes.push((eye, if hidden { Theme::accent() } else { ink }));
        }
        let arrow = line.take_left(ARROW);
        if row.folded.is_some() && ui.touch(id(("fold", row.id, row.crowd.is_some())), arrow).clicked {
            work.turn(row);
        }
        let held = ui.touch(own, rect);
        let chosen = row.ids.iter().filter(|id| work.is_chosen(**id)).count();
        if chosen == row.ids.len() {
            ui.draw.fill(rect, Theme::RADIUS, with_alpha(Theme::accent(), 46));
        } else if held.over {
            ui.draw.fill(rect, Theme::RADIUS, Theme::raised());
        } else if chosen > 0 {
            ui.draw.fill(rect, Theme::RADIUS, with_alpha(Theme::accent(), 20));
        }
        guides(ui, rect, row.depth, index, active.as_ref());
        name(ui, work, row, line, arrow, chosen);
        let modifiers = ui.pointer.modifiers;
        if held.started && modifiers.shift {
            let place = |id: u32| list.iter().position(|row| row.ids.contains(&id));
            let from = place(work.selection).unwrap_or(index);
            let span = from.min(index)..=from.max(index);
            let mut ids: Vec<_> = list[span].iter().flat_map(|row| row.ids.clone()).collect();
            let mut known = HashSet::new();
            ids.retain(|id| known.insert(*id));
            if index < from {
                ids.reverse();
            }
            work.choose(ids);
        } else if held.started && modifiers.control {
            if row.crowd.is_some() {
                let mut ids = work.chosen();
                ids.retain(|id| !row.ids.contains(id));
                if chosen < row.ids.len() {
                    ids.splice(0..0, row.ids.iter().copied());
                }
                work.choose(ids);
            } else {
                work.select_more(row.id);
            }
        } else {
            let plain = !modifiers.control && !modifiers.shift;
            let picked = held.clicked && !ui.travelled() && plain;
            if work.pointing.is_some() {
                if picked {
                    work.take_pointed(row.id);
                }
            } else if picked || (held.started && chosen < row.ids.len()) {
                work.choose(row.ids.clone());
            }
        }
        if ui.over(rect) && ui.right_clicked() {
            if chosen < row.ids.len() {
                work.choose(row.ids.clone());
            }
            work.menu = Some(for_selection(work, ui.pointer.at));
        }
        if !ui.over(rect) {
            carry::start(ui, work, held, || (Cargo::Thing(row.id), row.name.clone()));
        }
        dropped = dropped.or_else(|| landing(ui, work, rect, row));
        if held.doubled && !modifiers.control && !modifiers.shift {
            work.act(match row.linked && row.crowd.is_none() {
                true => Act::Bond(Bond::Open),
                false => Act::Focus,
            });
        }
    }
    for (eye, ink) in eyes {
        ui.icon(Icon::Eye, eye.center(), 13.0, ink);
    }
    if count > 0 {
        let title = format!("{}: {count}", work.t("things.spawned"));
        ui.draw.label(
            place(list.len()).inset(8.0, 0.0),
            &title,
            Theme::SMALL,
            Theme::live(),
            0.0,
        );
        let rows = spawned.get("rows").and_then(Value::as_array);
        for (index, row) in rows.into_iter().flatten().enumerate() {
            let name = text(row, "name");
            let name = if name.is_empty() {
                work.t("things.unnamed")
            } else {
                name
            };
            ui.draw.label(
                place(list.len() + 1 + index).inset(14.0, 0.0),
                name,
                Theme::SIZE,
                Theme::soft(),
                0.0,
            );
        }
    }
    ui.draw.pop_clip();
    if dropped.is_none() {
        let any = |cargo: &Cargo| {
            !matches!(
                cargo,
                Cargo::Color(_) | Cargo::Part(_) | Cargo::Limb(..) | Cargo::Wire(..)
            )
        };
        dropped = carry::accept(ui, work, rest, any).map(|cargo| (cargo, 0, Zone::Under));
    }
    if (ui.over(rest) || ui.over(world)) && ui.right_clicked() && work.menu.is_none() {
        work.menu = Some(crate::offers::things(work, ui.pointer.at));
    }
    if let Some((cargo, id, zone)) = dropped {
        receive(work, cargo, id, zone);
    }
    if !renaming {
        work.rename = None;
    }
    work.listed.shown = work.selection;
}

fn follow(ui: &mut Ui, work: &Work, list: &[Row], view: Rect) {
    if work.listed.shown == work.selection || work.selection == 0 {
        return;
    }
    let own = work.selection;
    let Some(index) = list
        .iter()
        .rposition(|row| row.id == own || row.crowd.is_some() && row.ids.contains(&own))
    else {
        return;
    };
    let top = index as f32 * Theme::ROW;
    let offset = ui.scrolled("things");
    if top < offset || top + Theme::ROW > offset + view.h {
        ui.scroll_to("things", (top - (view.h - Theme::ROW) * 0.5).max(0.0));
    }
}

fn guides(ui: &mut Ui, rect: Rect, depth: usize, index: usize, active: Option<&(usize, Range<usize>)>) {
    for level in 0..depth {
        let x = rect.x + 8.0 + level as f32 * STEP + 5.0;
        let own = active.is_some_and(|(own, rows)| *own == level && rows.contains(&index));
        let ink = if own {
            with_alpha(Theme::accent(), 170)
        } else {
            with_alpha(Theme::text(), 30)
        };
        ui.draw.fill(Rect::new(x, rect.y, 1.0, rect.h), 0.0, ink);
    }
}

fn name(ui: &mut Ui, work: &Work, row: &Row, mut line: Rect, arrow: Rect, chosen: usize) {
    if let Some(folded) = row.folded {
        let icon = if folded { Icon::Right } else { Icon::Down };
        ui.icon(icon, [arrow.x + 5.0, arrow.center()[1]], 9.0, Theme::soft());
    }
    let hidden = row.look == Some(true);
    let ink = match (hidden, chosen > 0) {
        (_, true) => Theme::accent(),
        (true, false) => Theme::faint(),
        (false, false) => signs::ink_of(row.icon),
    };
    ui.icon(row.icon, line.take_left(MARK).center(), 13.0, ink);
    line.take_left(6.0);
    for (icon, _) in [(Icon::Key, row.moving), (Icon::Keep, row.linked)]
        .into_iter()
        .filter(|(_, shown)| *shown)
    {
        ui.icon(icon, line.take_right(18.0).center(), 11.0, Theme::faint());
    }
    let said = format!("“{}”", row.said);
    let (text, ink) = if row.name.is_empty() {
        let ink = if hidden { Theme::faint() } else { Theme::soft() };
        let usual = match (row.icon, &row.crowd) {
            (Icon::Pen, Some(_)) => "part.Text",
            _ => "things.unnamed",
        };
        match row.said.as_str() {
            "" => (work.t(usual), Theme::faint()),
            _ => (said.as_str(), ink),
        }
    } else if hidden {
        (row.name.as_str(), Theme::faint())
    } else {
        (row.name.as_str(), Theme::text())
    };
    let more = if row.crowd.is_some() {
        let one = row.ids.iter().position(|id| *id == work.selection);
        match one.filter(|_| chosen == 1) {
            Some(one) => format!("×{}  ·  #{}", row.inside, one + 1),
            None => format!("×{}", row.inside),
        }
    } else if row.number > 0 {
        format!("#{}  {}", row.number, row.path)
    } else if row.folded == Some(true) {
        row.inside.to_string()
    } else {
        row.path.clone()
    };
    let wide = ui.draw.width(text, Theme::SIZE);
    let kept = if row.path.is_empty() && !more.is_empty() {
        ui.draw.width(&more, Theme::SMALL) + 10.0
    } else {
        0.0
    };
    let place = line.take_left((wide + 1.0).min((line.w - kept).max(0.0)));
    ui.draw.label(place, text, Theme::SIZE, ink, 0.0);
    line.take_left(10.0);
    if line.w > 12.0 {
        ui.draw.label(line, &more, Theme::SMALL, Theme::faint(), 0.0);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    Before,
    Into,
    Under,
}

fn landing(ui: &mut Ui, work: &mut Work, rect: Rect, row: &Row) -> Option<(Cargo, u32, Zone)> {
    let whole = row.crowd.is_some();
    let moving = match &work.cargo {
        Some((Cargo::Thing(id), _)) => !row.ids.contains(id),
        Some((cargo, _)) => {
            let shared = matches!(cargo, Cargo::Material(_) | Cargo::Color(_) | Cargo::Part(_));
            let fits = work.fits_thing(cargo) && (shared || !whole);
            let cargo = if fits {
                carry::accept(ui, work, rect, |_| true)
            } else {
                None
            };
            if whole && let Some(cargo) = cargo {
                give_all(work, &row.ids, cargo);
                return None;
            }
            return cargo.map(|cargo| (cargo, row.id, Zone::Into));
        }
        None => return None,
    };
    if !moving || !ui.over(rect) {
        return None;
    }
    let share = (ui.pointer.at[1] - rect.y) / rect.h;
    if share < 0.3 || whole {
        let line = Rect::new(rect.x, rect.y - 1.0, rect.w, 3.0);
        ui.draw.fill(line, 1.5, Theme::accent());
        work.aimed = true;
        let cargo = if ui.pointer.down { None } else { work.cargo.take() };
        return cargo.map(|(cargo, _)| (cargo, row.id, Zone::Before));
    }
    carry::accept(ui, work, rect, |_| true).map(|cargo| (cargo, row.id, Zone::Into))
}

fn give_all(work: &mut Work, ids: &[u32], cargo: Cargo) {
    if let Cargo::Color(color) = cargo {
        let merge = format!("color {}", work.document.changes);
        work.set_fields(ids, "Look", "color", &serde_json::json!(color), &merge);
    } else {
        work.choose(ids.to_vec());
        work.put_cargo(cargo, None);
    }
}

fn receive(work: &mut Work, cargo: Cargo, id: u32, zone: Zone) {
    match (cargo, zone) {
        (Cargo::Thing(own), Zone::Before) => {
            let parent = work.document.state.find(id).map_or(0, |thing| thing.parent);
            work.reorder(own, Some(id), parent);
        }
        (Cargo::Thing(own), _) => {
            if !work.is_chosen(own) {
                work.select(own);
            }
            work.act(Act::SetParent(id));
        }
        (cargo, Zone::Into) => work.give_thing(id, cargo),
        (cargo, _) => work.put_cargo(cargo, None),
    }
}

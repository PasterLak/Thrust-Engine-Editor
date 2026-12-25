use crate::document::Thing;
use crate::library::Cargo;
use crate::menu::for_selection;
use crate::palette::{Mode, score};
use crate::work::{Act, Work};
use crate::{carry, signs};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use thrust_ui::{Icon, Rect, Theme, Tone, Typed, Ui, id, with_alpha};
use thrust_wire::text;

#[derive(Default)]
pub struct Listed {
    edition: u64,
    wanted: String,
    folded: HashSet<u32>,
    rows: Arc<Vec<Row>>,
}

struct Row {
    id: u32,
    depth: usize,
    name: String,
    icon: Icon,
    look: Option<bool>,
    folded: Option<bool>,
}

fn look_of(thing: &Thing) -> Option<bool> {
    let look = thing.parts.get("Look")?;
    Some(look.get("hidden").and_then(Value::as_bool).unwrap_or(false))
}

type Family<'a> = HashMap<u32, Vec<&'a Thing>>;

fn gather(family: &Family, folds: Option<&HashSet<u32>>, parent: u32, depth: usize, rows: &mut Vec<Row>) {
    if depth > 32 {
        return;
    }
    for thing in family.get(&parent).into_iter().flatten() {
        let folded = folds.is_some_and(|folds| folds.contains(&thing.id));
        rows.push(Row {
            id: thing.id,
            depth,
            name: thing.name().to_owned(),
            icon: signs::of_thing(thing),
            look: look_of(thing),
            folded: family.contains_key(&thing.id).then_some(folded),
        });
        if !folded {
            gather(family, folds, thing.id, depth + 1, rows);
        }
    }
}

fn rows(work: &Work, wanted: &str) -> Vec<Row> {
    let things = &work.document.state.things;
    let mut rows = Vec::with_capacity(things.len());
    if things.iter().all(|thing| thing.parent == 0) {
        let plain = things.iter().map(|thing| Row {
            id: thing.id,
            depth: 0,
            name: thing.name().to_owned(),
            icon: signs::of_thing(thing),
            look: look_of(thing),
            folded: None,
        });
        rows.extend(plain);
    } else {
        let mut family = Family::new();
        for thing in things {
            family.entry(thing.parent).or_default().push(thing);
        }
        let folds = wanted.is_empty().then_some(&work.folded);
        gather(&family, folds, 0, 0, &mut rows);
    }
    if !wanted.is_empty() {
        rows.retain(|row| score(&row.name, wanted).is_some());
        for row in &mut rows {
            (row.depth, row.folded) = (0, None);
        }
    }
    rows
}

fn listed(work: &mut Work, wanted: &str) -> Arc<Vec<Row>> {
    let (edition, old) = (work.document.edition, &work.listed);
    if old.edition != edition || old.wanted != wanted || old.folded != work.folded {
        work.listed = Listed {
            edition,
            wanted: wanted.to_owned(),
            folded: work.folded.clone(),
            rows: Arc::new(rows(work, wanted)),
        };
    }
    work.listed.rows.clone()
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect, filter: &mut String) {
    ui.draw.fill(rect, 0.0, Theme::PANEL);
    ui.draw.fill(
        Rect::new(rect.right() - 1.0, rect.y, 1.0, rect.h),
        0.0,
        Theme::EDGE,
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
    if let Some(text) = ui.text_field("find", head, filter, work.t("things.find")) {
        *filter = text;
    }
    let wanted = ui.typed_in("find").unwrap_or(filter).to_owned();
    rest.take_top(8.0);
    let world = rest.take_top(Theme::ROW);
    let held = ui.touch(id("world"), world);
    if work.selection == 0 {
        ui.draw.fill(world, Theme::RADIUS, with_alpha(Theme::ACCENT, 46));
    } else if held.over {
        ui.draw.fill(world, Theme::RADIUS, Theme::RAISED);
    }
    let mut line = world.inset(8.0, 0.0);
    let mark = line.take_left(18.0);
    ui.icon(Icon::Globe, mark.center(), 13.0, Theme::ACCENT);
    line.take_left(6.0);
    ui.draw
        .label(line, work.t("world"), Theme::SIZE, Theme::TEXT, 0.0);
    if held.clicked {
        work.select(0);
    }
    rest.take_top(4.0);
    let spawned = work.status.get("spawned").cloned().unwrap_or(Value::Null);
    let count = spawned.get("count").and_then(Value::as_u64).unwrap_or(0);
    let foreign = spawned.get("rows").and_then(Value::as_array).map_or(0, Vec::len);
    let list = listed(work, &wanted);
    let extra = if count > 0 { foreign + 1 } else { 0 };
    let offset = ui.scroll("things", rest, (list.len() + extra) as f32 * Theme::ROW);
    ui.draw.push_clip(rest);
    let place = |index: usize| {
        Rect::new(
            rest.x,
            rest.y + index as f32 * Theme::ROW - offset,
            rest.w,
            Theme::ROW,
        )
    };
    let first = (offset / Theme::ROW) as usize;
    let seen = (rest.h / Theme::ROW) as usize + 2;
    let mut dropped = None;
    let mut eyes = Vec::new();
    for (index, row) in list.iter().enumerate().skip(first).take(seen) {
        let rect = place(index);
        let own = id(("thing", row.id));
        let mut line = rect.inset(8.0, 0.0);
        line.take_left(row.depth as f32 * 14.0);
        if work.rename == Some(row.id) {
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
                work.act(Act::Hide(row.id));
            }
            ui.tooltip(over, eye, work.t("things.eye"));
            let ink = if over.over { Theme::TEXT } else { Theme::FAINT };
            eyes.push((eye, if hidden { Theme::ACCENT } else { ink }));
        }
        let mark = line.take_left(18.0);
        let fold = row
            .folded
            .map(|folded| (folded, ui.touch(id(("fold", row.id)), mark)));
        if let Some((folded, held)) = fold
            && held.clicked
            && !(folded && work.folded.remove(&row.id))
        {
            work.folded.insert(row.id);
        }
        let held = ui.touch(own, rect);
        if work.is_chosen(row.id) {
            ui.draw.fill(rect, Theme::RADIUS, with_alpha(Theme::ACCENT, 46));
        } else if held.over {
            ui.draw.fill(rect, Theme::RADIUS, Theme::RAISED);
        }
        let ink = if work.is_chosen(row.id) {
            Theme::ACCENT
        } else {
            Theme::FAINT
        };
        if let Some(folded) = row.folded {
            let icon = if folded { Icon::Right } else { Icon::Down };
            ui.icon(icon, [mark.x + 3.0, mark.center()[1]], 8.0, Theme::SOFT);
            ui.icon(row.icon, [mark.right(), mark.center()[1]], 13.0, ink);
            line.take_left(8.0);
        } else {
            ui.icon(row.icon, mark.center(), 13.0, ink);
        }
        line.take_left(6.0);
        let (name, ink) = if row.name.is_empty() {
            (work.t("things.unnamed"), Theme::FAINT)
        } else {
            (row.name.as_str(), Theme::TEXT)
        };
        ui.draw.label(line, name, Theme::SIZE, ink, 0.0);
        let modifiers = ui.pointer.modifiers;
        if held.started && modifiers.shift {
            let place = |id: u32| list.iter().position(|row| row.id == id);
            let from = place(work.selection).unwrap_or(index);
            let span = from.min(index)..=from.max(index);
            let mut ids: Vec<_> = list[span].iter().map(|row| row.id).collect();
            if index < from {
                ids.reverse();
            }
            work.choose(ids);
        } else if held.started && modifiers.control {
            work.select_more(row.id);
        } else {
            let plain = !modifiers.control && !modifiers.shift;
            let picked = held.clicked && !ui.travelled() && plain;
            if picked || (held.started && !work.is_chosen(row.id)) {
                work.select(row.id);
            }
        }
        if ui.over(rect) && ui.right_clicked() {
            if !work.is_chosen(row.id) {
                work.select(row.id);
            }
            work.menu = Some(for_selection(work, ui.pointer.at));
        }
        if !ui.over(rect) {
            carry::start(ui, work, held, || (Cargo::Thing(row.id), row.name.clone()));
        }
        dropped = dropped.or_else(|| landing(ui, work, rect, row));
        if held.doubled && !modifiers.control && !modifiers.shift {
            work.act(Act::Focus);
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
            Theme::LIVE,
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
                Theme::SOFT,
                0.0,
            );
        }
    }
    ui.draw.pop_clip();
    if dropped.is_none() {
        let any = |cargo: &Cargo| !matches!(cargo, Cargo::Color(_) | Cargo::Part(_));
        dropped = carry::accept(ui, work, rest, any).map(|cargo| (cargo, 0, Zone::Under));
    }
    if let Some((cargo, id, zone)) = dropped {
        receive(work, cargo, id, zone);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    Before,
    Into,
    Under,
}

fn landing(ui: &mut Ui, work: &mut Work, rect: Rect, row: &Row) -> Option<(Cargo, u32, Zone)> {
    let moving = match &work.cargo {
        Some((Cargo::Thing(id), _)) => *id != row.id,
        Some((cargo, _)) => {
            let fits = work.fits_thing(cargo);
            let cargo = if fits {
                carry::accept(ui, work, rect, |_| true)
            } else {
                None
            };
            return cargo.map(|cargo| (cargo, row.id, Zone::Into));
        }
        None => return None,
    };
    if !moving || !ui.over(rect) {
        return None;
    }
    let share = (ui.pointer.at[1] - rect.y) / rect.h;
    if share < 0.3 {
        let line = Rect::new(rect.x, rect.y - 1.0, rect.w, 3.0);
        ui.draw.fill(line, 1.5, Theme::ACCENT);
        work.aimed = true;
        let cargo = if ui.pointer.down { None } else { work.cargo.take() };
        return cargo.map(|(cargo, _)| (cargo, row.id, Zone::Before));
    }
    carry::accept(ui, work, rect, |_| true).map(|cargo| (cargo, row.id, Zone::Into))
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

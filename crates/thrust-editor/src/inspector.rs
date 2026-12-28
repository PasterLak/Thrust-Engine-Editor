use crate::colors::Picker;
use crate::library::Cargo;
use crate::limbs::{self, Limb};
use crate::menu::{Item, Menu, item};
use crate::palette::Mode;
use crate::work::{Act, Bond, MATERIAL, Work, blank_material};
use crate::{carry, cars, graphs, joints, limits, refs, signals, signs};
use serde_json::{Value, json};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id, with_alpha};
use thrust_wire::text;

const LABEL: f32 = 104.0;
const GAP: f32 = 4.0;

const WALKER_STATE: [&str; 5] = ["going", "wish", "rest", "walks", "home"];
const ACTOR_SHOWN: [&str; 15] = [
    "playing",
    "clip",
    "repeat",
    "pace",
    "fade",
    "standing",
    "walking",
    "running",
    "walk_speed",
    "run_speed",
    "smooth",
    "falling",
    "in_place",
    "gesture",
    "gesture_from",
];

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Number(bool),
    Count,
    Toggle,
    Text,
    Thing,
    Choice(Vec<String>),
    List,
    Numbers(usize),
    Other,
}

pub struct Card {
    name: String,
    removable: bool,
    fields: Vec<(String, Kind, Value)>,
}

fn kind_of(text: &str) -> Kind {
    match text {
        "bool" => Kind::Toggle,
        "[String]" | "[text]" | "[string]" => Kind::List,
        "String" | "text" | "string" => Kind::Text,
        "entity" | "entity or null" => Kind::Thing,
        "f32" | "f64" => Kind::Number(false),
        "Vec2" => Kind::Numbers(2),
        "Vec3" => Kind::Numbers(3),
        "Vec4" | "Quat" => Kind::Numbers(4),
        _ if text.contains('|') => Kind::Choice(text.split('|').map(str::to_owned).collect()),
        _ if text.starts_with('u') && text[1..].parse::<u32>().is_ok() => Kind::Count,
        _ if text.starts_with('i') && text[1..].parse::<u32>().is_ok() => Kind::Number(true),
        _ => Kind::Other,
    }
}

fn split(kind: &str) -> Vec<(String, String)> {
    let Some(inner) = kind.strip_prefix('{').and_then(|kind| kind.strip_suffix('}')) else {
        return if kind.is_empty() {
            Vec::new()
        } else {
            vec![(String::new(), kind.to_owned())]
        };
    };
    let (mut depth, mut start, mut pieces) = (0, 0, Vec::new());
    for (index, letter) in inner.char_indices() {
        match letter {
            '{' | '[' | '<' | '(' => depth += 1,
            '}' | ']' | '>' | ')' => depth -= 1,
            ',' if depth == 0 => {
                pieces.push(&inner[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    pieces.push(&inner[start..]);
    let named = pieces
        .into_iter()
        .filter_map(|piece| piece.trim().split_once(": "));
    named
        .map(|(name, kind)| (name.to_owned(), kind.to_owned()))
        .collect()
}

fn card(name: &str, kind: &str, blank: &Value, value: &Value, removable: bool) -> Card {
    let fields = split(kind).into_iter().map(|(field, kind)| {
        let found = if field.is_empty() {
            Some(value)
        } else {
            value.get(&field)
        };
        let found = found
            .or_else(|| blank.get(&field))
            .cloned()
            .unwrap_or(Value::Null);
        let kind = match (kind_of(&kind), &found) {
            (_, found) if refs::is_named(name, &field) || refs::is_reference(found) => Kind::Thing,
            (Kind::Other, Value::String(_)) => Kind::Text,
            (Kind::Other, Value::Number(_)) => Kind::Number(false),
            (Kind::Other, Value::Bool(_)) => Kind::Toggle,
            (kind, _) => kind,
        };
        (field, kind, found)
    });
    Card {
        name: name.to_owned(),
        removable,
        fields: fields.collect(),
    }
}

fn cards(work: &Work) -> Vec<Card> {
    if let Some(value) = work.material_value() {
        let mut material = card("Material", MATERIAL, &blank_material(), &value, false);
        let names = std::iter::once(String::new()).chain(work.shaders.keys().cloned());
        for (field, kind, _) in &mut material.fields {
            if field == "shader" {
                *kind = Kind::Choice(names.clone().collect());
            }
        }
        let shader = work.shader_worn().map(|(shader, own)| {
            let dials = shader.shade.iter().flat_map(|shade| &shade.dials);
            let fields = dials.map(|dial| {
                let kind = match dial.usual.len() {
                    1 => Kind::Number(false),
                    count => Kind::Numbers(count),
                };
                let value = own
                    .get(&dial.name)
                    .cloned()
                    .unwrap_or_else(|| crate::work::usual_of(dial));
                (dial.name.clone(), kind, value)
            });
            Card {
                name: "Shader".into(),
                removable: false,
                fields: fields.collect(),
            }
        });
        let traits = crate::traits::rows(&value).map(|(field, on)| (field, Kind::Toggle, json!(on)));
        let traits = Card {
            name: crate::traits::PART.into(),
            removable: false,
            fields: traits.collect(),
        };
        return std::iter::once(material).chain(shader).chain([traits]).collect();
    }
    let group = if work.selection == 0 { "world" } else { "parts" };
    let kinds = work.catalogue.get(group).and_then(Value::as_array);
    let mut found = Vec::new();
    for kind in kinds.into_iter().flatten() {
        let (name, blank) = (text(kind, "name"), kind.get("value").unwrap_or(&Value::Null));
        if work.is_flat() && matches!(name, "Weather" | "Picture" | "Graphics") {
            continue;
        }
        let value = if work.selection == 0 {
            let own = work
                .live_world(name)
                .or_else(|| work.document.state.world.get(name));
            let own = own.cloned();
            Some(work.lit(0, name, own.unwrap_or_else(|| blank.clone())))
        } else if name == "Name" {
            None
        } else {
            work.part(work.selection, name)
        };
        if let Some(value) = value {
            let shaped = name != "Look" || text(&value, "shape") == "Model";
            let mut card = card(name, text(kind, "kind"), blank, &value, work.selection != 0);
            let finished = name == "Look" && !text(&value, "material").is_empty();
            let own = ["texture", "color", "roughness", "metal", "glow", "tiles"];
            card.fields.retain(|(field, ..)| {
                (shaped || field != "model")
                    && field != "memory"
                    && !(name == "CharacterController"
                        && matches!(field.as_str(), "floor" | "wall" | "roof" | "landed"))
                    && !(name == "CameraArm" && matches!(field.as_str(), "made" | "reach"))
                    && !(name == "Bar" && field == "changed")
                    && !(name == "Mind" && matches!(field.as_str(), "given" | "answer"))
                    && !(name == "Walker" && WALKER_STATE.contains(&field.as_str()))
                    && !(name == "Actor" && !ACTOR_SHOWN.contains(&field.as_str()))
                    && !(name == "Field" && field == "done")
                    && !(name == "Joint" && !joints::shows(&value, field))
                    && cars::shows(work.flat, name, &value, field)
                    && !(name == "Tracked" && field != "follows")
                    && !(name == "Track"
                        && matches!(field.as_str(), "frames" | "lines" | "cues" | "home" | "at"))
                    && !(name == "Land" && matches!(field.as_str(), "heights" | "paint" | "cells"))
                    && !(name == "Tiles" && matches!(field.as_str(), "map" | "kinds" | "moving"))
                    && !(name == "Body" && !work.flat && matches!(field.as_str(), "one_way" | "through"))
                    && !(finished && own.contains(&field.as_str()))
            });
            if name == "Actor" {
                let look = work.part(work.selection, "Look");
                let model = look.as_ref().map(|look| text(look, "model")).unwrap_or_default();
                let moves = work.moves.get(model).into_iter().flatten().cloned();
                let moves: Vec<_> = std::iter::once(String::new()).chain(moves).collect();
                let joints = work.joints.get(model).into_iter().flatten().cloned();
                let joints: Vec<_> = std::iter::once(String::new()).chain(joints).collect();
                let clips = ["clip", "standing", "walking", "running", "falling", "gesture"];
                let fields = card.fields.iter_mut();
                for (_, kind, _) in fields.filter(|(field, ..)| clips.contains(&field.as_str())) {
                    *kind = Kind::Choice(moves.clone());
                }
                for (_, kind, _) in card
                    .fields
                    .iter_mut()
                    .filter(|(field, ..)| field == "gesture_from")
                {
                    *kind = Kind::Choice(joints.clone());
                }
            }
            if name == signals::PART {
                let rows = signals::rows(work, &value).into_iter();
                let rows = rows.map(|(field, row, value)| {
                    let kind = match row {
                        signals::Row::Pick(choices) => Kind::Choice(choices),
                        signals::Row::Words => Kind::Text,
                        signals::Row::Number => Kind::Number(false),
                        signals::Row::Switch => Kind::Toggle,
                    };
                    (field, kind, value)
                });
                card.fields = rows.collect();
            }
            if name == "Press" {
                let scenes = std::iter::once(String::new()).chain(work.scenes.iter().cloned());
                for (field, kind, _) in &mut card.fields {
                    match field.as_str() {
                        "scene" => *kind = Kind::Choice(scenes.clone().collect()),
                        "rebinds" => {
                            let first = [String::new(), thrust_play::ALL_BACK.to_owned()];
                            *kind = Kind::Choice(first.into_iter().chain(work.actions()).collect());
                        }
                        _ => {}
                    }
                }
            }
            found.push(card);
        }
    }
    found
}

fn speed(field: &str) -> f64 {
    match field {
        "rotation" | "angle" => 0.5,
        "hour" => 0.03,
        "power" | "speed" => 0.1,
        "tiles" => 0.01,
        "sky_turn" | "wind_turn" => 0.5,
        "brightness" => 0.01,
        "contrast" | "saturation" | "exposure" | "warmth" | "tint" | "occlusion" | "softness" | "shafts"
        | "blur" | "subsurface" => 0.004,
        "scatter" => 0.0001,
        "bulb" | "clearance" | "ior" => 0.005,
        "roughness" | "coat" | "sheen" | "brushed" | "verge" | "metal" | "clouds" | "mist" | "rain"
        | "snow" | "wind" | "snowfall" | "wetness" | "aurora" | "autumn" | "rainbow" => 0.004,
        _ => 0.02,
    }
}

pub fn is_color(field: &str) -> bool {
    field == "back" || field.contains("color") || field.contains("colour")
}

struct Change {
    part: String,
    field: String,
    value: Value,
    merge: bool,
}

fn numbers(
    ui: &mut Ui,
    work: &mut Work,
    name: (&str, &str, u32),
    rect: Rect,
    value: &Value,
    count: usize,
) -> Option<(Value, bool)> {
    let list = value.as_array()?;
    let mut rest = rect;
    let field = name.1;
    if is_color(field) && count == 3 {
        let swatch = rest.take_left(22.0);
        let color = |index: usize| (list[index].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0) as u8;
        ui.draw
            .fill(swatch.inset(1.0, 4.0), 4.0, [color(0), color(1), color(2), 255]);
        rest.take_left(GAP);
        let held = ui.touch(id((name, "swatch")), swatch);
        if held.over {
            ui.draw.frame(swatch.inset(0.0, 3.0), 5.0, 1.0, Theme::text());
        }
        let own = thrust_wire::numbers::<3>(Some(value)).unwrap_or_default();
        carry::start(ui, work, held, || {
            (Cargo::Color(own), crate::colors::hex(own, None))
        });
        if held.clicked && !ui.travelled() {
            work.picker = Some(Picker::new(name.0, field, rect, own));
        }
        return crate::colors::row(ui, work, name, rest, own).map(|value| (value, true));
    }
    let width = (rest.w - GAP * (count as f32 - 1.0)) / count as f32;
    let step = speed(field);
    let mut out = None;
    for index in 0..count.min(list.len()) {
        let place = Rect::new(rest.x + index as f32 * (width + GAP), rest.y, width, rest.h);
        let mark = Theme::AXES.get(index).copied();
        let own = list[index].as_f64().unwrap_or(0.0);
        if let Some(next) = ui.number((name, index), place, own, step, mark) {
            let mut list = list.clone();
            list[index] = json!(next);
            out = Some((Value::Array(list), true));
        }
    }
    out
}

fn control(
    ui: &mut Ui,
    work: &mut Work,
    name: (&str, &str, u32),
    rect: Rect,
    kind: &Kind,
    value: &Value,
) -> Option<(Value, bool)> {
    match kind {
        Kind::Count => {
            let next = ui.number(name, rect, value.as_f64().unwrap_or(0.0), 0.1, None)?;
            Some((json!(next.round().clamp(0.0, f64::from(u32::MAX)) as u64), true))
        }
        Kind::Number(whole) => {
            let own = value.as_f64().unwrap_or(0.0);
            let next = ui.number(name, rect, own, if *whole { 0.1 } else { speed(name.1) }, None)?;
            Some(if *whole {
                (json!(next.round() as i64), true)
            } else {
                (json!(next), true)
            })
        }
        Kind::Toggle => {
            let on = value.as_bool().unwrap_or(false);
            ui.toggle(name, rect, on).then(|| (json!(!on), false))
        }
        Kind::List => {
            let items = value.as_array().into_iter().flatten().filter_map(Value::as_str);
            let own = items.collect::<Vec<_>>().join(", ");
            let next = ui.text_field(name, rect, &own, work.t("blocks.items"))?;
            let items = next.split(',').map(str::trim).filter(|item| !item.is_empty());
            Some((items.collect(), false))
        }
        Kind::Thing => refs::field(ui, work, name, rect, value),
        Kind::Text => {
            let own = value.as_str().unwrap_or_default();
            if matches!(
                (name.0, name.1),
                ("Look", "model" | "texture" | "material")
                    | (
                        "Sound" | "Scan" | "Screen" | "Scatter" | "Decals" | "Rooms" | "Profile",
                        "file"
                    )
                    | ("Rooms", "light")
                    | ("Picture", "sky" | "snow_material")
                    | ("Sprite" | "Tiles" | "Lens", "picture")
                    | ("Material", "texture" | "normal" | "arm" | "height")
            ) {
                let mut rest = rect;
                let pick = rest.take_right(28.0);
                rest.take_right(GAP);
                if ui.icon_button(
                    (name, "pick"),
                    pick,
                    Icon::Folder,
                    Tone::Plain,
                    work.t("palette.pick"),
                ) {
                    work.act(Act::Ask(Mode::File(name.0.into(), name.1.into())));
                }
                if matches!(name.1, "material" | "snow_material") && !own.is_empty() {
                    let edit = rest.take_right(28.0);
                    rest.take_right(GAP);
                    let tip = work.t("material.edit");
                    if ui.icon_button((name, "edit"), edit, Icon::Pen, Tone::Plain, tip) {
                        work.act(Act::EditMaterial(own.to_owned()));
                    }
                }
                return ui
                    .text_field(name, rest, own, "—")
                    .map(|text| (text.into(), false));
            }
            ui.text_field(name, rect, own, "")
                .map(|text| (text.into(), false))
        }
        Kind::Choice(choices) => {
            let own = value.as_str().unwrap_or_default();
            let word = |work: &Work, choice: &str| match (name.0, name.1) {
                (signals::PART, field) => signals::shown(work, field, choice),
                ("Press", "rebinds") => work.word("action", choice),
                _ => work.word("add", choice),
            };
            let shown = word(work, own);
            let held = ui.touch(id(name), rect);
            ui.draw.fill(
                rect,
                Theme::RADIUS,
                if held.over {
                    Theme::hover()
                } else {
                    Theme::raised()
                },
            );
            let mut inner = rect.inset(8.0, 0.0);
            let mark = inner.take_right(14.0);
            ui.icon(Icon::Down, mark.center(), 9.0, Theme::soft());
            if name.1 == "shape" {
                let mark = inner.take_left(16.0);
                ui.icon(signs::of_kind(own), mark.center(), 13.0, Theme::accent());
                inner.take_left(6.0);
            }
            ui.draw.label(inner, &shown, Theme::SIZE, Theme::text(), 0.0);
            if held.clicked {
                let act =
                    |choice: &String| Act::SetField(name.0.into(), name.1.into(), choice.clone().into());
                let rows = choices
                    .iter()
                    .map(|choice| (word(work, choice), act(choice), choice == own));
                let menu = Menu::choices(rect, rows.collect());
                work.menu = Some(menu);
            }
            None
        }
        Kind::Numbers(count) => numbers(ui, work, name, rect, value, *count),
        Kind::Other => {
            ui.draw
                .label(rect, &value.to_string(), Theme::SMALL, Theme::faint(), 0.0);
            None
        }
    }
}

fn key_button(ui: &mut Ui, work: &Work, line: &mut Rect, part: &str, field: &str) -> bool {
    let place = line.take_right(20.0);
    line.take_right(GAP);
    let held = ui.touch(id(("field-key", part, field)), place);
    let known = work.mark_at(part, field);
    let ink = match known {
        Some(_) => Theme::accent(),
        None if held.over => Theme::text(),
        None => Theme::faint(),
    };
    let ([x, y], size) = (place.center(), 5.0);
    let points = [
        [x - size, y],
        [x, y - size],
        [x + size, y],
        [x, y + size],
        [x - size, y],
    ];
    if known == Some(true) {
        ui.draw.triangle([points[0], points[1], points[2]], ink);
        ui.draw.triangle([points[0], points[3], points[2]], ink);
    } else {
        ui.draw.path(&points, 1.2, ink);
    }
    ui.tooltip(held, place, work.t("inspector.key"));
    held.clicked
}

fn wire_marks(ui: &mut Ui, work: &mut Work, line: &mut Rect, field: &str, act: &mut Option<Act>) {
    let Some((index, field)) = field.split_once('.') else {
        return;
    };
    let index = index.parse().unwrap_or(0);
    if !matches!(field, "when" | "to") {
        return;
    }
    let place = line.take_right(22.0);
    line.take_right(GAP);
    if field == "when" {
        let tip = work.t("signal.drop");
        if ui.icon_button(("unwire", index), place, Icon::Cross, Tone::Quiet, tip) {
            *act = Some(Act::Unwire(index));
        }
        return;
    }
    let held = ui.touch(id(("wire", index)), place);
    let ink = if held.over || held.down {
        Theme::accent()
    } else {
        Theme::soft()
    };
    ui.icon(Icon::Target, place.center(), 14.0, ink);
    ui.tooltip(held, place, work.t("signal.plug"));
    let (from, name) = (work.selection, work.t("signal.plug.name").to_owned());
    carry::start(ui, work, held, || (Cargo::Wire(from, index), name));
}

fn group_menu(ui: &mut Ui, work: &mut Work, line: &mut Rect, field: &str, value: &Value) {
    let place = line.take_right(22.0);
    line.take_right(GAP);
    let tip = work.t("group.known");
    if !ui.icon_button(("group", field), place, Icon::Down, Tone::Quiet, tip) {
        return;
    }
    let own: Vec<_> = value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let rows = work.groups().into_iter().map(|name| {
        let marked = own.contains(&name.as_str()) || value.as_str() == Some(&name);
        let next: Value = if field == "group" {
            if marked { "".into() } else { name.clone().into() }
        } else {
            let mut next: Vec<_> = own.iter().filter(|known| **known != name).copied().collect();
            if !marked {
                next.push(&name);
            }
            json!(next)
        };
        (name, Act::SetField("Body".into(), field.into(), next), marked)
    });
    let rows: Vec<_> = rows.collect();
    if rows.is_empty() {
        let words = work.t("group.none");
        return work.tell(words, crate::work::Mood::Good);
    }
    let wide = Rect::new(line.x, line.y, line.w + 26.0, line.h);
    work.menu = Some(Menu::choices(wide, rows));
}

fn bond(ui: &mut Ui, work: &mut Work, rest: &mut Rect) {
    let Some((name, count)) = work.bond_changes() else {
        return;
    };
    let mut row = rest.take_top(30.0);
    row.take_top(4.0);
    let mark = row.take_left(18.0);
    ui.icon(Icon::Keep, mark.center(), 13.0, Theme::accent());
    let more = row.take_right(26.0);
    let quiet = Tone::Quiet;
    if ui.icon_button("bond-all", more, Icon::Target, quiet, work.t("bond.all")) {
        work.act(Act::Bond(Bond::All));
    }
    let place = row.take_right(26.0);
    if ui.icon_button("bond-open", place, Icon::Film, quiet, work.t("bond.open")) {
        work.act(Act::Bond(Bond::Open));
    }
    if count != Some(0) {
        let place = row.take_right(26.0);
        if ui.icon_button("bond-pull", place, Icon::Undo, quiet, work.t("bond.pull")) {
            work.act(Act::Bond(Bond::Pull));
        }
        let place = row.take_right(26.0);
        if ui.icon_button("bond-push", place, Icon::Up, Tone::Main, work.t("bond.push")) {
            work.act(Act::Bond(Bond::Push));
        }
    }
    row.take_left(4.0);
    let state = match count {
        None => work.t("bond.missing").to_owned(),
        Some(0) => String::new(),
        Some(count) => format!("{}: {count}", work.t("bond.changes")),
    };
    let text = format!("{}  {state}", name.replace('_', " "));
    ui.draw.label(row, &text, Theme::SMALL, Theme::soft(), 0.0);
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect) {
    ui.draw.fill(rect, 0.0, Theme::panel());
    let mut rest = rect.inset(12.0, 10.0);
    let selection = work.selection;
    let moving = work.is_animating();
    let head = rest.take_top(30.0);
    if let Some(material) = work.material.clone() {
        let mut head = head;
        let tip = work.t("material.delete");
        if ui.icon_button(
            "material-delete",
            head.take_right(28.0),
            Icon::Trash,
            Tone::Quiet,
            tip,
        ) {
            work.act(Act::DeleteMaterial(material.clone()));
        }
        ui.draw
            .label(head, &material.replace('_', " "), 16.0, Theme::text(), 0.0);
    } else if let Some(thing) = work.selected() {
        let name = thing.name().to_owned();
        if let Some(text) = ui.text_field(("name", selection), head, &name, work.t("things.unnamed")) {
            work.set_field(selection, "Name", "text", text.into(), "");
        }
    } else {
        let mut head = head;
        let mark = head.take_left(18.0);
        ui.icon(Icon::Globe, mark.center(), 16.0, Theme::accent());
        head.take_left(8.0);
        ui.draw.label(head, work.t("world"), 16.0, Theme::text(), 0.0);
    }
    if work.material.is_none() {
        bond(ui, work, &mut rest);
    }
    let count = work.chosen().len();
    if count > 1 {
        let text = format!("{}: {count}", work.t("inspector.many"));
        ui.draw
            .label(rest.take_top(24.0), &text, Theme::SMALL, Theme::accent(), 0.0);
    }
    if work.running {
        let tip = rest.take_top(24.0);
        ui.draw.dot([tip.x + 5.0, tip.center()[1]], 3.5, Theme::live());
        let mut line = tip;
        line.take_left(16.0);
        ui.draw
            .label(line, work.t("inspector.live"), 11.0, Theme::soft(), 0.0);
        let held = ui.touch(id("live-tip"), tip);
        ui.tooltip(held, tip, work.t("inspector.live"));
    }
    rest.take_top(6.0);
    let mut cards = cards(work);
    limbs::sort(&mut cards, work.part_order(), |card| &card.name);
    if let Some(added) = &work.added {
        work.prefs.folded.retain(|known| known != added);
    }
    let shut: Vec<_> = cards.iter().map(|card| work.is_folded(&card.name)).collect();
    for (card, shut) in cards.iter_mut().zip(&shut) {
        if *shut {
            card.fields.clear();
        }
    }
    let heights: Vec<f32> = cards
        .iter()
        .zip(&shut)
        .map(|(card, shut)| {
            if *shut {
                limbs::FOLDED
            } else {
                46.0 + card.fields.len() as f32 * (Theme::ROW + GAP)
            }
        })
        .collect();
    let content = heights.iter().sum::<f32>();
    if let Some(at) = work
        .added
        .take()
        .and_then(|name| cards.iter().position(|card| card.name == name))
    {
        let place = heights[..at].iter().sum();
        ui.scroll_to(("inspector", selection), place);
    }
    let mut act = None;
    if work.selected().is_some() {
        let foot = rest.take_bottom(32.0);
        rest.take_bottom(8.0);
        let place = Rect::new(foot.x, (rest.y + content).min(foot.y), foot.w - 6.0, foot.h);
        let text = work.t("inspector.add");
        if ui.sign_button("add-part", place, Icon::Plus, text, Tone::Plain) {
            act = Some(Act::Ask(Mode::Part));
        }
    } else if work.material.is_none() && !work.flat {
        let foot = rest.take_bottom(32.0);
        rest.take_bottom(8.0);
        let mut place = Rect::new(foot.x, (rest.y + content).min(foot.y), foot.w - 6.0, foot.h);
        if work.baked == "kept" {
            let tip = work.t("act.unbake");
            if ui.icon_button("unbake", place.take_right(32.0), Icon::Trash, Tone::Quiet, tip) {
                act = Some(Act::Unbake);
            }
            place.take_right(GAP);
        }
        if work.bakery.is_busy() {
            let tip = work.t("act.stop_bake");
            if ui.icon_button("stop-bake", place.take_right(32.0), Icon::Stop, Tone::Plain, tip) {
                act = Some(Act::StopBake);
            }
            place.take_right(GAP);
            ui.draw.fill(place, 5.0, Theme::ground());
            let share = work.bakery.share().unwrap_or(0.0);
            let done = Rect::new(place.x, place.y, place.w * share, place.h);
            ui.draw.fill(done, 5.0, with_alpha(Theme::accent(), 150));
            let words = place.inset(10.0, 0.0);
            ui.draw
                .label(words, &work.baking_now(), Theme::SIZE, Theme::text(), 0.0);
        }
        let old = work.baked == "kept" && work.light_is_old();
        let key = match work.baked.as_str() {
            "kept" if old => "light.stale",
            "kept" => "light.again",
            _ => "act.bake",
        };
        let tone = if key == "light.stale" {
            Tone::Main
        } else {
            Tone::Plain
        };
        if !work.bakery.is_busy() && ui.sign_button("bake", place, Icon::Sun, work.t(key), tone) {
            act = Some(Act::Bake);
        }
    }
    let offset = ui.scroll(("inspector", selection), rest, content);
    ui.draw.push_clip(rest);
    let mut y = rest.y - offset;
    let mut change: Option<Change> = None;
    let mut given = None;
    let mut tops = Vec::new();
    for (card, shut) in cards.iter().zip(&shut) {
        tops.push((card.name.clone(), y));
        let mut head = Rect::new(rest.x, y, rest.w - 6.0, 30.0);
        limbs::shade(ui, work, &card.name, head);
        y += 34.0;
        ui.draw
            .fill(Rect::new(head.x, head.y, head.w, 1.0), 0.0, Theme::edge());
        let known = matches!(
            card.name.as_str(),
            "Place"
                | "Look"
                | "Camera"
                | "Lamp"
                | "Baked"
                | "Scan"
                | "Screen"
                | "Scatter"
                | "Decals"
                | "Rooms"
                | "Profile"
                | "Lens"
                | "Traits"
                | "Tracked"
                | "Weather"
                | "Picture"
                | "Graphics"
                | "Name"
                | "Body"
                | "Joint"
                | "Collider"
                | "Car"
                | "Wheel"
                | "Chase"
                | "Signals"
                | "Sound"
                | "Gravity"
                | "Material"
                | "Sprite"
                | "Polygon"
                | "Text"
                | "Tiles"
                | "Press"
                | "CharacterController"
                | "CameraArm"
                | "Sparks"
                | "Track"
                | "Actor"
                | "Effect"
                | "Plume"
                | "Stir"
                | "Cloth"
                | "Bones"
                | "Walker"
                | "Mind"
                | "Formulas"
                | "Land"
                | "Bar"
                | "Field"
                | "Menu"
                | "Space"
                | "Everyone"
                | "Dock"
                | "Rows"
                | "Style"
        );
        if card.removable {
            let place = head.take_right(26.0).inset(1.0, 3.0);
            if ui.icon_button(
                ("remove", &card.name),
                place,
                Icon::Cross,
                Tone::Quiet,
                work.t("inspector.remove"),
            ) {
                act = Some(Act::RemovePart(card.name.clone()));
            }
        }
        if card.name == "Collider" {
            let place = head.take_right(26.0).inset(1.0, 3.0);
            let lit = work.shaping == Some(selection);
            let tone = if lit { Tone::Main } else { Tone::Quiet };
            if ui.icon_button("shape", place, Icon::Pen, tone, work.t("act.shape")) {
                act = Some(Act::Shape);
            }
        }
        if !known {
            let place = head.take_right(26.0).inset(1.0, 3.0);
            if ui.icon_button(
                ("script", &card.name),
                place,
                Icon::Code,
                Tone::Quiet,
                work.t("inspector.script"),
            ) && let Some(path) = work.script_of(&card.name)
            {
                act = Some(Act::OpenFile(path, 1));
            }
        }
        if limbs::arrow(ui, work, &mut head, &card.name) {
            act = Some(Act::Limb(Limb::Fold(card.name.clone())));
        }
        let mark = head.take_left(16.0);
        ui.icon(signs::of_part(&card.name), mark.center(), 14.0, Theme::accent());
        head.take_left(8.0);
        ui.draw.label(
            head,
            &work.word("part", &card.name),
            Theme::SIZE,
            Theme::soft(),
            0.0,
        );
        let held = ui.touch(id(("part-head", &card.name)), head);
        let title = work.word("part", &card.name);
        let about = if known {
            work.word("about.part", &card.name)
        } else {
            work.t("about.script").to_owned()
        };
        ui.tooltip(held, head, &format!("{title}\n{about}"));
        if card.removable {
            let cargo = || (Cargo::Limb(selection, card.name.clone()), title.clone());
            carry::start(ui, work, held, cargo);
        }
        if held.clicked && !ui.travelled() {
            act = Some(Act::Limb(Limb::Fold(card.name.clone())));
        }
        if ui.over(head) && ui.right_clicked() {
            let menu = crate::offers::part(work, ui.pointer.at, &card.name, card.removable);
            work.menu = Some(menu).filter(|menu| !menu.groups.is_empty());
        }
        for (field, kind, value) in &card.fields {
            let mut line = Rect::new(rest.x, y, rest.w - 6.0, Theme::ROW);
            y += Theme::ROW + GAP;
            if line.bottom() < rest.y || line.y > rest.bottom() {
                continue;
            }
            if field == signals::MORE {
                let text = work.t("signal.add");
                if ui.sign_button("signal-add", line, Icon::Plus, text, Tone::Plain) {
                    act = Some(Act::MoreWire);
                }
                continue;
            }
            let label = line.take_left(LABEL.min(line.w * 0.4));
            let wired = card.name == signals::PART;
            if wired {
                wire_marks(ui, work, &mut line, field, &mut act);
            }
            let title = if wired {
                let value = work.part(selection, signals::PART).unwrap_or_default();
                signals::title(work, &value, field)
            } else if known {
                let relief = card.name == "Material" && field == "height";
                work.field(&card.name, if relief { "height_map" } else { field })
            } else {
                field.replace('_', " ")
            };
            ui.draw.label(label, &title, 13.0, Theme::faint(), 0.0);
            if ui.over(label) && ui.right_clicked() && !field.is_empty() && !wired {
                let act = Act::Reset(card.name.clone(), field.clone());
                let mut rows = vec![item(work.t("inspector.reset"), "", act)];
                if !known && *kind == Kind::Text {
                    let act = Act::Ask(Mode::Thing(card.name.clone(), field.clone()));
                    rows.push(item(work.t("refs.choose"), "", act));
                }
                if let Some(act) = graphs::act_for(work, &card.name, field) {
                    rows.push(Item {
                        marked: work.has_graph(&card.name, field),
                        ..item(work.t("inspector.graph"), "", act)
                    });
                }
                if work.can_move(&card.name, value) {
                    let act = Act::KeyField(card.name.clone(), field.clone());
                    rows.push(item(work.t("inspector.key"), "", act));
                }
                work.menu = Some(Menu::new(ui.pointer.at, 220.0, vec![rows]));
            }
            if moving
                && !wired
                && work.can_move(&card.name, value)
                && key_button(ui, work, &mut line, &card.name, field)
            {
                act = Some(Act::KeyField(card.name.clone(), field.clone()));
            }
            if card.name == "Body" && matches!(field.as_str(), "group" | "passes") {
                group_menu(ui, work, &mut line, field, value);
            }
            let name = (card.name.as_str(), field.as_str(), selection);
            let fits = |cargo: &Cargo| {
                carry::fits_field(name.0, name.1, cargo)
                    || matches!(cargo, Cargo::Thing(_))
                        && (*kind == Kind::Thing || !known && *kind == Kind::Text)
                    || matches!(cargo, Cargo::Files(_) | Cargo::Library(_)) && matches!(kind, Kind::Text)
            };
            if let Some(cargo) = carry::accept(ui, work, line, fits) {
                given = Some((name.0.to_owned(), name.1.to_owned(), cargo));
            }
            if let Some((value, merge)) = control(ui, work, name, line, kind, value) {
                change = Some(Change {
                    part: card.name.clone(),
                    field: field.clone(),
                    value: limits::keep(&card.name, field, value),
                    merge,
                });
            }
        }
        y += if *shut { 0.0 } else { 12.0 };
    }
    limbs::landing(ui, work, rest, &tops, y);
    ui.draw.pop_clip();
    if let Some((part, field, cargo)) = given {
        work.give_field(&part, &field, cargo);
    }
    if selection != 0
        && let Some(cargo) = carry::accept(ui, work, rect, |cargo| {
            !matches!(cargo, Cargo::Thing(_) | Cargo::Scene(_) | Cargo::Limb(..))
        })
    {
        work.give_thing(selection, cargo);
    }
    if let Some(change) = change {
        work.change(&change.part, &change.field, change.value, change.merge);
    }
    if let Some(act) = act {
        work.act(act);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptions_of_parts_become_controls() {
        let fields = split("{shape: Box|Ball, color: Vec3, list: Vec<(u32, u32)>, on: bool}");
        let names: Vec<_> = fields.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["shape", "color", "list", "on"]);
        assert_eq!(
            kind_of(&fields[0].1),
            Kind::Choice(vec!["Box".into(), "Ball".into()])
        );
        assert_eq!(
            [kind_of("Vec3"), kind_of("i32"), kind_of("u32"), kind_of("bool")],
            [Kind::Numbers(3), Kind::Number(true), Kind::Count, Kind::Toggle]
        );
        assert!(split("{}").is_empty());
        assert_eq!(split("f32"), [(String::new(), "f32".to_owned())]);
    }
}

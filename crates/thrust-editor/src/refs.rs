use crate::document::{State, Thing};
use crate::palette::Mode;
use crate::work::{Act, Mood, Work};
use crate::{menu, signs};
use serde_json::{Map, Value};
use std::collections::HashMap;
use thrust_play::{reference, split_reference};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id};

const NAMED: [(&str, &str, &str); 6] = [
    ("Toggle", "opens", "Place"),
    ("Screen", "watches", "Camera"),
    ("Joint", "to", "Body"),
    ("Chase", "to", "Place"),
    ("CameraArm", "target", "Place"),
    ("Walker", "follow", "Place"),
];

pub fn is_named(part: &str, field: &str) -> bool {
    NAMED
        .iter()
        .any(|(own, known, _)| *own == part && *known == field)
}

pub fn is_reference(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| split_reference(text).1.is_some())
}

pub fn means(thing: &Thing, wanted: &str) -> bool {
    match split_reference(wanted) {
        (_, Some(id)) => thing.id == id,
        (name, None) => !name.is_empty() && thing.name() == name,
    }
}

fn each_text(value: &mut Value, change: &mut dyn FnMut(&str) -> Option<String>) {
    match value {
        Value::String(text) => {
            if let Some(next) = change(text) {
                *text = next;
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|value| each_text(value, change)),
        Value::Object(map) => map.values_mut().for_each(|value| each_text(value, change)),
        _ => {}
    }
}

pub fn repoint(parts: &mut Map<String, Value>, ids: &HashMap<u32, u32>) {
    let mut change = |text: &str| {
        let (name, own) = split_reference(text);
        Some(reference(name, *ids.get(&own?)?))
    };
    for (part, value) in parts {
        if part != "Name" {
            each_text(value, &mut change);
        }
    }
}

pub fn repointed(thing: &Thing, ids: &HashMap<u32, u32>) -> Thing {
    let mut thing = thing.clone();
    repoint(&mut thing.parts, ids);
    thing
}

fn follow_name(parts: &mut Map<String, Value>, id: u32, names: [&str; 2], alone: bool) -> bool {
    let [old, new] = names;
    let mut changed = false;
    let mut exact = |text: &str| {
        let (name, own) = split_reference(text);
        let wrong = own == Some(id) && name != new;
        changed |= wrong;
        wrong.then(|| reference(new, id))
    };
    for (part, value) in parts.iter_mut() {
        if part != "Name" {
            each_text(value, &mut exact);
        }
    }
    if !alone || old.is_empty() || new.is_empty() {
        return changed;
    }
    let mut same = |value: Option<&mut Value>| {
        if let Some(value) = value.filter(|value| value.as_str() == Some(old)) {
            *value = new.into();
            changed = true;
        }
    };
    for (part, field, _) in NAMED {
        same(parts.get_mut(part).and_then(|part| part.get_mut(field)));
    }
    let signals = parts.get_mut(crate::signals::PART);
    let signals = signals.and_then(|part| part.get_mut("list")?.as_array_mut());
    for signal in signals.into_iter().flatten() {
        let touches = matches!(signal["when"].as_str(), Some("Touch" | "Leave"));
        same(signal.get_mut("to"));
        same(signal.get_mut("of").filter(|_| touches));
    }
    changed
}

pub fn renamed(state: &mut State, id: u32, names: [&str; 2]) {
    let alone = !state
        .things
        .iter()
        .any(|thing| thing.id != id && thing.name() == names[0]);
    let users = state.things.iter().filter_map(|thing| {
        let mut parts = thing.parts.clone();
        follow_name(&mut parts, id, names, alone).then_some((thing.id, parts))
    });
    for (user, parts) in users.collect::<Vec<_>>() {
        state.change(user, |thing| thing.parts = parts);
    }
}

pub fn field(
    ui: &mut Ui,
    work: &mut Work,
    name: (&str, &str, u32),
    rect: Rect,
    value: &Value,
) -> Option<(Value, bool)> {
    let own = value.as_str().unwrap_or_default();
    let target = work.meant(own);
    let mut rest = rect;
    let button = |ui: &mut Ui, rest: &mut Rect, key: &str, icon: Icon, tone: Tone, tip: &str| {
        let place = rest.take_right(26.0);
        rest.take_right(3.0);
        ui.icon_button((name, key), place, icon, tone, tip)
    };
    let spot = (name.0.to_owned(), name.1.to_owned());
    let picks = work.pointing.as_ref() == Some(&spot);
    let tone = if picks { Tone::Main } else { Tone::Plain };
    if button(ui, &mut rest, "point", Icon::Pin, tone, work.t("refs.point")) {
        work.pointing = (!picks).then_some(spot);
        if !picks {
            work.tell(work.t("refs.pointing"), Mood::Good);
        }
    }
    if let Some(target) = target {
        let tip = work.t("refs.show");
        if button(ui, &mut rest, "show", Icon::Target, Tone::Plain, tip) {
            work.act(Act::Select(target));
        }
    }
    let held = ui.touch(id(name), rest);
    let ground = if held.over {
        Theme::hover()
    } else {
        Theme::raised()
    };
    ui.draw.fill(rest, Theme::RADIUS, ground);
    let lost = target.is_none() && !own.is_empty();
    let mut inner = rest.inset(8.0, 0.0);
    let mark = inner.take_left(16.0);
    let icon = target.and_then(|id| work.document.state.find(id));
    let icon = icon.map_or(Icon::Cross, |thing| signs::of_thing(thing));
    let (text, ink) = match (target, name.0) {
        (Some(id), _) => (work.title_of(id), Theme::text()),
        (None, _) if lost => (split_reference(own).0.to_owned(), Theme::bad()),
        (None, "Joint") => (work.t("joint.world").to_owned(), Theme::soft()),
        _ => (work.t("refs.none").to_owned(), Theme::faint()),
    };
    if target.is_some() || lost {
        let ink = if lost { Theme::bad() } else { Theme::accent() };
        ui.icon(icon, mark.center(), 13.0, ink);
        inner.take_left(6.0);
    } else {
        inner = rest.inset(8.0, 0.0);
    }
    ui.draw.label(inner, &text, Theme::SIZE, ink, 0.0);
    let tip = if lost { "refs.lost" } else { "refs.tip" };
    ui.tooltip(held, rest, work.t(tip));
    if held.clicked {
        work.act(Act::Ask(Mode::Thing(name.0.into(), name.1.into())));
    }
    if ui.over(rest) && ui.right_clicked() && !own.is_empty() {
        let clear = Act::SetField(name.0.into(), name.1.into(), Value::from(""));
        let rows = vec![menu::item(work.t("refs.none"), "", clear)];
        work.menu = Some(menu::Menu::new(ui.pointer.at, 200.0, vec![rows]));
    }
    None
}

pub fn choices(work: &Work, part: &str, field: &str) -> Vec<(u32, String)> {
    let known = NAMED
        .iter()
        .find(|(own, known, _)| *own == part && *known == field);
    let needs = known.map(|(_, _, needs)| *needs);
    let things = work.document.state.things.iter().filter(|thing| {
        let fits = needs.is_none_or(|needs| thing.parts.contains_key(needs));
        fits && (needs.is_none() || thing.id != work.selection)
    });
    things.map(|thing| (thing.id, work.title_of(thing.id))).collect()
}

impl Work {
    pub fn meant(&self, wanted: &str) -> Option<u32> {
        let found = self
            .document
            .state
            .things
            .iter()
            .find(|thing| means(thing, wanted));
        found.map(|thing| thing.id)
    }

    fn is_alone(&self, id: u32, name: &str) -> bool {
        let things = &self.document.state.things;
        !things.iter().any(|thing| thing.id != id && thing.name() == name)
    }

    pub fn title_of(&self, id: u32) -> String {
        let Some(thing) = self.document.state.find(id) else {
            return String::new();
        };
        if self.is_alone(id, thing.name()) {
            return thing.name().to_owned();
        }
        let same = self.document.state.things.iter();
        let same = same.filter(|other| other.name() == thing.name());
        let place = same.take_while(|other| other.id != id).count() + 1;
        format!("{}  #{place}", thing.name())
    }

    pub fn reference_to(&self, id: u32, exact: bool) -> String {
        let name = self.document.state.find(id).map_or("", |thing| thing.name());
        if !exact && self.is_alone(id, name) {
            name.to_owned()
        } else {
            reference(if name.is_empty() { "?" } else { name }, id)
        }
    }

    pub fn point_at(&mut self, part: &str, field: &str, id: u32) {
        let exact = !is_named(part, field) && part != crate::signals::PART;
        let value = self.reference_to(id, exact);
        self.change(part, field, value.into(), false);
    }

    pub fn take_pointed(&mut self, id: u32) -> bool {
        let Some((part, field)) = self.pointing.take() else {
            return false;
        };
        if id != 0 {
            self.point_at(&part, &field, id);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn references_follow_copies_and_names() {
        let mut parts = json!({
            "Guard": { "door": "Door#3", "say": "Door" },
            "Joint": { "to": "Door" },
            "Signals": { "list": [{ "when": "Hear", "of": "Door", "to": "Door" }] },
        });
        let parts = parts.as_object_mut().unwrap();
        assert!(follow_name(parts, 3, ["Door", "Gate"], true));
        assert_eq!(parts["Guard"], json!({ "door": "Gate#3", "say": "Door" }));
        assert_eq!(parts["Joint"]["to"], "Gate");
        assert_eq!(parts["Signals"]["list"][0]["to"], "Gate");
        assert_eq!(parts["Signals"]["list"][0]["of"], "Door");
        repoint(parts, &HashMap::from([(3, 8)]));
        assert_eq!(parts["Guard"]["door"], "Gate#8");
        assert_eq!(parts["Joint"]["to"], "Gate");
    }
}

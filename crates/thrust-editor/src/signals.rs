use crate::view::Lens;
use crate::work::{Mood, Work};
use serde_json::{Value, json};
use thrust_core::math::Vec3;
use thrust_play::{ALL_BACK, OTHER, STAY};
use thrust_ui::{Theme, Ui, with_alpha};
use thrust_wire::text;

pub const PART: &str = "Signals";
pub const MORE: &str = "+";
const FEW: usize = 26;
const BENDS: usize = 14;

pub enum Row {
    Pick(Vec<String>),
    Words,
    Number,
    Switch,
}

pub fn listed(part: &str) -> Option<&'static str> {
    [PART, crate::moving::PART]
        .into_iter()
        .find(|known| *known == part)
}

fn names(work: &Work, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let things = work.document.state.things.iter();
    let wanted = things.filter(|thing| fits("") || thing.parts.keys().any(|part| fits(part)));
    let mut names: Vec<_> = wanted.map(|thing| thing.name().to_owned()).collect();
    names.retain(|name| !name.is_empty());
    names.sort();
    names.dedup();
    names
}

pub fn pick(first: &[&str], more: Vec<String>) -> Row {
    if more.len() > FEW {
        return Row::Words;
    }
    let first = first.iter().map(|word| (*word).to_owned());
    Row::Pick(first.chain(more).collect())
}

fn kinds(options: &str) -> Row {
    Row::Pick(options.split(' ').map(str::to_owned).collect())
}

pub fn rows(work: &Work, value: &Value) -> Vec<(String, Row, Value)> {
    let mut rows = Vec::new();
    let list = value.get("list").and_then(Value::as_array);
    for (index, signal) in list.into_iter().flatten().enumerate() {
        let (when, does) = (text(signal, "when"), text(signal, "does"));
        let mut put = |field: &str, row: Row| {
            let own = signal.get(field).cloned().unwrap_or_else(|| "".into());
            rows.push((format!("{index}.{field}"), row, own));
        };
        put(
            "when",
            kinds("Click Change Over Out Drop Touch Leave Start Hear Press Every Becomes"),
        );
        match when {
            "Touch" | "Leave" => put("of", pick(&[""], names(work, |part| part == "Body"))),
            "Press" => put("of", pick(&[], work.actions())),
            "Hear" | "Every" | "Drop" | "Becomes" => put("of", Row::Words),
            _ => {}
        }
        put(
            "does",
            kinds(
                "Switch Show Hide Flip Remove Copy Animate Gesture Halt Sound Tell Set Push Open Close Scene Save Load Rebind Quit",
            ),
        );
        if !matches!(does, "Tell" | "Scene" | "Save" | "Load" | "Rebind" | "Quit") {
            let first: &[&str] = if matches!(when, "Touch" | "Leave" | "Drop") {
                &["", OTHER]
            } else {
                &[""]
            };
            let own = names(work, |part| {
                if matches!(does, "Open" | "Close") {
                    part == "Menu"
                } else {
                    part.is_empty()
                }
            });
            put("to", pick(first, own));
        }
        match does {
            "Scene" => put("what", pick(&[""], work.scenes.clone())),
            "Open" => put("what", pick(&["", STAY], Vec::new())),
            "Rebind" => put("what", pick(&[ALL_BACK], work.actions())),
            "Save" | "Load" | "Tell" | "Set" | "Push" | "Sound" | "Animate" | "Gesture" => {
                put("what", Row::Words)
            }
            _ => {}
        }
        put("only", Row::Words);
        put("wait", Row::Number);
        put("once", Row::Switch);
    }
    rows.push((MORE.into(), Row::Words, Value::Null));
    rows
}

pub fn title(work: &Work, value: &Value, field: &str) -> String {
    let Some((index, field)) = field.split_once('.') else {
        return String::new();
    };
    let signal = index
        .parse::<usize>()
        .ok()
        .and_then(|index| value.get("list")?.get(index));
    let kind = signal.map_or("", |signal| match field {
        "of" => text(signal, "when"),
        "what" => text(signal, "does"),
        _ => "",
    });
    let name = if kind.is_empty() {
        field.to_owned()
    } else {
        format!("{field}.{kind}")
    };
    work.word("signal", &name)
}

fn deed_at(work: &Work, field: &str) -> String {
    let list = work.part(work.selection, PART);
    let index = field
        .split('.')
        .next()
        .and_then(|index| index.parse::<usize>().ok());
    let signal = index.and_then(|index| list.as_ref()?.get("list")?.get(index));
    signal.map_or("", |signal| text(signal, "does")).to_owned()
}

pub fn shown(work: &Work, field: &str, choice: &str) -> String {
    match field.rsplit('.').next().unwrap_or(field) {
        "what" if choice == ALL_BACK => work.word("action", choice),
        "what" => match (deed_at(work, field).as_str(), choice) {
            ("Open", "") => work.t("signal.turn").into(),
            ("Open", STAY) => work.t("signal.stay").into(),
            (_, "") => work.t("signal.again").into(),
            _ => choice.to_owned(),
        },
        "when" | "does" => work.word("signal", choice),
        "of" if choice.is_empty() => work.t("signal.any").into(),
        "to" if choice.is_empty() => work.t("signal.own").into(),
        _ if choice == OTHER => work.t("signal.other").into(),
        _ => choice.to_owned(),
    }
}

pub fn changed(list: &[Value], field: &str, value: Value) -> Option<Vec<Value>> {
    let mut list = list.to_vec();
    if field == MORE {
        list.push(value);
        return Some(list);
    }
    let (index, field) = field.split_once('.')?;
    let index: usize = index.parse().ok()?;
    if field.is_empty() {
        (index < list.len()).then(|| list.remove(index))?;
        return Some(list);
    }
    let signal = list.get_mut(index)?;
    if field == "when" && signal.get("when") != Some(&value) {
        signal["of"] = if value == "Every" { "1" } else { "" }.into();
        if signal["to"] == OTHER {
            signal["to"] = "".into();
        }
    }
    if field == "does" && signal.get("does") != Some(&value) {
        let usual = match value.as_str().unwrap_or_default() {
            "Push" => "0 5 0",
            "Save" | "Load" => "game",
            "Rebind" => ALL_BACK,
            _ => "",
        };
        signal["what"] = usual.into();
    }
    signal[field] = value;
    Some(list)
}

pub fn connection(when: &str, does: &str, what: &str) -> Value {
    json!({
        "when": when, "of": "", "does": does, "to": "", "what": what, "only": "", "wait": 0.0, "once": false,
    })
}

fn guess(from: &serde_json::Map<String, Value>, to: &serde_json::Map<String, Value>) -> [&'static str; 2] {
    let when = if from.contains_key("Press") || !from.contains_key("Body") {
        "Click"
    } else {
        "Touch"
    };
    let does = [("Menu", "Open"), ("Track", "Animate"), ("Sound", "Sound")]
        .into_iter()
        .find(|(part, _)| to.contains_key(*part))
        .map_or("Switch", |(_, does)| does);
    [when, does]
}

impl Work {
    pub fn groups(&self) -> Vec<String> {
        let things = self.document.state.things.iter();
        let bodies = things.filter_map(|thing| thing.parts.get("Body"));
        let mut names: Vec<_> = bodies
            .flat_map(|body| {
                let passes = body.get("passes").and_then(Value::as_array);
                let passes = passes.into_iter().flatten();
                passes.chain(body.get("group")).filter_map(Value::as_str)
            })
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    pub fn actions(&self) -> Vec<String> {
        let own = self.binds();
        own.list.into_iter().map(|bind| bind.name).collect()
    }

    fn list_of(&self, id: u32, part: &str) -> Vec<Value> {
        let thing = self.document.state.find(id);
        let list = thing.and_then(|thing| thing.parts.get(part)?.get("list")?.as_array());
        list.cloned().unwrap_or_default()
    }

    pub fn change_listed(&mut self, part: &str, field: &str, value: Value, merge: &str) {
        let id = self.selection;
        if let Some(list) = changed(&self.list_of(id, part), field, value) {
            self.set_field(id, part, "list", list.into(), merge);
        }
    }

    pub fn blank_signal(&self) -> Value {
        let solid = self.has_part(self.selection, "Body") && !self.has_part(self.selection, "Press");
        let when = if solid { "Touch" } else { "Click" };
        connection(when, "Switch", "")
    }

    pub fn wire(&mut self, from: u32, index: Option<usize>, to: u32) {
        let state = &self.document.state;
        let (Some(own), Some(target)) = (state.find(from), state.find(to)) else {
            return;
        };
        let name = if from == to || target.name().is_empty() {
            String::new()
        } else {
            self.reference_to(to, false)
        };
        let [when, does] = guess(&own.parts, &target.parts);
        if name.is_empty() && from != to {
            let words = self.t("signal.nameless");
            return self.tell(words, Mood::Bad);
        }
        let mut list = self.list_of(from, PART);
        match index.and_then(|index| list.get_mut(index)) {
            Some(signal) => signal["to"] = name.clone().into(),
            None => {
                let mut signal = self.blank_signal();
                signal["when"] = when.into();
                signal["does"] = does.into();
                signal["to"] = name.clone().into();
                list.push(signal);
            }
        }
        let merge = format!("wire {}", self.document.changes);
        if !self.has_part(from, PART) {
            let blank = self.blank(PART);
            self.set_field(from, PART, "", blank, &merge);
        }
        self.set_field(from, PART, "list", list.into(), &merge);
        self.select(from);
        self.added = Some(PART.into());
        let words = format!("{} {name}", self.t("signal.done"));
        self.tell(words, Mood::Good);
    }

    pub fn wire_chosen(&mut self) {
        let main = self.selection;
        let others: Vec<_> = self.chosen().into_iter().filter(|id| *id != main).collect();
        if others.is_empty() {
            let words = self.t("signal.two");
            return self.tell(words, Mood::Bad);
        }
        for id in others {
            self.wire(id, None, main);
        }
    }

    fn wires(&self) -> Vec<[Vec3; 2]> {
        let own = self.selection;
        let mut found = Vec::new();
        for thing in &self.document.state.things {
            let list = thing
                .parts
                .get(PART)
                .and_then(|part| part.get("list")?.as_array());
            for signal in list.into_iter().flatten() {
                let to = text(signal, "to");
                if to.is_empty() || to == OTHER {
                    continue;
                }
                let mut others = self.document.state.things.iter();
                let Some(target) = others.find(|other| crate::refs::means(other, to)) else {
                    continue;
                };
                if thing.id == own || target.id == own {
                    let ends = [thing.id, target.id];
                    found.push(ends.map(|id| self.shown(id).translation.into()));
                }
            }
        }
        found
    }
}

pub fn draw(ui: &mut Ui, work: &Work, lens: &Lens) {
    if work.selection == 0 || work.through_game {
        return;
    }
    let ink = with_alpha(Theme::accent(), 200);
    for [from, to] in work.wires() {
        let Some([[ax, ay], [bx, by]]) = lens.segment(from, to) else {
            continue;
        };
        let long = (bx - ax).hypot(by - ay);
        if long < 6.0 {
            continue;
        }
        let rise = (long * 0.2).min(60.0);
        let point = |part: f32| {
            let lift = 4.0 * part * (1.0 - part) * rise;
            [ax + (bx - ax) * part, ay + (by - ay) * part - lift]
        };
        let points: Vec<_> = (0..=BENDS)
            .map(|step| point(step as f32 / BENDS as f32))
            .collect();
        ui.draw.path(&points, 1.8, ink);
        let ([x, y], [px, py]) = (points[BENDS], points[BENDS - 1]);
        let size = (x - px).hypot(y - py).max(1e-3);
        let [wx, wy] = [(x - px) / size * 9.0, (y - py) / size * 9.0];
        let back = [x - wx, y - wy];
        let side = |sign: f32| [back[0] - wy * 0.55 * sign, back[1] + wx * 0.55 * sign];
        ui.draw.triangle([[x, y], side(1.0), side(-1.0)], Theme::accent());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_signals_is_edited_by_rows() {
        let list = [json!({ "when": "Touch", "of": "Hero", "does": "Hide", "to": OTHER, "what": "" })];
        let next = changed(&list, "0.when", json!("Every")).unwrap();
        assert_eq!((&next[0]["of"], &next[0]["to"]), (&json!("1"), &json!("")));
        assert_eq!(changed(&next, MORE, json!({})).unwrap().len(), 2);
        assert!(changed(&next, "0.", Value::Null).unwrap().is_empty());
        assert!(changed(&next, "5.of", Value::Null).is_none() && changed(&next, "7.", Value::Null).is_none());
    }

    #[test]
    fn a_new_wire_guesses_what_is_meant() {
        let parts = |names: &[&str]| names.iter().map(|name| ((*name).to_owned(), json!({}))).collect();
        assert_eq!(guess(&parts(&["Press"]), &parts(&["Menu"])), ["Click", "Open"]);
        assert_eq!(guess(&parts(&["Body"]), &parts(&["Track"])), ["Touch", "Animate"]);
        assert_eq!(guess(&parts(&["Look"]), &parts(&["Lamp"])), ["Click", "Switch"]);
    }
}

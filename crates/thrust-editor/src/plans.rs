use crate::carry;
use crate::library::Cargo;
use crate::menu::Menu;
use crate::signs;
use crate::tongue::Tongue;
use crate::work::{Act, Work};
use serde_json::Value;
use std::path::{Path, PathBuf};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id};

pub const PART: &str = "Mind";
const BUTTON: f32 = 28.0;
const GAP: f32 = 4.0;

#[derive(Clone, PartialEq, Debug)]
pub struct Plan {
    pub name: String,
    pub path: PathBuf,
    pub line: u32,
}

pub fn line_of(text: &str, name: &str) -> u32 {
    let is_own = |line: &str| {
        let rest = line.trim().strip_prefix("mind").unwrap_or_default();
        let mut words = rest.split(|letter: char| letter.is_whitespace() || letter == '{');
        words.next() == Some("") && words.find(|word| !word.is_empty()) == Some(name)
    };
    let found = text.lines().position(is_own);
    found.map_or(1, |line| line as u32 + 1)
}

fn file_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn title(plan: &Plan) -> String {
    format!("{}  ·  {}", plan.name, file_of(&plan.path))
}

impl Work {
    pub fn first_plan(&self, path: &Path) -> Option<&Plan> {
        self.plans.iter().find(|plan| plan.path == path)
    }

    fn plan_named(&self, name: &str) -> Option<&Plan> {
        self.plans.iter().find(|plan| plan.name == name)
    }
}

pub fn field(ui: &mut Ui, work: &mut Work, name: (&str, &str, u32), rect: Rect, own: &str) {
    let known = work.plan_named(own).cloned();
    let mut rest = rect;
    if let Some(plan) = &known {
        let place = rest.take_right(BUTTON);
        rest.take_right(GAP);
        let tip = work.t("mind.open");
        if ui.icon_button((name, "open"), place, Icon::Pen, Tone::Plain, tip) {
            work.act(Act::OpenFile(plan.path.clone(), plan.line));
        }
    }
    let held = ui.touch(id((name, "plan")), rest);
    let ground = if held.over {
        Theme::hover()
    } else {
        Theme::raised()
    };
    ui.draw.fill(rest, Theme::RADIUS, ground);
    let mut inner = rest.inset(8.0, 0.0);
    let mark = inner.take_right(14.0);
    ui.icon(Icon::Down, mark.center(), 9.0, Theme::soft());
    let mark = inner.take_left(16.0);
    let ink = signs::ink_of_tongue(Tongue::Minds);
    ui.icon(signs::of_tongue(Tongue::Minds), mark.center(), 13.0, ink);
    inner.take_left(6.0);
    let (words, ink) = match &known {
        Some(plan) => (title(plan), Theme::text()),
        None if own.is_empty() => (work.t("mind.none").to_owned(), Theme::faint()),
        None => (format!("{own}  ·  {}", work.t("mind.lost")), Theme::bad()),
    };
    ui.draw.label(inner, &words, Theme::SIZE, ink, 0.0);
    ui.tooltip(held, rest, &words);
    let dropped = carry::accept(ui, work, rest, |cargo| carry::fits_field(name.0, name.1, cargo));
    if let Some(cargo) = dropped {
        work.give_field(name.0, name.1, cargo);
        return;
    }
    if !held.clicked {
        return;
    }
    let set = |value: &str| Act::SetField(name.0.into(), name.1.into(), Value::from(value));
    let none = (work.t("mind.none").to_owned(), set(""), own.is_empty());
    let plans = work.plans.iter();
    let rows = plans.map(|plan| (title(plan), set(&plan.name), plan.name == own));
    let fresh = (
        work.t("make.mind").to_owned(),
        Act::Ask(crate::palette::Mode::Mind),
        false,
    );
    work.menu = Some(Menu::choices(
        rest,
        std::iter::once(none).chain(rows).chain([fresh]).collect(),
    ));
}

pub fn drop_on(work: &mut Work, id: u32, path: &Path) {
    let Some(name) = work.first_plan(path).map(|plan| plan.name.clone()) else {
        return work.tell(work.t("mind.empty"), crate::work::Mood::Bad);
    };
    work.select(id);
    if !work.has_part(id, PART) {
        work.act(Act::AddPart(PART.into()));
    }
    work.set_field(id, PART, "plan", name.into(), "");
}

pub fn is_plan(cargo: &Cargo) -> bool {
    matches!(cargo, Cargo::Mind(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_is_found_in_its_file() {
        let text = "goal minder {\n\nmind guard {\n  sleep\nmind guards{\n";
        assert_eq!(line_of(text, "guard"), 3);
        assert_eq!(line_of(text, "guards"), 5);
        assert_eq!(line_of(text, "nobody"), 1);
    }
}

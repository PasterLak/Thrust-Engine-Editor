use super::canvas::{ink_of, paint_of};
use super::tree::{Ref, Spot, lists};
use super::{Bench, Known};
use thrust_play_build::blocks::{KINDS, Kind, Program, Slot};
use thrust_ui::{Color, Rect, Theme, Typed, Ui, id, with_alpha};

const WIDE: f32 = 260.0;
const ROW: f32 = 27.0;
const SHOWN: usize = 11;
const PAINTS: [&str; 12] = [
    "#ffffff", "#20242c", "#e5484d", "#ff7a30", "#ffc53d", "#6cc04a", "#2bb3a3", "#3e8bff", "#7c5cff",
    "#d65ad0", "#a0643c", "#9aa3b2",
];

#[derive(Clone, PartialEq, Debug)]
pub enum Want {
    Fill(Ref, usize),
    Add(Spot),
    Block(Ref),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deed {
    Duplicate,
    Copy,
    Delete,
    DeleteAll,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Answer {
    Fill(String),
    Add(&'static Kind),
    Deed(Deed),
}

pub struct Row {
    pub title: String,
    pub ink: Option<Color>,
    pub answer: Answer,
}

pub struct Ask {
    pub at: [f32; 2],
    pub want: Want,
    pub rows: Vec<Row>,
    pub typed: bool,
    pub fresh: bool,
    pub chosen: Option<usize>,
    pub text: String,
}

pub fn title(kind: &Kind) -> String {
    let words = kind
        .words
        .split('%')
        .map(str::trim)
        .filter(|word| !word.is_empty());
    let words: Vec<_> = words.collect();
    if words.is_empty() {
        "variable".into()
    } else {
        words.join(" … ")
    }
}

pub fn choices(slot: Slot, program: &Program, known: &Known) -> Vec<String> {
    let own = |list: &[String]| list.to_vec();
    let used = |wanted: fn(Slot) -> bool| {
        let mut found: Vec<String> = Vec::new();
        program.blocks(|block| {
            for (slot, fill) in block.is.slots.iter().zip(&block.slots) {
                if let Some(text) = super::canvas::plain(fill).filter(|_| wanted(*slot))
                    && !text.is_empty()
                    && !found.iter().any(|known| known == text)
                {
                    found.push(text.to_owned());
                }
            }
        });
        found
    };
    match slot {
        Slot::Pick(choices) => {
            let keys = choices.first() == Some(&"space");
            let more = known.actions.iter().filter(|_| keys).cloned();
            choices
                .iter()
                .map(|choice| (*choice).to_owned())
                .chain(more)
                .collect()
        }
        Slot::Flag => vec!["yes".into(), "no".into()],
        Slot::Thing(_) => {
            let fixed = ["mouse", "edge"].map(str::to_owned);
            fixed.into_iter().chain(own(&known.things)).collect()
        }
        Slot::Message(_) => used(|slot| matches!(slot, Slot::Message(_))),
        Slot::Picture => own(&known.pictures),
        Slot::Sound => own(&known.sounds),
        Slot::Scene => own(&known.scenes),
        Slot::Variable => program.variables.iter().map(|known| known.name.clone()).collect(),
        Slot::List => lists(program).map(|known| known.name.clone()).collect(),
        Slot::Own(_) => used(|slot| matches!(slot, Slot::Own(_))),
        Slot::Color(_) => PAINTS.map(str::to_owned).into(),
        Slot::Number(_) | Slot::Text(_) => Vec::new(),
    }
}

impl Ask {
    pub fn fill(at: [f32; 2], place: Ref, number: usize, slot: Slot, own: &str, rows: Vec<String>) -> Self {
        let rows = rows.into_iter().map(|text| Row {
            ink: matches!(slot, Slot::Color(_)).then(|| paint_of(&text)),
            title: text.clone(),
            answer: Answer::Fill(text),
        });
        Self {
            at,
            want: Want::Fill(place, number),
            rows: rows.collect(),
            typed: !matches!(slot, Slot::Pick(_) | Slot::Flag | Slot::Variable | Slot::List),
            fresh: true,
            chosen: None,
            text: own.to_owned(),
        }
    }

    pub fn finder(at: [f32; 2], spot: Spot) -> Self {
        let rows = KINDS.iter().map(|kind| Row {
            title: title(kind),
            ink: Some(ink_of(kind.group)),
            answer: Answer::Add(kind),
        });
        Self {
            at,
            want: Want::Add(spot),
            rows: rows.collect(),
            typed: true,
            fresh: true,
            chosen: Some(0),
            text: String::new(),
        }
    }

    pub fn menu(at: [f32; 2], place: Ref, names: [&str; 4]) -> Self {
        let deeds = [Deed::Duplicate, Deed::Copy, Deed::Delete, Deed::DeleteAll];
        let rows = deeds.into_iter().zip(names).map(|(deed, name)| Row {
            title: name.to_owned(),
            ink: None,
            answer: Answer::Deed(deed),
        });
        Self {
            at,
            want: Want::Block(place),
            rows: rows.collect(),
            typed: false,
            fresh: true,
            chosen: None,
            text: String::new(),
        }
    }

    fn found(&self, wanted: &str) -> Vec<usize> {
        let searches = matches!(self.want, Want::Add(_)) || (self.typed && self.rows.len() > SHOWN);
        let wanted = wanted.to_lowercase();
        let words: Vec<_> = wanted.split_whitespace().collect();
        let fits = |row: &Row| {
            let title = row.title.to_lowercase();
            words.iter().all(|word| title.contains(word))
        };
        let changed = wanted != self.text.to_lowercase();
        (0..self.rows.len())
            .filter(|index| {
                !searches || !changed && !matches!(self.want, Want::Add(_)) || fits(&self.rows[*index])
            })
            .collect()
    }
}

impl Bench {
    pub(super) fn answer(&mut self, ui: &mut Ui) -> Option<(Want, Answer)> {
        let mut ask = self.ask.take()?;
        let name = "bench-ask";
        if std::mem::take(&mut ask.fresh) && ask.typed {
            ui.focus(name, &ask.text);
        }
        let wanted = ui.typed_in(name).unwrap_or_default().to_owned();
        let found = ask.found(&wanted);
        let field = if ask.typed { 34.0 } else { 0.0 };
        let shown = found.len().min(SHOWN);
        let high = field + shown as f32 * ROW + 10.0;
        let place = Rect::new(
            ask.at[0].min(ui.screen.right() - WIDE - 6.0).max(6.0),
            ask.at[1].min(ui.screen.bottom() - high - 6.0).max(6.0),
            WIDE,
            high,
        );
        let away = (ui.pressed() || ui.right_pressed()) && !place.contains(ui.pointer.at);
        ui.open_modal(place);
        if ui.take(Typed::Escape) {
            ui.stop_typing();
            ui.close_modal();
            return None;
        }
        ui.draw.shadow(place, 8.0, 14.0);
        ui.draw.fill(place, 8.0, Theme::panel());
        ui.draw.frame(place, 8.0, 1.0, Theme::edge());
        let mut rest = place.inset(5.0, 5.0);
        let count = found.len().max(1);
        for (typed, step) in [(Typed::Down, 1), (Typed::Up, count - 1)] {
            if ui.take(typed) {
                ask.chosen = Some(ask.chosen.map_or(0, |chosen| (chosen + step) % count));
            }
        }
        let enter = ui.take(Typed::Enter) || ui.take(Typed::Tab);
        if ask.typed && ui.live_field(name, rest.take_top(29.0), "") && matches!(ask.want, Want::Add(_)) {
            ask.chosen = Some(0);
        }
        if ask.typed {
            rest.take_top(5.0);
        }
        let offset = ui.scroll("bench-ask-rows", rest, found.len() as f32 * ROW);
        let mut picked = None;
        ui.draw.push_clip(rest);
        for (line, index) in found.iter().enumerate() {
            let row = Rect::new(rest.x, rest.y + line as f32 * ROW - offset, rest.w, ROW);
            if row.bottom() < rest.y || row.y > rest.bottom() {
                continue;
            }
            let held = ui.touch(id(("bench-ask-row", *index)), row);
            if held.over && ui.movement() != [0.0; 2] {
                ask.chosen = Some(line);
            }
            if ask.chosen == Some(line) {
                ui.draw.fill(row, 5.0, with_alpha(Theme::accent(), 60));
            }
            if held.clicked {
                picked = Some(*index);
            }
            let own = &ask.rows[*index];
            let mut inner = row.inset(8.0, 0.0);
            if let Some(ink) = own.ink {
                let mark = inner.take_left(14.0);
                ui.draw.fill(mark.middle(12.0, 12.0), 3.0, ink);
                inner.take_left(8.0);
            }
            ui.draw.label(inner, &own.title, Theme::SIZE, Theme::text(), 0.0);
        }
        ui.draw.pop_clip();
        ui.close_modal();
        if enter {
            picked = ask.chosen.and_then(|line| found.get(line)).copied();
        }
        let typed = ui.typed_in(name).unwrap_or_default().to_owned();
        let answer = match picked {
            Some(index) => Some(ask.rows[index].answer.clone()),
            None if ask.typed && (enter || away) && matches!(ask.want, Want::Fill(..)) => {
                Some(Answer::Fill(typed))
            }
            None => None,
        };
        if answer.is_some() || away || enter {
            ui.stop_typing();
            return answer.map(|answer| (ask.want, answer));
        }
        self.ask = Some(ask);
        None
    }
}

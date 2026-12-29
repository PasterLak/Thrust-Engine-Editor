use super::canvas::{ink_of_block, paint_of};
use super::nodes::links::{self, Pin, Seated};
use super::tree::{Ref, Spot, Step, lists};
use super::{Bench, Known};
use crate::words::{Language, blocks as speech};
use thrust_play_build::blocks::{Block, Form, Kind, Program, Slot, all, inputs_of, packs};
use thrust_ui::{Color, Icon, Rect, Theme, Typed, Ui, id, with_alpha};

const WIDE: f32 = 290.0;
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
    Ground([f32; 2]),
    Nodes([f32; 2]),
    Wire(Pin, [f32; 2]),
    Between(Seated, [f32; 2]),
    Strand(Pin, [f32; 2]),
    Bend(Seated, usize),
    Note(usize),
}

impl Want {
    fn finds(&self) -> bool {
        matches!(self, Self::Add(_) | Self::Wire(..) | Self::Between(..))
    }

    fn fills(&self) -> bool {
        matches!(self, Self::Fill(..) | Self::Note(_))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deed {
    Duplicate,
    Copy,
    Cut,
    Delete,
    DeleteAll,
    Unwrap,
    Below,
    Value(usize),
    Usual(usize),
    Find,
    Paste,
    Tidy,
    Home,
    Fold,
    Linked,
    All,
    Row,
    Column,
    Note,
    Unlink,
    Arrange,
    Between,
    Straight,
    Rename,
    Paint,
    Save,
    Source,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Answer {
    Fill(String),
    Add(&'static Kind),
    Deed(Deed),
}

pub struct Row {
    pub title: String,
    pub also: String,
    pub ink: Option<Color>,
    pub icon: Option<Icon>,
    pub note: &'static str,
    pub answer: Answer,
}

pub struct Ask {
    pub at: [f32; 2],
    pub want: Want,
    pub rows: Vec<Row>,
    pub typed: bool,
    pub exact: bool,
    pub fresh: bool,
    pub chosen: Option<usize>,
    pub text: String,
}

pub fn choices(slot: Slot, program: &Program, known: &Known) -> Vec<String> {
    let own = |list: &[String]| list.to_vec();
    let used = |wanted: fn(Slot) -> bool| {
        let mut found: Vec<String> = Vec::new();
        program.blocks(|block| {
            for (slot, fill) in block.kinds().zip(&block.slots) {
                if let Some(text) = super::canvas::plain(fill).filter(|_| wanted(slot))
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
        Slot::Input => {
            let heads = program.stacks.iter().filter_map(|stack| stack.blocks.first());
            let mut names: Vec<String> = Vec::new();
            for head in heads.filter(|head| head.is.id == "define") {
                for name in inputs_of(super::canvas::plain(&head.slots[1]).unwrap_or_default()) {
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
            names
        }
        Slot::Number(_) | Slot::Text(_) | Slot::Inputs => Vec::new(),
    }
}

impl Deed {
    fn sign(self) -> (&'static str, Icon, &'static str) {
        match self {
            Self::Duplicate => ("act.duplicate", Icon::Twin, "Ctrl+D"),
            Self::Copy => ("act.copy", Icon::Copy, "Ctrl+C"),
            Self::Cut => ("bench.cut", Icon::Cut, "Ctrl+X"),
            Self::Delete => ("act.delete", Icon::Trash, "Delete"),
            Self::DeleteAll => ("blocks.tail", Icon::Trash, ""),
            Self::Unwrap => ("bench.unwrap", Icon::Up, ""),
            Self::Below => ("bench.below", Icon::Plus, ""),
            Self::Value(_) => ("bench.value", Icon::Plus, ""),
            Self::Usual(_) => ("bench.usual", Icon::Undo, ""),
            Self::Find => ("bench.add", Icon::Plus, ""),
            Self::Paste => ("act.paste", Icon::Paste, "Ctrl+V"),
            Self::Tidy => ("bench.tidy", Icon::Rows, ""),
            Self::Home => ("blocks.home", Icon::Target, ""),
            Self::Fold => ("nodes.fold", Icon::Up, "H"),
            Self::Linked => ("nodes.linked", Icon::Target, "L"),
            Self::All => ("nodes.all", Icon::Rows, "Ctrl+A"),
            Self::Row => ("nodes.row", Icon::Rows, "Q"),
            Self::Column => ("nodes.column", Icon::Stack, ""),
            Self::Note => ("nodes.frame", Icon::Plus, "C"),
            Self::Unlink => ("nodes.unlink", Icon::Cut, "Alt"),
            Self::Arrange => ("nodes.arrange", Icon::Rows, ""),
            Self::Between => ("nodes.between", Icon::Plus, ""),
            Self::Straight => ("nodes.straight", Icon::Undo, ""),
            Self::Rename => ("act.rename", Icon::Code, ""),
            Self::Paint => ("nodes.paint", Icon::Ball, ""),
            Self::Save => ("block.save", Icon::Keep, ""),
            Self::Source => ("block.source", Icon::Code, ""),
        }
    }
}

pub fn file_deed(block: &Block) -> Option<Deed> {
    match block.is.id {
        "define" => Some(Deed::Save),
        id if id.starts_with(packs::MARK) => Some(Deed::Source),
        _ => None,
    }
}

pub fn deeds_of(program: &Program, at: &Ref, slot: Option<usize>) -> Vec<Deed> {
    let Some(block) = super::tree::get(program, at) else {
        return Vec::new();
    };
    let mut deeds = Vec::new();
    if let Some(number) = slot {
        if block.slot(number).takes_blocks() {
            deeds.push(Deed::Value(number));
        }
        deeds.push(Deed::Usual(number));
    }
    let inside = matches!(at.steps.last(), Some(Step::Slot(_)));
    let lone = inside || matches!(block.is.form, Form::Value(_));
    if !lone && block.is.form != Form::End {
        deeds.push(Deed::Below);
    }
    deeds.extend([Deed::Duplicate, Deed::Copy, Deed::Cut]);
    if !block.arms.is_empty() {
        deeds.push(Deed::Unwrap);
    }
    deeds.extend(file_deed(block));
    deeds.push(Deed::Delete);
    if !lone {
        deeds.push(Deed::DeleteAll);
    }
    deeds
}

fn row_of(language: Language, kind: &'static Kind) -> Row {
    Row {
        title: speech::title(language, kind),
        also: speech::title(Language::English, kind),
        ink: Some(ink_of_block(kind)),
        icon: None,
        note: super::shelf::title(language, kind.group),
        answer: Answer::Add(kind),
    }
}

pub fn value_menu(at: [f32; 2], spot: Spot, language: Language) -> Ask {
    Ask::finder(at, spot, language)
}

impl Ask {
    pub fn fill(
        at: [f32; 2],
        (place, number): (Ref, usize),
        (slot, own): (Slot, &str),
        rows: Vec<String>,
        language: Language,
    ) -> Self {
        let rows = rows.into_iter().map(|text| Row {
            ink: matches!(slot, Slot::Color(_)).then(|| paint_of(&text)),
            icon: None,
            note: "",
            title: speech::choice(language, slot, &text).to_owned(),
            also: text.clone(),
            answer: Answer::Fill(text),
        });
        let rows: Vec<_> = rows.collect();
        let exact = matches!(
            slot,
            Slot::Pick(_) | Slot::Flag | Slot::Variable | Slot::List | Slot::Input
        );
        Self {
            at,
            want: Want::Fill(place, number),
            typed: !exact || rows.len() > SHOWN,
            rows,
            exact,
            fresh: true,
            chosen: None,
            text: speech::choice(language, slot, own).to_owned(),
        }
    }

    pub fn finder(at: [f32; 2], spot: Spot, language: Language) -> Self {
        let fits = |kind: &&Kind| match (&spot, kind.form) {
            (Spot::Slot(..), form) => matches!(form, Form::Value(_)),
            (Spot::Before(at), Form::Event) => at.steps.is_empty() && at.index == 0,
            (Spot::Before(_), form) => !matches!(form, Form::Value(_)),
            (Spot::Free(_), _) => true,
        };
        let rows = all().filter(fits).map(|kind| row_of(language, kind)).collect();
        Self {
            at,
            want: Want::Add(spot),
            rows,
            typed: true,
            exact: false,
            fresh: true,
            chosen: Some(0),
            text: String::new(),
        }
    }

    fn kinds(
        (at, want): ([f32; 2], Want),
        fits: impl Fn(&Kind) -> bool,
        likes: impl Fn(&Kind) -> bool,
        language: Language,
    ) -> Self {
        let mut found: Vec<_> = all().filter(|kind| fits(kind)).collect();
        found.sort_by_key(|kind| !likes(kind));
        let mut ask = Self::finder(at, Spot::Free([0.0; 2]), language);
        ask.rows = found.into_iter().map(|kind| row_of(language, kind)).collect();
        ask.want = want;
        ask
    }

    pub fn wired(at: [f32; 2], (pin, place): (Pin, [f32; 2]), program: &Program, language: Language) -> Self {
        let owner = links::get(program, pin.seat());
        let given = owner.and_then(super::tree::value_kind);
        let wanted = match pin {
            Pin::Slot(_, slot) => {
                owner.and_then(|block| (slot < block.slots.len()).then(|| block.slot(slot).wants()))
            }
            _ => None,
        };
        let value = |kind: &Kind| matches!(kind.form, Form::Value(_));
        let fits = |kind: &Kind| match pin {
            Pin::Slot(..) => value(kind),
            Pin::Value(_) => kind.slots.iter().any(|slot| slot.takes_blocks()),
            Pin::Into(_) => !value(kind) && kind.form != Form::End,
            Pin::Next(_) | Pin::Arm(..) => !value(kind) && kind.form != Form::Event,
        };
        let likes = |kind: &Kind| match (kind.form, given) {
            (Form::Value(own), _) if wanted.is_some() => Some(own) == wanted,
            (_, Some(given)) => {
                let mut slots = kind.slots.iter();
                slots.any(|slot| slot.takes_blocks() && slot.wants() == given)
            }
            _ => true,
        };
        Self::kinds((at, Want::Wire(pin, place)), fits, likes, language)
    }

    pub fn between(at: [f32; 2], into: Seated, place: [f32; 2], language: Language) -> Self {
        let fits = |kind: &Kind| matches!(kind.form, Form::Action | Form::Wrap(_));
        Self::kinds((at, Want::Between(into, place)), fits, |_| true, language)
    }

    pub fn words(at: [f32; 2], want: Want, text: &str) -> Self {
        let mut ask = Self::finder(at, Spot::Free([0.0; 2]), Language::English);
        ask.rows.clear();
        (ask.want, ask.chosen) = (want, None);
        text.clone_into(&mut ask.text);
        ask
    }

    pub fn menu(
        at: [f32; 2],
        want: Want,
        deeds: &[Deed],
        word: impl Fn(&'static str) -> &'static str,
    ) -> Self {
        let rows = deeds.iter().map(|deed| {
            let (key, icon, note) = deed.sign();
            Row {
                title: word(key).to_owned(),
                also: String::new(),
                ink: None,
                icon: Some(icon),
                note,
                answer: Answer::Deed(*deed),
            }
        });
        Self {
            at,
            want,
            rows: rows.collect(),
            typed: false,
            exact: false,
            fresh: true,
            chosen: None,
            text: String::new(),
        }
    }

    fn found(&self, wanted: &str) -> Vec<usize> {
        let searches = self.want.finds() || (self.typed && self.rows.len() > SHOWN);
        let wanted = wanted.to_lowercase();
        let words: Vec<_> = wanted.split_whitespace().collect();
        let fits = |row: &Row| {
            let holds = |title: &str| {
                let title = title.to_lowercase();
                words.iter().all(|word| title.contains(word))
            };
            holds(&row.title) || holds(&row.also)
        };
        let changed = wanted != self.text.to_lowercase();
        (0..self.rows.len())
            .filter(|index| !searches || !changed && !self.want.finds() || fits(&self.rows[*index]))
            .collect()
    }
}

impl Bench {
    pub(super) fn answer(
        &mut self,
        ui: &mut Ui,
        [sought, nothing]: [&str; 2],
    ) -> Option<([f32; 2], (Want, Answer))> {
        let mut ask = self.ask.take()?;
        let name = "bench-ask";
        if std::mem::take(&mut ask.fresh) && ask.typed {
            ui.focus(name, &ask.text);
        }
        let wanted = ui.typed_in(name).unwrap_or_default().to_owned();
        let found = ask.found(&wanted);
        let field = if ask.typed { 34.0 } else { 0.0 };
        let searching = ask.want.finds();
        let shown = found.len().min(SHOWN).max(usize::from(searching));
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
        let empty = Rect::new(rest.x, rest.y + field, rest.w, ROW);
        if found.is_empty() && searching {
            ui.draw.label(empty, nothing, Theme::SMALL, Theme::faint(), 0.5);
        }
        let count = found.len().max(1);
        for (typed, step) in [(Typed::Down, 1), (Typed::Up, count - 1)] {
            if ui.take(typed) {
                ask.chosen = Some(ask.chosen.map_or(0, |chosen| (chosen + step) % count));
            }
        }
        let enter = ui.take(Typed::Enter) || ui.take(Typed::Tab);
        if ask.typed
            && ui.live_field(
                name,
                rest.take_top(29.0),
                if searching || ask.exact { sought } else { "" },
            )
            && (searching || ask.exact)
        {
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
            if let Some(icon) = own.icon {
                let mark = inner.take_left(16.0);
                ui.icon(icon, mark.center(), 13.0, Theme::soft());
                inner.take_left(8.0);
            }
            if !own.note.is_empty() {
                let wide = ui.draw.width(own.note, 11.0) + 6.0;
                let note = inner.take_right(wide);
                ui.draw.label(note, own.note, 11.0, Theme::faint(), 1.0);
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
            None if ask.typed && !ask.exact && (enter || away) && ask.want.fills() => {
                let exact = ask.rows.iter().find(|row| row.also == typed);
                let named = exact.or_else(|| ask.rows.iter().find(|row| row.title == typed));
                Some(named.map_or(Answer::Fill(typed), |row| row.answer.clone()))
            }
            None => None,
        };
        if answer.is_some() || away || enter {
            ui.stop_typing();
            return answer.map(|answer| (ask.at, (ask.want, answer)));
        }
        self.ask = Some(ask);
        None
    }
}

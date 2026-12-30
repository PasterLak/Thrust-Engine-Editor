use super::edits::{self, Done, Outcome};
use super::plan::FIELD;
use super::read::{Is, Sheet, Trail};
use super::tokens::{Dialect, tokens};
use crate::desk::guess;
use crate::desk::near::near;
use crate::desk::text::is_word;
use crate::desk::think::Word;
use crate::tongue::Tongue;
use thrust_play::minds::DEEDS;
use thrust_ui::{Rect, Theme, Typed, Ui, with_alpha};

const NAME: &str = "visual-field";
const LINE: f32 = 24.0;
const NEVER: &str = "\u{1}";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum New {
    Deed,
    When,
    If,
    Choose,
    Want,
    Repeat,
    Wait,
    Use,
    Until,
    ElseIf,
    Else,
    Mind,
    Rule,
    Condition,
}

impl New {
    pub fn key(self) -> &'static str {
        match self {
            Self::Deed => "visual.new.deed",
            Self::When => "visual.new.when",
            Self::If => "visual.new.if",
            Self::Choose => "visual.new.choose",
            Self::Want => "visual.new.want",
            Self::Repeat => "visual.new.repeat",
            Self::Wait => "visual.new.wait",
            Self::Use => "visual.new.use",
            Self::Until => "visual.new.until",
            Self::ElseIf => "visual.new.elseif",
            Self::Else => "visual.new.else",
            Self::Mind => "visual.new.mind",
            Self::Rule => "visual.new.rule",
            Self::Condition => "visual.new.condition",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::When => "when",
            Self::If => "if",
            Self::Choose => "choose",
            Self::Want => "want",
            Self::Repeat => "repeat",
            Self::Wait => "wait",
            Self::Use => "use",
            Self::Until => "until",
            Self::ElseIf => "else if",
            Self::Else => "else",
            Self::Mind => "mind",
            _ => "",
        }
    }

    pub fn asks(self) -> bool {
        !matches!(self, Self::Choose | Self::Else)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Target {
    Change {
        trail: Trail,
        slot: usize,
        was: String,
    },
    Add {
        above: Trail,
        index: usize,
        new: New,
        kin: String,
    },
}

impl Target {
    pub fn change(sheet: &Sheet, trail: &[usize], slot: usize) -> Option<Self> {
        let was = edits::shown(sheet, sheet.at(trail)?, slot);
        Some(Self::Change {
            trail: trail.to_vec(),
            slot,
            was,
        })
    }

    pub fn is_here(&self, sheet: &Sheet) -> bool {
        match self {
            Self::Change { trail, slot, was } => sheet
                .at(trail)
                .is_some_and(|item| edits::shown(sheet, item, *slot) == *was),
            Self::Add { above, index, .. } => {
                let kids = sheet.at(above).map(|item| item.kids.len());
                let all = if above.is_empty() {
                    Some(sheet.items.len())
                } else {
                    kids
                };
                all.is_some_and(|all| *index <= all)
            }
        }
    }
}

pub fn carry_out(sheet: &Sheet, target: &Target, typed: &str) -> Outcome {
    let typed = typed.trim();
    let (above, index, new) = match target {
        Target::Change { trail, slot, .. } => return edits::change(sheet, trail, *slot, typed),
        Target::Add {
            above, index, new, ..
        } => (above, *index, *new),
    };
    if typed.is_empty() && new.asks() {
        return Ok(Done {
            text: sheet.text.clone(),
            trail: above.clone(),
        });
    }
    let (own, notes) = tokens(typed, sheet.dialect);
    let braces = own
        .iter()
        .any(|token| matches!(&typed[token.at[0]..token.at[1]], "{" | "}"));
    if new != New::Deed && braces || !notes.is_empty() {
        return Err("visual.breaks");
    }
    let word = new.word();
    let text = match new {
        New::Until => return edits::until(sheet, above, typed),
        New::ElseIf => return edits::arm(sheet, &[above, &[0][..]].concat(), Some(typed)),
        New::Else => return edits::arm(sheet, &[above, &[0][..]].concat(), None),
        New::Choose => "choose { }".to_owned(),
        New::Mind => format!("mind {typed} {{\n}}"),
        New::When | New::If | New::Want | New::Repeat => format!("{word} {typed} {{ }}"),
        New::Wait | New::Use => format!("{word} {typed}"),
        New::Rule => format!("{}.", typed.trim_end_matches('.')),
        New::Deed | New::Condition => typed.to_owned(),
    };
    edits::add(sheet, above, index, &text)
}

pub struct Field {
    pub target: Target,
    pub text: String,
    pub told: Option<&'static str>,
    caret: usize,
    offers: Vec<String>,
    chosen: usize,
    moved: bool,
    list: Option<Rect>,
}

pub enum Said {
    Nothing,
    Closed,
    Done { text: String, away: bool },
}

pub struct Known<'a> {
    pub sheet: &'a Sheet,
    pub words: &'a [String],
    pub deeds: &'a [String],
    pub plans: &'a [String],
}

fn bytes(text: &str, letters: usize) -> usize {
    let found = text.char_indices().nth(letters);
    found.map_or(text.len(), |(index, _)| index)
}

fn start_of(text: &str, caret: usize) -> usize {
    text[..bytes(text, caret)].trim_end_matches(is_word).len()
}

impl Field {
    pub fn open(ui: &mut Ui, target: Target, text: &str) -> Self {
        ui.retype(NAME, text, usize::MAX);
        Self {
            target,
            text: text.to_owned(),
            told: None,
            caret: usize::MAX,
            offers: Vec::new(),
            chosen: 0,
            moved: false,
            list: None,
        }
    }

    pub fn offers(&self) -> &[String] {
        &self.offers
    }

    pub fn reach(&self) -> Option<Rect> {
        self.list
    }

    fn think(&mut self, known: &Known) {
        let start = &self.text[start_of(&self.text, self.caret)..bytes(&self.text, self.caret)];
        let minds = known.sheet.dialect == Dialect::Minds;
        let (is_use, is_deed) = match &self.target {
            Target::Add { new, .. } => (*new == New::Use, *new == New::Deed),
            Target::Change { trail, .. } => {
                let is = known.sheet.at(trail).map(|item| item.is);
                (is == Some(Is::Use), is == Some(Is::Deed))
            }
        };
        let plain = |all: &[String]| -> Vec<String> {
            let pool = all.iter().map(|word| Word::made(word, "", 0));
            let found = guess::offer(pool, start, &[]).map(|offer| offer.words);
            let words = found.unwrap_or_default().into_iter().take(8);
            words.map(|word| word.text).collect()
        };
        (self.chosen, self.moved) = (0, false);
        self.offers = if is_use {
            plain(known.plans)
        } else if is_deed && self.text.is_empty() {
            let usual = DEEDS.iter().map(|(name, _)| (*name).to_owned());
            plain(&known.deeds.iter().cloned().chain(usual).collect::<Vec<_>>())
        } else {
            let tongue = if minds { Tongue::Minds } else { Tongue::Rules };
            let around = [known.sheet.text.as_str()];
            let words = known.words.iter().map(String::as_str);
            let pool = near(around, words.chain(tongue.common().iter().copied()));
            let found = (start.chars().count() > 1)
                .then(|| guess::offer(pool, start, &[]))
                .flatten();
            let found = found.map(|offer| offer.words).unwrap_or_default();
            found.into_iter().take(8).map(|word| word.text).collect()
        };
    }

    fn accept(&mut self, ui: &mut Ui) {
        let Some(word) = self.offers.get(self.chosen) else {
            return;
        };
        let (from, to) = (start_of(&self.text, self.caret), bytes(&self.text, self.caret));
        let text = format!("{}{word}{}", &self.text[..from], &self.text[to..]);
        let caret = text[..from + word.len()].chars().count();
        ui.retype(NAME, &text, caret);
        (self.text, self.caret) = (text, caret);
        self.offers.clear();
    }

    pub fn show(&mut self, ui: &mut Ui, place: Rect, known: &Known, hint: &str) -> Said {
        let place = Rect::new(place.x, place.y, place.w.max(FIELD[0].min(200.0)), FIELD[1]);
        if ui.typed_in(NAME).is_none() {
            let text = self.text.clone();
            return Said::Done { text, away: true };
        }
        if !self.offers.is_empty() {
            let count = self.offers.len();
            if ui.take(Typed::Down) {
                self.chosen = if self.moved { (self.chosen + 1) % count } else { 0 };
                self.moved = true;
            } else if ui.take(Typed::Up) {
                (self.chosen, self.moved) = ((self.chosen + count - 1) % count, true);
            } else if ui.take(Typed::Tab) || self.moved && ui.take(Typed::Enter) {
                self.accept(ui);
            }
        }
        if ui.take(Typed::Escape) {
            ui.stop_typing();
            return Said::Closed;
        }
        let at = ui.pointer.at;
        let over = self
            .list
            .filter(|list| !self.offers.is_empty() && list.contains(at));
        if let Some(list) = over {
            let row = ((at[1] - list.y - 4.0) / LINE).max(0.0) as usize;
            self.chosen = row.min(self.offers.len() - 1);
            if ui.pressed() {
                self.accept(ui);
                return Said::Nothing;
            }
        }
        let was = ui.draw.lift(true);
        let enter = ui.pointer.typed.iter().any(|stroke| stroke.typed == Typed::Enter);
        let done = ui.text_field(NAME, place, NEVER, hint);
        ui.draw.lift(was);
        if let Some(text) = done {
            self.text.clone_from(&text);
            return Said::Done { text, away: !enter };
        }
        let now = ui.typed_in(NAME).unwrap_or_default().to_owned();
        let caret = ui.caret_in(NAME).unwrap_or(0);
        if now != self.text || self.caret == usize::MAX {
            let fresh = now != self.text || now.is_empty();
            (self.text, self.caret) = (now, caret);
            if fresh {
                self.told = None;
                self.think(known);
            }
        } else if caret != self.caret {
            self.caret = caret;
            self.offers.clear();
        }
        self.list(ui, place);
        Said::Nothing
    }

    fn list(&mut self, ui: &mut Ui, place: Rect) {
        self.list = None;
        if self.offers.is_empty() {
            return;
        }
        let sizes: Vec<f32> = self
            .offers
            .iter()
            .map(|word| ui.draw.width(word, Theme::SIZE))
            .collect();
        let wide = sizes.into_iter().fold(140.0, f32::max) + 24.0;
        let high = self.offers.len() as f32 * LINE + 8.0;
        let low = place.bottom() + 4.0;
        let top = if low + high > ui.screen.h {
            place.y - high - 4.0
        } else {
            low
        };
        let own = Rect::new(place.x, top, wide, high);
        let was = ui.draw.lift(true);
        crate::desk::float::sheet(ui, own);
        let mut rest = own.inset(4.0, 4.0);
        for (index, word) in self.offers.iter().enumerate() {
            let row = rest.take_top(LINE);
            if index == self.chosen {
                let share = if self.moved { 90 } else { 45 };
                ui.draw.fill(row, 4.0, with_alpha(Theme::accent(), share));
            }
            ui.draw
                .label(row.inset(8.0, 0.0), word, Theme::SIZE, Theme::text(), 0.0);
        }
        ui.draw.pop_clip();
        ui.draw.lift(was);
        self.list = Some(own);
    }
}

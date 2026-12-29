use super::read::{Is, Item, Sheet, Trail, Wrong};
use super::tokens::Dialect;
use super::{Target, edits};
use crate::desk::ink::links::{Names, recolor};
use crate::desk::ink::{Ink, paint_known};
use crate::tongue::Tongue;
use crate::words::Language;
use thrust_ui::{Rect, Ui};

pub const SIZE: f32 = 13.0;
pub const SMALL: f32 = 11.5;
pub const ROW: f32 = 19.0;
pub const FIELD: [f32; 2] = [290.0, 28.0];
pub const NOTE: f32 = 15.0;

pub type Pieces = Vec<(String, Ink, f32)>;

pub struct Row {
    pub slot: usize,
    pub label: &'static str,
    pub place: Rect,
    pub lines: Vec<Pieces>,
    pub open: bool,
}

pub struct Node {
    pub trail: Trail,
    pub is: Is,
    pub own: bool,
    pub place: Rect,
    pub rows: Vec<Row>,
    pub text: String,
    pub wrong: Option<(Rect, Vec<String>, bool)>,
    pub number: Option<usize>,
    pub line: usize,
}

pub struct Link {
    pub to: usize,
    pub path: Vec<[f32; 2]>,
}

pub struct Plus {
    pub above: Trail,
    pub index: usize,
    pub place: Rect,
    pub words: Option<&'static str>,
}

pub struct Group {
    pub name: String,
    pub place: Rect,
    pub last: usize,
}

#[derive(Default)]
pub struct Plan {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub pluses: Vec<Plus>,
    pub notes: Vec<(Rect, String)>,
    pub captions: Vec<(Rect, &'static str)>,
    pub groups: Vec<Group>,
    pub bands: Vec<(Rect, String)>,
    pub cards: Vec<(Rect, usize)>,
    pub field: Option<Rect>,
    pub size: [f32; 2],
}

pub struct Told {
    pub trail: Trail,
    pub text: String,
    pub severe: bool,
}

pub struct Maker<'a> {
    pub ui: &'a mut Ui,
    pub sheet: &'a Sheet,
    pub names: &'a Names,
    pub is_fact: &'a dyn Fn(&str) -> bool,
    pub language: Language,
    pub told: &'a [Told],
    pub drafts: &'a [(Trail, usize, String, &'static str)],
    pub open: Option<&'a Target>,
    pub plan: Plan,
}

fn pretty(word: &str) -> &str {
    match word {
        ">=" => "≥",
        "<=" => "≤",
        "!=" => "≠",
        other => other,
    }
}

impl Maker<'_> {
    pub fn say(&self, key: &'static str) -> &'static str {
        crate::words::find(self.language, key).unwrap_or(key)
    }

    fn inks(&self, text: &str) -> Vec<(usize, usize, Ink)> {
        let minds = self.sheet.dialect == Dialect::Minds;
        let tongue = if minds { Tongue::Minds } else { Tongue::Rules };
        let painted = paint_known(std::iter::once(text), tongue, self.names);
        let mut pieces = painted.into_iter().next().unwrap_or_default();
        if minds {
            let calls: Vec<_> = pieces
                .iter()
                .filter(|(from, to, ink)| *ink == Ink::Call && (self.is_fact)(&text[*from..*to]))
                .map(|(from, to, _)| (*from, *to))
                .collect();
            for (from, to) in calls {
                recolor(&mut pieces, from, to, Ink::Rule);
            }
        }
        pieces
    }

    pub fn wrap(&mut self, text: &str, room: f32) -> Vec<Pieces> {
        let inks = self.inks(text);
        let ink_at = |at: usize| {
            let own = inks.iter().find(|(from, to, _)| (*from..*to).contains(&at));
            own.map_or(Ink::Plain, |(_, _, ink)| *ink)
        };
        let rules = self.sheet.dialect == Dialect::Rules;
        let (mut lines, mut line, mut x) = (Vec::new(), Pieces::new(), 0.0_f32);
        let mut at = 0;
        for word in text.split_inclusive(' ') {
            let mut parts: Vec<(String, Ink)> = Vec::new();
            for (index, letter) in word.char_indices() {
                let ink = ink_at(at + index);
                match parts.last_mut() {
                    Some((own, last)) if *last == ink => own.push(letter),
                    _ => parts.push((letter.to_string(), ink)),
                }
            }
            at += word.len();
            if rules {
                let bare = word.trim_end();
                if pretty(bare) != bare {
                    parts = vec![(format!("{} ", pretty(bare)), Ink::Key)];
                }
            }
            let bare: String = parts.iter().map(|(own, _)| own.as_str()).collect();
            let wide = self.ui.draw.width(bare.trim_end(), SIZE);
            if x > 0.0 && x + wide > room {
                lines.push(std::mem::take(&mut line));
                x = 0.0;
            }
            for (own, ink) in parts {
                let wide = self.ui.draw.width(&own, SIZE);
                match line.last_mut() {
                    Some((before, last, _)) if *last == ink => before.push_str(&own),
                    _ => line.push((own, ink, x)),
                }
                x += wide;
            }
        }
        lines.push(line);
        lines
    }

    pub fn width_of(&mut self, lines: &[Pieces]) -> f32 {
        let ends = lines.iter().filter_map(|line| {
            let (text, _, x) = line.last()?;
            Some(x + self.ui.draw.width(text.trim_end(), SIZE))
        });
        ends.fold(0.0, f32::max)
    }

    pub fn folded(&mut self, text: &str, room: f32, size: f32) -> Vec<String> {
        let (mut lines, mut line) = (Vec::new(), String::new());
        for word in text.split_whitespace() {
            let next = format!("{line}{}{word}", if line.is_empty() { "" } else { " " });
            if !line.is_empty() && self.ui.draw.width(&next, size) > room {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = next;
            }
        }
        lines.push(line);
        lines
    }

    pub fn is_open(&self, trail: &[usize], slot: usize) -> bool {
        matches!(self.open, Some(Target::Change { trail: own, slot: at, .. }) if own == trail && *at == slot)
    }

    pub fn adds_at(&self, above: &[usize], index: usize) -> bool {
        matches!(self.open, Some(Target::Add { above: own, index: at, .. }) if own == above && *at == index)
    }

    pub fn row(&mut self, item: &Item, trail: &[usize], slot: usize, label: &'static str, room: f32) -> Row {
        let draft = self.drafts.iter().find(|own| own.0 == trail && own.1 == slot);
        let text = draft.map_or_else(|| edits::shown(self.sheet, item, slot), |own| own.2.clone());
        let lines = self.wrap(&text, room);
        let open = self.is_open(trail, slot);
        let (wide, high) = (self.width_of(&lines), lines.len() as f32 * ROW);
        let place = if open {
            Rect::new(0.0, 0.0, FIELD[0].max(wide), FIELD[1])
        } else {
            Rect::new(0.0, 0.0, wide, high)
        };
        Row {
            slot,
            label,
            place,
            lines,
            open,
        }
    }

    pub fn fault(&mut self, item: &Item, trail: &[usize], room: f32) -> Option<(Vec<String>, bool)> {
        let draft = self.drafts.iter().find(|own| own.0 == trail);
        let own = match (&item.wrong, draft) {
            (_, Some(draft)) => Some((self.say(draft.3).to_owned(), true)),
            (Some(Wrong::Key(key)), _) => Some((self.say(key).to_owned(), true)),
            (Some(Wrong::Told(told)), _) => Some((told.clone(), true)),
            _ => None,
        };
        let told = || self.told.iter().find(|told| told.trail == trail);
        let (text, severe) = own.or_else(|| told().map(|told| (told.text.clone(), told.severe)))?;
        Some((self.folded(&text, room, SMALL), severe))
    }

    pub fn note(&self, item: &Item) -> String {
        let notes = self.sheet.notes_above(item.whole[0]);
        let after = self.sheet.note_after(item.whole[1]);
        let bare = |note: [usize; 2]| {
            let own = self.sheet.said(note);
            own.trim_start_matches(['/', '#', '%']).trim().to_owned()
        };
        let lines = notes.into_iter().chain(after).map(bare);
        lines.collect::<Vec<_>>().join(" ")
    }

    pub fn node(&self, item: &Item, trail: Trail, place: Rect, rows: Vec<Row>) -> Node {
        let text = (0..item.words.len()).map(|slot| edits::shown(self.sheet, item, slot));
        let text = text.collect::<Vec<_>>().join(" | ");
        let name = text.split(['(', ' ']).next().unwrap_or_default();
        Node {
            own: self.names.contains(name),
            line: self.sheet.line_of(item.whole[0]),
            is: item.is,
            wrong: None,
            number: None,
            text,
            trail,
            place,
            rows,
        }
    }
}

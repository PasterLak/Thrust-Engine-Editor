use super::mind::{Ask, Mind, Spot, State, path_of};
use super::text::{Text, is_word};
use super::{Desk, OFFERS, Page};
use crate::tongue::Tongue;
use serde_json::Value;
use std::path::{Path, PathBuf};
use thrust_core::Result;
use thrust_ui::Rect;

const REST: f64 = 0.45;
const MOST: usize = 60;
pub(super) const FUNCTIONS: [u64; 2] = [2, 3];

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Word {
    pub text: String,
    pub detail: String,
    pub kind: u64,
    order: String,
}

#[derive(Default)]
pub struct Offer {
    pub words: Vec<Word>,
    pub chosen: usize,
    pub first: usize,
    pub place: Option<Rect>,
}

pub struct Aim {
    pub range: [usize; 2],
    pub(super) since: f64,
    pub(super) asked: bool,
    pub about: String,
}

pub struct Call {
    pub label: String,
    pub part: Option<[usize; 2]>,
}

#[derive(Default)]
pub struct Thought {
    pub mind: Option<Mind>,
    pub aim: Option<Aim>,
    pub call: Option<Call>,
    pool: Option<(PathBuf, usize, Vec<Word>)>,
    pub past: Vec<(PathBuf, u32)>,
    warm: bool,
    look: bool,
}

impl Word {
    fn plain(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            ..Self::default()
        }
    }

    pub(super) fn made(text: &str, detail: &str, kind: u64) -> Self {
        Self {
            detail: detail.to_owned(),
            kind,
            ..Self::plain(text)
        }
    }

    fn read(item: &Value) -> Option<Self> {
        let text = |name: &str| item.get(name).and_then(Value::as_str);
        let put = item.pointer("/textEdit/newText").and_then(Value::as_str);
        let label = text("label")?;
        Some(Self {
            text: put.or(text("insertText")).unwrap_or(label).to_owned(),
            detail: text("detail")
                .unwrap_or_default()
                .trim_start_matches("pub ")
                .to_owned(),
            kind: item.get("kind").and_then(Value::as_u64).unwrap_or(0),
            order: text("sortText").unwrap_or(label).to_owned(),
        })
    }

    fn takes_values(&self) -> bool {
        let inside = self.detail.split_once('(').map_or("", |(_, rest)| rest);
        let inside = inside.trim_start_matches("&mut self").trim_start_matches("&self");
        let inside = inside.trim_start_matches("mut self").trim_start_matches("self");
        !inside.trim_start_matches([',', ' ']).starts_with(')')
    }
}

fn list(value: &Value) -> &[Value] {
    let list = value.get("items").unwrap_or(value).as_array();
    list.map(Vec::as_slice).unwrap_or_default()
}

fn fitting(pool: &[Word], start: &str) -> Vec<Word> {
    let low = start.to_lowercase();
    let fits = |word: &&Word| word.text != start && word.text.to_lowercase().starts_with(&low);
    let mut words: Vec<_> = pool.iter().filter(fits).cloned().collect();
    words.sort_by(|one, other| {
        let key = |word: &Word| !word.text.starts_with(start);
        key(one)
            .cmp(&key(other))
            .then_with(|| one.order.cmp(&other.order))
    });
    words.dedup_by(|one, other| one.text == other.text);
    words.truncate(MOST);
    words
}

fn read_call(value: &Value) -> Option<Call> {
    let number = |value: &Value, name: &str| value.get(name).and_then(Value::as_u64);
    let active = number(value, "activeSignature").unwrap_or(0) as usize;
    let signature = value.get("signatures")?.get(active)?;
    let label = signature.get("label")?.as_str()?.replace('\n', " ");
    let part = number(signature, "activeParameter").or(number(value, "activeParameter"));
    let part = part.and_then(|part| {
        signature
            .get("parameters")?
            .get(part as usize)?
            .get("label")?
            .as_str()
    });
    let part = part.and_then(|part| label.find(part).map(|at| [at, at + part.len()]));
    Some(Call { label, part })
}

fn spot_of(page: &Page, place: usize) -> (Spot, [usize; 2]) {
    let line = page.text.line_of(place);
    let spot = Spot {
        path: page.path.clone(),
        edition: page.text.edition,
        place,
    };
    (spot, [line, place - page.text.start(line)])
}

fn after_dot(text: &Text, from: usize) -> bool {
    let before = &text.text[..from];
    let number = before
        .strip_suffix('.')
        .and_then(|rest| rest.rsplit(|letter| !is_word(letter)).next())
        .is_some_and(|word| word.starts_with(|letter: char| letter.is_ascii_digit()));
    (before.ends_with('.') && !before.ends_with("..") && !number) || before.ends_with("::")
}

impl Desk {
    fn is_ready(&self) -> bool {
        let page = self.pages.get(self.shown);
        let mind = self.thought.mind.as_ref();
        mind.is_some_and(|mind| mind.state == State::Ready)
            && page.is_some_and(|page| Tongue::of(&page.path) == Tongue::Rust)
    }

    pub fn state(&self) -> Option<State> {
        let page = self.pages.get(self.shown)?;
        let rust = Tongue::of(&page.path) == Tongue::Rust;
        self.thought.mind.as_ref().filter(|_| rust).map(|mind| mind.state)
    }

    pub fn install(&mut self) {
        let lost = self.state() == Some(State::Lost);
        self.thought = Thought {
            mind: Some(Mind::start(&self.root, !lost)),
            ..Thought::default()
        };
    }

    fn ask(&mut self, ask: Ask, place: usize) {
        if !self.is_ready() {
            return;
        }
        if let (Some(mind), Some(page)) = (&mut self.thought.mind, self.pages.get(self.shown)) {
            mind.learn(&page.path, page.text.edition, &page.text.text);
            let (spot, at) = spot_of(page, place);
            mind.ask(ask, spot, at);
        }
    }

    pub fn quiet_down(&mut self) {
        (self.offer, self.thought.call, self.thought.aim) = (None, None, None);
    }

    pub fn think(&mut self, now: f64) -> Result<bool> {
        let rust = |page: &Page| Tongue::of(&page.path) == Tongue::Rust;
        if !self.hints {
            self.thought = Thought::default();
            return Ok(false);
        }
        if self.thought.mind.is_none() {
            if !(self.visible && self.pages.get(self.shown).is_some_and(rust)) {
                return Ok(false);
            }
            self.thought.mind = Some(Mind::start(&self.root, false));
        }
        let Some(mind) = &mut self.thought.mind else {
            return Ok(false);
        };
        let answers = mind.poll();
        mind.forget(|path| self.pages.iter().any(|page| page.path == path));
        for page in self.pages.iter().filter(|page| rust(page)) {
            mind.learn(&page.path, page.text.edition, &page.text.text);
        }
        let mut busy = mind.is_busy() || !answers.is_empty();
        if self.is_ready() && !self.thought.warm {
            self.thought.warm = true;
            if let (Some(mind), Some(page)) = (&mut self.thought.mind, self.pages.get(self.shown)) {
                let (mut spot, at) = spot_of(page, page.text.text.len());
                spot.edition = u64::MAX;
                mind.ask(Ask::Words, spot, at);
            }
        }
        for (ask, spot, value) in answers {
            self.hear(ask, &spot, &value)?;
        }
        if let Some(aim) = &mut self.thought.aim
            && !aim.asked
        {
            busy = true;
            if now - aim.since > REST {
                aim.asked = true;
                let place = aim.range[0];
                self.ask(Ask::About, place);
            }
        }
        Ok(busy)
    }

    fn hear(&mut self, ask: Ask, spot: &Spot, value: &Value) -> Result<()> {
        let Some(page) = self.pages.get(self.shown) else {
            return Ok(());
        };
        if page.path != spot.path || page.text.edition != spot.edition {
            return Ok(());
        }
        match ask {
            Ask::Words if page.text.caret == spot.place => {
                let words = list(value).iter().filter_map(Word::read).collect();
                let from = page.text.word_at(spot.place)[0];
                self.thought.pool = Some((spot.path.clone(), from, words));
                self.show_pool();
            }
            Ask::Words => {}
            Ask::About => {
                let about = value.pointer("/contents/value").and_then(Value::as_str);
                if let Some(aim) = &mut self.thought.aim
                    && aim.range[0] == spot.place
                {
                    about.unwrap_or_default().clone_into(&mut aim.about);
                }
            }
            Ask::Call => self.thought.call = read_call(value),
            Ask::Origin => {
                let found = value.get(0).unwrap_or(value);
                let path = found
                    .get("uri")
                    .or(found.get("targetUri"))
                    .and_then(Value::as_str);
                let start = found
                    .pointer("/range/start")
                    .or(found.pointer("/targetSelectionRange/start"));
                let number = |name: &str| start.and_then(|start| start.get(name)?.as_u64()).unwrap_or(0);
                let (line, inside) = (number("line") as u32, number("character") as usize);
                let here = page.text.line_of(page.text.caret) as u32 + 1;
                if let Some(path) = path.and_then(path_of) {
                    if std::mem::take(&mut self.thought.look) {
                        let text = std::fs::read_to_string(&path).unwrap_or_default();
                        let root = super::roots::at(&path, &text, line + 1);
                        self.show_roots(spot.place, root.into_iter().collect());
                        return Ok(());
                    }
                    self.thought.past.push((spot.path.clone(), here));
                    self.open(&path, line + 1)?;
                    if let Some(page) = self.page() {
                        let place = page.text.start(line as usize) + inside;
                        if page.text.text.is_char_boundary(place) {
                            page.text.place(place, false);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn show_pool(&mut self) -> bool {
        self.offer = None;
        let Some((path, from, pool)) = &self.thought.pool else {
            return false;
        };
        let Some(page) = self.pages.get(self.shown).filter(|page| page.path == *path) else {
            return false;
        };
        let [start, _] = page.text.word_at(page.text.caret);
        if start != *from {
            return false;
        }
        let words = fitting(pool, &page.text.text[start..page.text.caret]);
        if !words.is_empty() {
            self.offer = Some(Offer {
                words,
                ..Offer::default()
            });
        }
        true
    }

    pub fn offer(&mut self) {
        if self.is_told() {
            return self.offer_told();
        }
        self.offer = None;
        let Some(page) = self.pages.get(self.shown) else {
            return;
        };
        let caret = page.text.caret;
        let from = page.text.word_at(caret)[0];
        let start = &page.text.text[from..caret];
        if start.starts_with(|letter: char| letter.is_ascii_digit()) {
            return;
        }
        if !self.is_ready() {
            return self.offer_near();
        }
        let before = page.text.text[..caret].chars().next_back();
        let calls = matches!(before, Some('(' | ',')) || self.thought.call.is_some();
        if !start.is_empty() || after_dot(&page.text, from) {
            self.show_pool();
            self.ask(Ask::Words, caret);
        }
        if calls {
            self.ask(Ask::Call, caret);
        }
    }

    pub fn offer_all(&mut self) {
        if let Some(caret) = self.pages.get(self.shown).map(|page| page.text.caret) {
            self.ask(Ask::Words, caret);
        }
    }

    fn offer_near(&mut self) {
        let Some(page) = self.pages.get(self.shown) else {
            return;
        };
        self.thought.call = super::told::call(&page.text, Tongue::of(&page.path));
        let text = &page.text;
        let [from, to] = text.word_at(text.caret);
        let start = &text.text[from..text.caret];
        if start.chars().count() < 2 {
            return;
        }
        let low = start.to_lowercase();
        let around = [&text.text[..from], &text.text[to..]];
        let near = around
            .into_iter()
            .flat_map(|part| part.split(|letter| !is_word(letter)));
        let known = self.words.iter().map(String::as_str);
        let mut words: Vec<Word> = Vec::new();
        let common = Tongue::of(&page.path).common().iter().copied();
        for word in near.chain(known).chain(common) {
            let fits = word.len() > start.len() && word.to_lowercase().starts_with(&low);
            if fits && !words.iter().any(|known| known.text == word) {
                words.push(super::told::hinted(word, Tongue::of(&page.path)));
            }
        }
        words.sort_by_key(|word| (!word.text.starts_with(start), word.text.len()));
        words.truncate(OFFERS);
        if !words.is_empty() {
            self.offer = Some(Offer {
                words,
                ..Offer::default()
            });
        }
    }

    pub fn accept(&mut self, now: f64) -> bool {
        let Some(offer) = self.offer.take() else {
            return false;
        };
        let Some(page) = self.pages.get_mut(self.shown) else {
            return false;
        };
        let word = &offer.words[offer.chosen];
        let text = &mut page.text;
        let brought = text.line(text.line_of(text.caret)).trim_start();
        let brought = brought.starts_with("use ") || brought.starts_with("pub use ");
        let free = !text.text[text.caret..].starts_with('(') && !brought;
        let call = FUNCTIONS.contains(&word.kind) && free && word.detail.contains('(');
        text.mark = text.word_at(text.caret)[0];
        text.put(&format!("{}{}", word.text, if call { "()" } else { "" }), now);
        (page.touched, page.follow) = (now, true);
        if call && word.takes_values() {
            let inside = page.text.caret - 1;
            page.text.place(inside, false);
            self.ask(Ask::Call, inside);
        }
        if self.is_told() {
            self.offer_told();
            self.offer = None;
        }
        true
    }

    pub fn go_to_origin(&mut self) -> Result<()> {
        if self.deed_here().is_some() {
            return self.go_to_deed();
        }
        if self.cross(false)? {
            return Ok(());
        }
        self.seek_origin(false)
    }

    pub fn look_at_origin(&mut self) -> Result<()> {
        if let Some((path, line)) = self.deed_here() {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let caret = self.pages.get(self.shown).map(|page| page.text.caret);
            if let (Some(root), Some(caret)) = (super::roots::at(&path, &text, line), caret) {
                self.show_roots(caret, vec![root]);
                return Ok(());
            }
        }
        if self.cross(true)? {
            return Ok(());
        }
        self.seek_origin(true)
    }

    fn seek_origin(&mut self, look: bool) -> Result<()> {
        if !self.is_ready() || self.is_question() {
            return self.search_root(look);
        }
        if let Some(caret) = self.pages.get(self.shown).map(|page| page.text.caret) {
            self.thought.look = look;
            self.ask(Ask::Origin, caret);
        }
        Ok(())
    }

    pub fn go_back(&mut self) -> Result<()> {
        match self.thought.past.pop() {
            Some((path, line)) => self.open(&path, line),
            None => Ok(()),
        }
    }

    pub fn aim_at(&mut self, place: Option<usize>, now: f64) {
        let ready = self.is_ready() && self.offer.is_none();
        let page = self.pages.get(self.shown).filter(|_| ready);
        let range = place
            .zip(page)
            .map(|(place, page)| page.text.word_at(place))
            .filter(|[from, to]| from < to);
        let Some(range) = range else {
            self.thought.aim = None;
            return;
        };
        if self.thought.aim.as_ref().is_none_or(|aim| aim.range != range) {
            self.thought.aim = Some(Aim {
                range,
                since: now,
                asked: false,
                about: String::new(),
            });
        }
    }
}

pub fn same(one: &Path, other: &Path) -> bool {
    plain(one) == plain(other)
}

pub fn is_inside(path: &Path, root: &Path) -> bool {
    root.as_os_str().is_empty() || plain(path).starts_with(&format!("{}/", plain(root)))
}

fn plain(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let path = path.trim_end_matches('/');
    if cfg!(windows) {
        path.to_lowercase()
    } else {
        path.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn word(text: &str, detail: &str, order: &str) -> Value {
        json!({ "label": text, "detail": detail, "kind": 2, "sortText": order })
    }

    #[test]
    fn words_that_fit_come_in_the_order_of_the_helper() {
        let value = json!({ "items": [word("each", "fn(&mut self, F)", "b"), word("Eager", "", "a"),
            word("elapsed", "", "a"), word("first", "", "0")] });
        let pool: Vec<_> = list(&value).iter().filter_map(Word::read).collect();
        let names = |start: &str| {
            let words = fitting(&pool, start).into_iter();
            words.map(|word| word.text).collect::<Vec<_>>()
        };
        assert_eq!(names("e"), ["elapsed", "each", "Eager"]);
        assert_eq!(names("each"), Vec::<String>::new());
        assert_eq!(names("").len(), 4);
        assert!(pool[0].takes_values());
        let bare = Word {
            detail: "fn(&self) -> f32".into(),
            ..Word::default()
        };
        assert!(!bare.takes_values());
    }

    #[test]
    fn the_part_of_a_call_is_found() {
        let value = json!({ "signatures": [{ "label": "fn clamp(self, min: f32, max: f32)",
            "parameters": [{ "label": "min: f32" }, { "label": "max: f32" }], "activeParameter": 1 }] });
        let call = read_call(&value).unwrap();
        let [from, to] = call.part.unwrap();
        assert_eq!(&call.label[from..to], "max: f32");
        assert!(read_call(&Value::Null).is_none());
    }

    #[test]
    fn members_are_offered_after_a_dot_but_not_after_a_number() {
        let after = |text: &str| after_dot(&Text::new(text.into()), text.len());
        assert!(after("a.") && after("Vec3::") && after("x1."));
        assert!(!after("1.") && !after("0..") && !after("a:"));
    }
}

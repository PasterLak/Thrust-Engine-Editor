mod ink;
mod text;
mod view;

use crate::builder::Problem;
use crate::carry;
use crate::home::write;
use crate::library::Cargo;
use crate::tongue::Tongue;
use crate::work::{Mood, Work};
use ink::{Piece, paint_all};
use std::path::{Path, PathBuf};
use text::{Text, Way, is_word};
use thrust_core::{Error, Result};
use thrust_play_build::blocks::Program;
use thrust_ui::{Clipboard, Rect, Stroke, Typed, Ui};
pub use view::show;

const LARGEST: u64 = 2_000_000;
const IDLE: f64 = 1.2;
const LOOK: f64 = 1.0;
const OFFERS: usize = 8;
pub struct Page {
    pub path: PathBuf,
    pub text: Text,
    saved: String,
    returns: bool,
    painted: (u64, Vec<Vec<Piece>>),
    touched: f64,
    scroll: f32,
    follow: bool,
    program: Option<(u64, std::result::Result<Program, String>)>,
}

#[derive(Default)]
struct Offer {
    words: Vec<String>,
    chosen: usize,
    place: Option<Rect>,
}

#[derive(Default)]
pub struct Desk {
    pub pages: Vec<Page>,
    pub shown: usize,
    pub visible: bool,
    pub focused: bool,
    pub raised: bool,
    pub live: bool,
    pub size: f32,
    pub words: Vec<String>,
    looked: f64,
    offer: Option<Offer>,
    seeking: bool,
    asking: bool,
    wanted: String,
}

fn load(path: &Path) -> Result<(String, bool)> {
    let wrap = || Error::wrap("editor.code", path.display());
    let length = std::fs::metadata(path).map_err(wrap())?.len();
    if length > LARGEST {
        return Err(Error::new(
            "editor.code",
            format!("{} is too large", path.display()),
        ));
    }
    let text = std::fs::read_to_string(path).map_err(Error::wrap("editor.code", path.display()))?;
    Ok((text.replace("\r\n", "\n"), text.contains("\r\n")))
}

impl Page {
    fn open(path: &Path) -> Result<Self> {
        let (text, returns) = load(path)?;
        Ok(Self {
            path: path.to_owned(),
            saved: text.clone(),
            text: Text::new(text),
            returns,
            painted: (0, Vec::new()),
            touched: 0.0,
            scroll: 0.0,
            follow: true,
            program: None,
        })
    }

    pub fn is_changed(&self) -> bool {
        self.text.text != self.saved
    }

    pub fn mistake(&mut self) -> Option<Option<&str>> {
        if Tongue::of(&self.path) != Tongue::Blocks {
            return None;
        }
        let edition = self.text.edition;
        if self.program.as_ref().is_none_or(|(known, _)| *known != edition) {
            self.program = Some((edition, Program::read(&self.text.text)));
        }
        let known = self.program.as_ref().map(|(_, known)| known);
        Some(known.and_then(|known| known.as_ref().err().map(String::as_str)))
    }

    pub fn take_program(&mut self) -> Option<Program> {
        match self.mistake()? {
            None => self.program.take()?.1.ok(),
            Some(_) => None,
        }
    }

    pub fn give_program(&mut self, program: Program) {
        self.program = Some((self.text.edition, Ok(program)));
    }

    pub fn rewrite(&mut self, program: Program, now: f64) {
        self.text.choose([0, self.text.text.len()]);
        self.text.put(&program.show(), now);
        self.touched = now - IDLE * 0.6;
        self.give_program(program);
    }

    pub fn travel(&mut self, back: bool, now: f64) {
        self.text.travel(back);
        self.touched = now - IDLE * 0.6;
    }

    fn save(&mut self) -> Result<()> {
        if !self.is_changed() {
            return Ok(());
        }
        let bytes = if self.returns {
            self.text.text.replace('\n', "\r\n")
        } else {
            self.text.text.clone()
        };
        write(&self.path, bytes.as_bytes())?;
        self.saved.clone_from(&self.text.text);
        Ok(())
    }

    fn refresh(&mut self) {
        let Ok((text, returns)) = load(&self.path) else {
            return;
        };
        if text == self.saved || self.is_changed() {
            return;
        }
        let (line, column) = (
            self.text.line_of(self.text.caret),
            self.text.column(self.text.caret),
        );
        let mut next = Text::new(text.clone());
        next.place(next.at(line, column), false);
        next.edition = self.text.edition + 1;
        (self.text, self.saved, self.returns) = (next, text, returns);
    }

    pub fn name(&self) -> String {
        let name = self
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
        name.unwrap_or_default()
    }

    fn paint(&mut self) {
        if self.painted.0 != self.text.edition {
            let lines = (0..self.text.lines()).map(|line| self.text.line(line));
            self.painted = (self.text.edition, paint_all(lines, Tongue::of(&self.path).keys()));
        }
    }

    fn owns(&self, problem: &Problem) -> bool {
        let plain = |path: &Path| path.to_string_lossy().replace('\\', "/").to_lowercase();
        problem
            .file
            .as_ref()
            .is_some_and(|file| plain(file) == plain(&self.path))
    }
}

pub fn panel(ui: &mut Ui, work: &mut Work, rect: Rect) {
    match show(ui, &mut work.desk, rect, &work.problems, work.language) {
        Ok(None) => {}
        Ok(Some(rest)) => return crate::blocks::show(ui, work, rest),
        Err(error) => work.tell(error.message, Mood::Bad),
    }
    let fits = |cargo: &Cargo| carry::word_for_code(cargo).is_some() || matches!(cargo, Cargo::Thing(_));
    if let Some(cargo) = carry::accept(ui, work, rect, fits) {
        let word = match cargo {
            Cargo::Thing(id) => work
                .document
                .state
                .find(id)
                .map(|thing| format!("{:?}", thing.name())),
            cargo => carry::word_for_code(&cargo),
        };
        let now = ui.now();
        if let (Some(word), Some(page)) = (word, work.desk.page()) {
            page.text.put(&word, now);
            page.touched = now;
        }
        (work.desk.focused, work.desk.offer) = (true, None);
    }
}

impl Desk {
    pub fn new(live: bool, size: f32) -> Self {
        Self {
            live,
            size,
            ..Self::default()
        }
    }

    pub fn page(&mut self) -> Option<&mut Page> {
        self.pages.get_mut(self.shown)
    }

    pub fn open(&mut self, path: &Path, line: u32) -> Result<()> {
        let known = self.pages.iter().position(|page| page.path == path);
        self.shown = match known {
            Some(index) => index,
            None => {
                self.pages.push(Page::open(path)?);
                self.pages.len() - 1
            }
        };
        if let Some(page) = self.page()
            && (line > 1 || known.is_none())
        {
            let place = page.text.at(line.max(1) as usize - 1, 0);
            page.text.place(place, false);
            page.text.go(Way::Home, false);
            page.follow = true;
        }
        (self.visible, self.focused, self.raised, self.offer) = (true, true, true, None);
        Ok(())
    }

    pub fn save(&mut self) -> Result<()> {
        self.pages.iter_mut().try_for_each(Page::save)
    }

    pub fn close(&mut self, index: usize) -> Result<()> {
        if let Some(page) = self.pages.get_mut(index) {
            page.save()?;
            self.pages.remove(index);
        }
        if index < self.shown || self.shown >= self.pages.len() {
            self.shown = self.shown.saturating_sub(1);
        }
        self.offer = None;
        if self.pages.is_empty() {
            (self.visible, self.focused) = (false, false);
        }
        Ok(())
    }

    pub fn refresh(&mut self) {
        self.pages.iter_mut().for_each(Page::refresh);
    }

    pub fn refresh_at(&mut self, now: f64) {
        if now - self.looked > LOOK && !self.pages.is_empty() {
            self.looked = now;
            self.refresh();
        }
    }

    pub fn poll(&mut self, now: f64) -> Result<()> {
        let live = self.live;
        let idle = |page: &&mut Page| live && page.is_changed() && now - page.touched > IDLE;
        self.pages.iter_mut().filter(idle).try_for_each(|page| {
            page.touched = now;
            page.save()
        })
    }

    pub fn is_waiting(&self) -> bool {
        self.live && self.pages.iter().any(Page::is_changed)
    }

    pub fn describe(&self) -> serde_json::Value {
        let page = self.pages.get(self.shown);
        serde_json::json!({
            "visible": self.visible, "focused": self.focused, "pages": self.pages.len(),
            "text": page.map(|page| page.text.text.as_str()), "changed": page.map(Page::is_changed),
            "line": page.map(|page| page.text.line_of(page.text.caret) + 1),
            "offers": self.offer.as_ref().map(|offer| offer.words.clone()),
        })
    }

    fn offer(&mut self) {
        self.offer = None;
        let Some(page) = self.pages.get(self.shown) else {
            return;
        };
        let text = &page.text;
        let [from, to] = text.word_at(text.caret);
        let start = &text.text[from..text.caret];
        if start.chars().count() < 2 || start.starts_with(|letter: char| letter.is_ascii_digit()) {
            return;
        }
        let low = start.to_lowercase();
        let around = [&text.text[..from], &text.text[to..]];
        let near = around
            .into_iter()
            .flat_map(|part| part.split(|letter| !is_word(letter)));
        let known = self.words.iter().map(String::as_str);
        let mut words: Vec<String> = Vec::new();
        for word in near
            .chain(known)
            .chain(Tongue::of(&page.path).common().iter().copied())
        {
            let fits = word.len() > start.len() && word.to_lowercase().starts_with(&low);
            if fits && !words.iter().any(|known| known == word) {
                words.push(word.to_owned());
            }
        }
        words.sort_by_key(|word| (!word.starts_with(start), word.len()));
        words.truncate(OFFERS);
        if !words.is_empty() {
            self.offer = Some(Offer {
                words,
                ..Offer::default()
            });
        }
    }

    fn accept(&mut self, now: f64) -> bool {
        let Some(offer) = self.offer.take() else {
            return false;
        };
        let Some(page) = self.pages.get_mut(self.shown) else {
            return false;
        };
        let [from, _] = page.text.word_at(page.text.caret);
        page.text.mark = from;
        page.text.put(&offer.words[offer.chosen], now);
        true
    }

    fn type_in(&mut self, stroke: Stroke, rows: usize, clipboard: &mut Clipboard, now: f64) -> Result<bool> {
        let Stroke { typed, modifiers } = stroke;
        let (shift, control) = (modifiers.shift, modifiers.control);
        if let Some(offer) = &mut self.offer {
            let count = offer.words.len();
            match typed {
                Typed::Down => offer.chosen = (offer.chosen + 1) % count,
                Typed::Up => offer.chosen = (offer.chosen + count - 1) % count,
                Typed::Tab | Typed::Enter => {
                    self.accept(now);
                }
                Typed::Escape => self.offer = None,
                _ => return self.edit(stroke, rows, clipboard, now),
            }
            return Ok(true);
        }
        match typed {
            Typed::Escape if self.seeking => self.seeking = false,
            Typed::Escape => self.focused = false,
            Typed::Shortcut('s') => self.save()?,
            Typed::Shortcut('w') => self.close(self.shown)?,
            Typed::Function(3) => {
                let wanted = self.wanted.clone();
                if let Some(page) = self.page() {
                    page.text.find(&wanted, shift);
                    page.follow = true;
                }
            }
            Typed::Tab if control => self.shown = (self.shown + 1) % self.pages.len().max(1),
            _ => return self.edit(stroke, rows, clipboard, now),
        }
        Ok(true)
    }

    fn edit(&mut self, stroke: Stroke, rows: usize, clipboard: &mut Clipboard, now: f64) -> Result<bool> {
        let Stroke { typed, modifiers } = stroke;
        let (shift, control) = (modifiers.shift, modifiers.control);
        let Some(page) = self.pages.get_mut(self.shown) else {
            return Ok(false);
        };
        let text = &mut page.text;
        let before = text.edition;
        match typed {
            Typed::Text(letter) if !letter.is_control() => text.type_letter(letter, now),
            Typed::Enter => text.enter(now),
            Typed::Tab => text.indent(shift, now),
            Typed::Backspace => text.erase(if control { Way::WordLeft } else { Way::Left }, now),
            Typed::Delete => text.erase(if control { Way::WordRight } else { Way::Right }, now),
            Typed::Left => text.go(if control { Way::WordLeft } else { Way::Left }, shift),
            Typed::Right => text.go(if control { Way::WordRight } else { Way::Right }, shift),
            Typed::Up => text.go(Way::Up(1), shift),
            Typed::Down => text.go(Way::Down(1), shift),
            Typed::PageUp => text.go(Way::Up(rows), shift),
            Typed::PageDown => text.go(Way::Down(rows), shift),
            Typed::Home => text.go(if control { Way::Top } else { Way::Home }, shift),
            Typed::End => text.go(if control { Way::Bottom } else { Way::End }, shift),
            Typed::Shortcut('a') => text.choose([0, text.text.len()]),
            Typed::Shortcut('z') => text.travel(!shift),
            Typed::Shortcut('y') => text.travel(false),
            Typed::Shortcut('d') => text.double(now),
            Typed::Shortcut('q') => text.comment(now),
            Typed::Shortcut('c' | 'x') => {
                if text.caret == text.mark {
                    text.whole_line();
                }
                clipboard.put(text.chosen());
                if typed == Typed::Shortcut('x') {
                    text.put("", now);
                }
            }
            Typed::Shortcut('v') => text.put(&clipboard.get(), now),
            Typed::Shortcut('f') => {
                if !text.chosen().is_empty() && !text.chosen().contains('\n') {
                    text.chosen().clone_into(&mut self.wanted);
                }
                (self.seeking, self.asking) = (true, true);
                return Ok(true);
            }
            _ => return Ok(false),
        }
        page.follow = true;
        if page.text.edition != before {
            page.touched = now;
        }
        match typed {
            Typed::Text(_) | Typed::Backspace if page.text.edition != before => self.offer(),
            _ => self.offer = None,
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_ui::Modifiers;

    #[test]
    fn pages_save_complete_and_follow_the_disk() {
        let root = std::env::temp_dir().join(format!("thrust-desk-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("a.rs");
        std::fs::write(&path, "one\r\ntwo\r\n").unwrap();
        let mut desk = Desk::new(true, 13.0);
        desk.open(&path, 2).unwrap();
        let mut clipboard = Clipboard::private();
        let mut press = |desk: &mut Desk, typed| {
            let modifiers = Modifiers::default();
            desk.type_in(Stroke { typed, modifiers }, 10, &mut clipboard, 1.0)
                .unwrap();
        };
        for letter in "velo".chars() {
            press(&mut desk, Typed::Text(letter));
        }
        assert_eq!(desk.offer.as_ref().unwrap().words, ["velocity"]);
        press(&mut desk, Typed::Tab);
        desk.poll(1.5).unwrap();
        assert!(desk.is_waiting());
        desk.poll(3.0).unwrap();
        assert!(!desk.is_waiting());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\r\nvelocitytwo\r\n");
        std::fs::write(&path, "é").unwrap();
        desk.refresh();
        assert_eq!(desk.page().unwrap().text.text, "é");
        desk.close(0).unwrap();
        assert!(!desk.visible);
        std::fs::remove_dir_all(root).unwrap();
    }
}

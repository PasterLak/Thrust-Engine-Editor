mod bridge;
mod deeds;
mod float;
mod guess;
pub mod ink;
mod mind;
mod near;
mod peek;
pub mod quotes;
mod roots;
pub mod text;
mod think;
mod told;
mod view;
mod visual;

use crate::builder::Problem;
use crate::carry;
use crate::home::write;
use crate::library::Cargo;
use crate::tongue::Tongue;
use crate::work::{Mood, Work};
use ink::Piece;
pub use ink::paint_all;
use std::path::{Path, PathBuf};
use text::{Text, Way};
use think::{Offer, Thought, is_inside, same};
use thrust_core::{Error, Result};
use thrust_play_build::blocks::Program;
use thrust_ui::{Clipboard, Rect, Stroke, Typed, Ui};
pub use view::show;

const LARGEST: u64 = 2_000_000;
const IDLE: f64 = 1.2;
const LOOK: f64 = 1.0;

pub struct Page {
    pub path: PathBuf,
    pub text: Text,
    pub locked: bool,
    saved: String,
    returns: bool,
    painted: (u64, Vec<Vec<Piece>>),
    names: ink::links::Names,
    bridged: bridge::Bridged,
    touched: f64,
    scroll: f32,
    follow: bool,
    program: Option<(u64, std::result::Result<Program, String>)>,
    drawn: (u64, Drawing),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Drawing {
    #[default]
    None,
    Written,
    Changed,
    Whole,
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
    pub root: PathBuf,
    pub hints: bool,
    pub drawn: Option<Drawing>,
    pub turning: Option<crate::convert::Preview>,
    pub thoughts: deeds::Thoughts,
    pub pictured: Option<bool>,
    visual: visual::Visual,
    thought: Thought,
    looked: f64,
    offer: Option<Offer>,
    seeking: bool,
    asking: bool,
    wanted: String,
    peek: Option<peek::Peek>,
    search: Option<peek::Search>,
    told: Option<peek::Told>,
    due: Vec<Stroke>,
    asks_menu: bool,
    shelf: Option<quotes::Shelf>,
    wants_shelf: bool,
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

pub fn paint_line(ui: &mut Ui, line: &str, pieces: &[Piece], [x, y]: [f32; 2], size: f32) {
    let cell = ui.draw.code_cell(size);
    for (from, to, ink) in pieces {
        let before = line[..*from].chars().count() as f32;
        let place = [x + before * cell, y];
        ui.draw.code(&line[*from..*to], place, size, view::color(*ink));
    }
}

impl Page {
    fn open(path: &Path) -> Result<Self> {
        let (text, returns) = load(path)?;
        Ok(Self {
            path: path.to_owned(),
            saved: text.clone(),
            text: Text::new(text),
            returns,
            locked: false,
            painted: (0, Vec::new()),
            names: ink::links::Names::new(),
            bridged: bridge::Bridged::default(),
            touched: 0.0,
            scroll: 0.0,
            follow: true,
            program: None,
            drawn: (0, Drawing::None),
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

    pub fn put_whole(&mut self, text: &str, now: f64) {
        self.text.choose([0, self.text.text.len()]);
        self.text.put(text, now);
        self.touched = now - IDLE * 0.6;
    }

    pub fn drawing(&mut self) -> Drawing {
        if Tongue::of(&self.path) != Tongue::Shader {
            return Drawing::None;
        }
        let edition = self.text.edition;
        if self.drawn.0 != edition || self.drawn.1 == Drawing::None {
            let found = match crate::shades::Graph::read(&self.text.text) {
                Some((_, true)) => Drawing::Whole,
                Some(_) => Drawing::Changed,
                None => Drawing::Written,
            };
            self.drawn = (edition, found);
        }
        self.drawn.1
    }

    pub fn is_drawn(&mut self) -> bool {
        self.drawing() == Drawing::Whole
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

    fn repaint(&mut self) {
        self.painted.0 = u64::MAX;
    }

    fn paint(&mut self) {
        if self.painted.0 != self.text.edition {
            let lines = (0..self.text.lines()).map(|line| self.text.line(line));
            let mut painted = ink::paint_known(lines, Tongue::of(&self.path), &self.names);
            self.bridged.tint(Tongue::of(&self.path), &mut painted);
            self.painted = (self.text.edition, painted);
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
        Ok(Some(rest)) if work.desk.turning.is_some() => return crate::convert::show(ui, work, rest),
        Ok(Some(rest)) if work.desk.page().is_some_and(|page| page.is_drawn()) => {
            return crate::shades::show(ui, work, rest);
        }
        Ok(Some(rest)) if work.desk.is_pictured() => visual::show(ui, work, rest),
        Ok(Some(rest)) => return crate::blocks::show(ui, work, rest),
        Err(error) => work.tell(error.message, Mood::Bad),
    }
    work.prefs.visual = work.desk.pictured.unwrap_or(work.prefs.visual);
    if std::mem::take(&mut work.desk.asks_menu) {
        work.menu = peek::menu(work, ui.pointer.at);
    }
    match work.desk.told.take() {
        Some(peek::Told::Nothing(word)) => {
            work.tell(format!("{}: {word}", work.t("desk.no.root")), Mood::Good);
        }
        Some(peek::Told::Command(shown)) => {
            work.tell(format!("{}: {shown}", work.t("desk.command")), Mood::Good);
        }
        None => {}
    }
    if let Some(drawing) = work.desk.drawn.take() {
        work.draw_shader(drawing, ui.now());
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
        if let (Some(word), Some(page)) = (word, work.desk.page().filter(|page| !page.locked)) {
            page.text.put(&word, now);
            page.touched = now;
        }
        (work.desk.focused, work.desk.offer) = (true, None);
    }
}

impl Desk {
    pub fn new(root: &Path, live: bool, size: f32) -> Self {
        Self {
            root: root.to_owned(),
            hints: true,
            live,
            size,
            ..Self::default()
        }
    }

    fn is_pictured(&self) -> bool {
        let known = self.pages.get(self.shown).and_then(visual::dialect_of);
        self.pictured == Some(true) && known.is_some()
    }

    pub fn page(&mut self) -> Option<&mut Page> {
        self.pages.get_mut(self.shown)
    }

    pub fn open(&mut self, path: &Path, line: u32) -> Result<()> {
        let known = self.pages.iter().position(|page| same(&page.path, path));
        self.shown = match known {
            Some(index) => index,
            None => {
                let mut page = Page::open(path)?;
                page.locked = !is_inside(path, &self.root);
                self.pages.push(page);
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
        (self.visible, self.focused, self.raised) = (true, true, true);
        self.quiet_down();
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

    pub fn forget_programs(&mut self) {
        self.refresh();
        self.pages.iter_mut().for_each(|page| page.program = None);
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

    pub fn shown(&self) -> Option<(&Path, &str)> {
        let page = self.pages.get(self.shown)?;
        Some((page.path.as_path(), page.text.text.as_str()))
    }

    pub fn describe(&self) -> serde_json::Value {
        let page = self.pages.get(self.shown);
        serde_json::json!({
            "visible": self.visible, "focused": self.focused, "pages": self.pages.len(),
            "text": page.map(|page| page.text.text.as_str()), "changed": page.map(Page::is_changed),
            "line": page.map(|page| page.text.line_of(page.text.caret) + 1),
            "offers": self.offer.as_ref().map(|offer| offer.words.iter().map(|word| word.text.clone()).collect::<Vec<_>>()),
            "hints": self.state().map(|state| format!("{state:?}")), "locked": page.map(|page| page.locked),
            "about": self.thought.aim.as_ref().map(|aim| aim.about.as_str()),
            "call": self.thought.call.as_ref().map(|call| call.label.as_str()),
            "file": page.map(Page::name),
            "peek": self.peek.as_ref().map(peek::Peek::describe),
            "marks": page.map(|page| page.names.len()),
            "tails": page.map(|page| page.bridged.describe()),
            "visual": self.is_pictured().then(|| self.visual.describe()),
            "running": self.thoughts.running.as_ref().map(|(_, line)| line),
        })
    }

    fn type_in(&mut self, stroke: Stroke, rows: usize, clipboard: &mut Clipboard, now: f64) -> Result<bool> {
        let Stroke { typed, modifiers } = stroke;
        let (shift, control) = (modifiers.shift, modifiers.control);
        if let Some(offer) = &mut self.offer {
            let count = offer.words.len();
            match typed {
                Typed::Down if !offer.sure => offer.sure = true,
                Typed::Down => offer.chosen = (offer.chosen + 1) % count,
                Typed::Up => (offer.chosen, offer.sure) = ((offer.chosen + count - 1) % count, true),
                Typed::Enter if !offer.sure => {
                    self.offer = None;
                    return self.edit(stroke, rows, clipboard, now);
                }
                Typed::Tab | Typed::Enter => {
                    self.accept(now);
                }
                Typed::Escape => self.offer = None,
                _ => return self.edit(stroke, rows, clipboard, now),
            }
            return Ok(true);
        }
        match typed {
            Typed::Escape if self.peek.is_some() => self.peek = None,
            Typed::Function(12) if modifiers.alt => self.look_at_origin()?,
            Typed::Escape if self.thought.call.is_some() => self.thought.call = None,
            Typed::Function(12) if shift => self.go_back()?,
            Typed::Function(12) => self.go_to_origin()?,
            Typed::Shortcut('l') if control => self.offer_all(),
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
        let writes = match typed {
            Typed::Text(_) | Typed::Enter | Typed::Tab | Typed::Backspace | Typed::Delete => true,
            Typed::Shortcut(letter) => "zydqxv".contains(letter),
            _ => false,
        };
        if page.locked && writes {
            return Ok(true);
        }
        let text = &mut page.text;
        let before = text.edition;
        let tongue = Tongue::of(&page.path);
        let note = tongue.note();
        match typed {
            Typed::Text('=') if tongue == Tongue::Thrust && told::is_double(text) => {}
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
            Typed::Shortcut('q') => text.comment(now, note),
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
            _ => self.quiet_down(),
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
        let mut desk = Desk::new(&root, true, 13.0);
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
        assert_eq!(desk.offer.as_ref().unwrap().words[0].text, "velocity");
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

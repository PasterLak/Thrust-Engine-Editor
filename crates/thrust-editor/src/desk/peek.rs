use super::roots::{Asked, Root, find};
use super::text::is_word;
use super::view::{Paper, color};
use super::{Desk, ink};
use crate::menu::{Menu, item};
use crate::tongue::Tongue;
use crate::words::{Language, find as say};
use crate::work::{Act, Work};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use thrust_core::{Error, Result};
use thrust_play_build::script::thrust::known;
use thrust_ui::{Icon, Modifiers, Rect, Stroke, Theme, Typed, Ui, id, with_alpha};

const ROWS: usize = 18;
const HEAD: f32 = 24.0;
const WIDEST: f32 = 860.0;

pub struct Peek {
    word: String,
    at: usize,
    roots: Vec<Root>,
    place: Rect,
}

pub struct Search {
    word: String,
    at: usize,
    here: (std::path::PathBuf, u32),
    look: bool,
    answer: Receiver<Vec<Root>>,
}

pub enum Told {
    Nothing(String),
    Command(String),
}

fn stroke(typed: Typed, [control, shift, alt]: [bool; 3]) -> Stroke {
    Stroke {
        typed,
        modifiers: Modifiers { shift, control, alt },
    }
}

impl Peek {
    pub fn describe(&self) -> serde_json::Value {
        let roots = self.roots.iter().map(|root| {
            let file = root.path.file_name().unwrap_or_default().to_string_lossy();
            format!("{file}:{}", root.line)
        });
        roots.collect()
    }
}

impl Desk {
    fn has_past(&self) -> bool {
        !self.thought.past.is_empty()
    }

    fn word_here(&self) -> Option<(String, usize)> {
        let page = self.pages.get(self.shown)?;
        let [from, to] = page.text.word_at(page.text.caret);
        let word = &page.text.text[from..to];
        let keys = Tongue::of(&page.path).keys();
        let named = word.starts_with(|letter: char| is_word(letter) && !letter.is_ascii_digit());
        (named && !keys.contains(&word)).then(|| (word.to_owned(), from))
    }

    pub(super) fn is_question(&self) -> bool {
        let page = self.pages.get(self.shown);
        page.zip(self.word_here()).is_some_and(|(page, (_, from))| {
            let start = page.text.start(page.text.line_of(from));
            super::roots::is_fact(&page.text.text[start..from], Tongue::of(&page.path))
        })
    }

    pub(super) fn search_root(&mut self, look: bool) -> Result<()> {
        let Some((word, from)) = self.word_here() else {
            return Ok(());
        };
        let Some(page) = self.pages.get(self.shown) else {
            return Ok(());
        };
        let line = page.text.line_of(from);
        let asked = Asked {
            root: self.root.clone(),
            path: page.path.clone(),
            word,
            before: page.text.text[page.text.start(line)..from].to_owned(),
            pages: self
                .pages
                .iter()
                .map(|page| (page.path.clone(), page.text.text.clone()))
                .collect(),
        };
        self.search_with(look, move || find(&asked))
    }

    pub(super) fn search_with(
        &mut self,
        look: bool,
        work: impl FnOnce() -> Vec<Root> + Send + 'static,
    ) -> Result<()> {
        self.peek = None;
        let (Some((word, from)), Some(page)) = (self.word_here(), self.pages.get(self.shown)) else {
            return Ok(());
        };
        let here = (page.path.clone(), page.text.line_of(from) as u32 + 1);
        let (tell, answer) = channel();
        thread::Builder::new()
            .name("roots".into())
            .spawn(move || tell.send(work()))
            .map_err(Error::wrap("editor.thread", "roots"))?;
        self.search = Some(Search {
            word,
            at: from,
            here,
            look,
            answer,
        });
        Ok(())
    }

    pub(super) fn show_roots(&mut self, at: usize, roots: Vec<Root>) {
        self.quiet_down();
        let page = self.pages.get(self.shown);
        let word = page.map(|page| {
            let [from, to] = page.text.word_at(at.min(page.text.text.len()));
            page.text.text[from..to].to_owned()
        });
        let word = word.unwrap_or_default();
        self.peek = Some(Peek {
            word,
            at,
            roots,
            place: Rect::default(),
        });
    }

    pub fn poll_roots(&mut self) -> Result<bool> {
        let Some(search) = &self.search else {
            return Ok(false);
        };
        let roots = match search.answer.try_recv() {
            Ok(roots) => roots,
            Err(TryRecvError::Empty) => return Ok(true),
            Err(TryRecvError::Disconnected) => Vec::new(),
        };
        let Some(search) = self.search.take() else {
            return Ok(true);
        };
        let still = self
            .pages
            .get(self.shown)
            .is_some_and(|page| page.path == search.here.0);
        if !still {
            return Ok(true);
        }
        if roots.is_empty() {
            let thrust = Tongue::of(&search.here.0) == Tongue::Thrust;
            let command = known::find(&search.word).filter(|_| thrust);
            self.told = Some(match command {
                Some(command) => Told::Command(command.shown()),
                None => Told::Nothing(search.word),
            });
        } else if search.look {
            self.show_roots(search.at, roots);
        } else if let Some(root) = roots.first() {
            self.go_from(search.here, root)?;
        }
        Ok(true)
    }

    pub(super) fn go_from(&mut self, here: (std::path::PathBuf, u32), root: &Root) -> Result<()> {
        self.save()?;
        self.open(&root.path, root.line)?;
        self.thought.past.push(here);
        Ok(())
    }

    pub(super) fn is_peeking_at(&self, at: [f32; 2]) -> bool {
        self.peek.as_ref().is_some_and(|peek| peek.place.contains(at))
    }

    pub fn strike(&mut self, stroke: Stroke) {
        self.focused = true;
        self.due.push(stroke);
    }
}

pub(super) fn show(ui: &mut Ui, desk: &mut Desk, paper: &Paper, language: Language) -> Result<()> {
    let root = desk.root.clone();
    let (Some(peek), Some(page)) = (&mut desk.peek, desk.pages.get(desk.shown)) else {
        return Ok(());
    };
    let (row, size) = (paper.row - 1.0, paper.size - 1.0);
    let cell = ui.draw.code_cell(size);
    let letters = peek.roots.iter().flat_map(|root| &root.lines);
    let long = letters.map(|line| line.chars().count()).max().unwrap_or(0);
    let whole: f32 = peek
        .roots
        .iter()
        .map(|root| HEAD + root.lines.len() as f32 * row + 8.0)
        .sum();
    let line = page.text.line_of(peek.at.min(page.text.text.len()));
    let below = paper.y(line + 1, page.scroll) + 4.0;
    let above = below - paper.row - 8.0;
    let room = (ui.screen.h - below - 8.0).max(above - 60.0);
    let high = (whole + 38.0).min(ROWS as f32 * row + 34.0).min(room.max(120.0));
    let top = if below + high > ui.screen.h {
        (above - high).max(4.0)
    } else {
        below
    };
    let wide = (long as f32 * cell + 84.0)
        .clamp(360.0, WIDEST)
        .min(ui.screen.w - 12.0);
    let left = paper.x(page.text.column(peek.at.min(page.text.text.len()))) - 12.0;
    let place = Rect::new(left.min(ui.screen.w - wide - 6.0).max(6.0), top, wide, high);
    peek.place = place;
    let was = ui.draw.lift(true);
    super::float::sheet(ui, place);
    let mut rest = place.inset(1.0, 1.0);
    let bar = rest.take_top(30.0);
    let title = format!(
        "{}: {}",
        say(language, "desk.peek").unwrap_or_default(),
        peek.word
    );
    ui.draw
        .label(bar.inset(12.0, 0.0), &title, Theme::SMALL, Theme::soft(), 0.0);
    let keys = say(language, "desk.peek.keys").unwrap_or_default();
    ui.draw
        .label(bar.inset(12.0, 0.0), keys, Theme::SMALL, Theme::faint(), 1.0);
    let body = rest.inset(0.0, 2.0);
    let offset = ui.scroll(("desk-peek", peek.at), body, whole);
    ui.draw.push_clip(body);
    let mut y = body.y - offset;
    let mut wanted = None;
    for (index, own) in peek.roots.iter().enumerate() {
        let tongue = Tongue::of(&own.path);
        let head = Rect::new(body.x, y, body.w, HEAD);
        let block = Rect::new(body.x, y, body.w - 10.0, HEAD + own.lines.len() as f32 * row);
        let held = ui.touch(id(("desk-root", index)), block);
        if held.over {
            ui.draw.fill(block, 4.0, with_alpha(Theme::accent(), 22));
        }
        if held.clicked {
            wanted = Some(own.clone());
        }
        let ink = Theme::tint(crate::signs::ink_of_tongue(tongue));
        ui.icon(
            crate::signs::of_tongue(tongue),
            [head.x + 18.0, head.center()[1]],
            13.0,
            ink,
        );
        let short = own.path.strip_prefix(&root).unwrap_or(&own.path);
        let short = format!("{}:{}", short.to_string_lossy().replace('\\', "/"), own.line);
        let mut name = head.inset(32.0, 0.0);
        name.w -= 8.0;
        ui.draw.label(name, &short, Theme::SMALL, Theme::accent(), 0.0);
        ui.icon(
            Icon::Leave,
            [head.right() - 22.0, head.center()[1]],
            11.0,
            if held.over { Theme::text() } else { Theme::faint() },
        );
        y += HEAD;
        let painted = ink::paint_all(own.lines.iter().map(String::as_str), tongue);
        for (at, (line, pieces)) in own.lines.iter().zip(&painted).enumerate() {
            let baseline = y + row * 0.5 + size * 0.34;
            if y + row > body.y && y < body.bottom() {
                let number = (own.first as usize + at).to_string();
                let x = body.x + 46.0 - number.len() as f32 * cell;
                ui.draw.code(&number, [x, baseline], size, Theme::faint());
                for (from, to, ink) in pieces {
                    let before = line[..*from].chars().count() as f32;
                    let spot = [body.x + 58.0 + before * cell, baseline];
                    ui.draw.code(&line[*from..*to], spot, size, color(*ink));
                }
            }
            y += row;
        }
        y += 8.0;
    }
    ui.draw.pop_clip();
    ui.draw.pop_clip();
    ui.draw.lift(was);
    if let Some(root) = wanted {
        let here = (page.path.clone(), line as u32 + 1);
        desk.peek = None;
        desk.go_from(here, &root)?;
    }
    Ok(())
}

pub fn menu(work: &Work, at: [f32; 2]) -> Option<Menu> {
    let desk = &work.desk;
    let page = desk.pages.get(desk.shown)?;
    let own = |key: &'static str, keys: &'static str, typed: Typed, with: [bool; 3]| {
        item(work.t(key), keys, Act::Desk(stroke(typed, with)))
    };
    let mut first = Vec::new();
    if let Some((word, _)) = desk.word_here() {
        let title = format!("{}: {word}", work.t("desk.peek"));
        let look = stroke(Typed::Function(12), [false, false, true]);
        first.push(item(title, "Alt+F12", Act::Desk(look)));
        first.push(own("desk.go", "F12", Typed::Function(12), [false; 3]));
        first.push(item(work.t("desk.uses"), "", Act::Hunt(word)));
    }
    if work.file_here().is_some() {
        first.push(item(work.t("desk.rename"), "F2", Act::RenameHere));
    }
    if desk.has_past() {
        first.push(own(
            "desk.back",
            "Shift+F12",
            Typed::Function(12),
            [false, true, false],
        ));
    }
    let control = [true, false, false];
    let letter = |key, keys, letter| own(key, keys, Typed::Shortcut(letter), control);
    let mut hold = Vec::new();
    if !page.locked {
        hold.push(letter("desk.cut", "Ctrl+X", 'x'));
    }
    hold.push(letter("act.copy", "Ctrl+C", 'c'));
    if !page.locked {
        hold.push(letter("act.paste", "Ctrl+V", 'v'));
    }
    hold.push(letter("act.all", "Ctrl+A", 'a'));
    let mut write = Vec::new();
    if !page.locked {
        write.push(letter("act.undo", "Ctrl+Z", 'z'));
        write.push(letter("act.redo", "Ctrl+Y", 'y'));
        write.push(letter("desk.comment", "Ctrl+Q", 'q'));
        write.push(letter("desk.twice", "Ctrl+D", 'd'));
    }
    let last = vec![
        letter("desk.find", "Ctrl+F", 'f'),
        item(work.t("folder.show"), "", Act::Reveal(page.path.clone())),
    ];
    Some(Menu::new(at, 300.0, vec![first, hold, write, last]))
}

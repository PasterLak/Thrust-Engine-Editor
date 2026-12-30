mod seek;

use crate::desk::Page;
use crate::dock::Pane;
use crate::drawer::Tab;
use crate::work::{Act, Mood, Work};
use seek::{Answer, Found, Kind, Needle, Spot, Ways, replaced, search};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id, with_alpha};

const ROW: f32 = 23.0;
const LEAD: usize = 40;

#[derive(Clone, PartialEq, Default)]
struct Wish {
    text: String,
    ways: Ways,
    edition: u64,
}

struct Change {
    path: PathBuf,
    before: String,
    after: String,
}

#[derive(Default)]
pub struct Hunt {
    wanted: String,
    instead: String,
    ways: Ways,
    edition: u64,
    asked: Wish,
    turn: Arc<AtomicU64>,
    job: Option<Receiver<Answer>>,
    probe: Option<(Wish, String, Receiver<Answer>)>,
    answer: Answer,
    changes: Vec<Change>,
    focus: bool,
}

fn is_code(kind: Kind) -> bool {
    matches!(kind, Kind::Code | Kind::Blocks)
}

impl Answer {
    fn count(&self, fits: impl Fn(Kind) -> bool) -> usize {
        let files = self.files.iter().filter(|file| fits(file.kind));
        files.map(|file| file.found.len()).sum()
    }
}

impl Hunt {
    pub fn stale(&mut self) {
        self.edition += 1;
    }

    pub fn describe(&self) -> Value {
        json!({
            "wanted": self.wanted, "instead": self.instead, "files": self.answer.files.len(),
            "count": self.answer.count(|_| true), "code": self.answer.count(is_code),
            "changes": self.changes.len(), "busy": self.job.is_some(),
        })
    }

    fn start(&self, root: &Path, open: Vec<(PathBuf, String)>, wish: &Wish) -> Option<Receiver<Answer>> {
        let needle = Needle::new(&wish.text, wish.ways)?;
        let (deliver, receiver) = channel();
        let (turn, root) = (self.turn.clone(), root.to_owned());
        let own = turn.load(Ordering::Relaxed);
        std::thread::spawn(move || {
            thrust_play_build::blocks::packs::load(&root);
            let go_on = || turn.load(Ordering::Relaxed) == own;
            if let Some(answer) = search(&root, &open, &needle, go_on) {
                drop(deliver.send(answer));
            }
        });
        Some(receiver)
    }
}

impl Work {
    pub(crate) fn pages_unsaved(&self) -> Vec<(PathBuf, String)> {
        let pages = self.desk.pages.iter().filter(|page| page.is_changed());
        pages
            .map(|page| (page.path.clone(), page.text.text.clone()))
            .collect()
    }

    pub fn hunt_for(&mut self, word: &str) {
        self.desk.focused = false;
        self.open_hunt();
        word.clone_into(&mut self.hunt.wanted);
    }

    pub fn open_hunt(&mut self) {
        let chosen = self
            .desk
            .pages
            .get(self.desk.shown)
            .map(|page| page.text.chosen());
        let chosen = chosen.filter(|text| self.desk.focused && !text.is_empty() && !text.contains('\n'));
        if let Some(chosen) = chosen {
            chosen.clone_into(&mut self.hunt.wanted);
        }
        self.reveals.push((Pane::Drawer(Tab::Search), false));
        self.hunt.focus = true;
        self.desk.focused = false;
        self.shells.focused = false;
    }

    pub fn mind_scripts(&mut self, [old, new]: [&str; 2]) {
        let left = self.document.state.things.iter().any(|thing| thing.name() == old);
        if left || old.is_empty() || new.is_empty() || old == new {
            return;
        }
        let ways = Ways {
            exact: true,
            whole: false,
            quoted: true,
        };
        let wish = Wish {
            text: old.to_owned(),
            ways,
            edition: 0,
        };
        let job = self.hunt.start(&self.project.root, self.pages_unsaved(), &wish);
        self.hunt.probe = job.map(|job| (wish, new.to_owned(), job));
    }

    pub fn poll_hunt(&mut self) -> bool {
        let probed = self
            .hunt
            .probe
            .as_ref()
            .map(|(.., job)| job.try_recv())
            .filter(|news| !matches!(news, Err(TryRecvError::Empty)));
        if let Some(news) = probed
            && let Some((wish, new, _)) = self.hunt.probe.take()
        {
            let count = news.map_or(0, |answer| answer.count(is_code));
            if count > 0 {
                let words = format!(
                    "{} {}: {count}. {}",
                    self.t("hunt.old"),
                    wish.text,
                    self.t("hunt.fix")
                );
                self.tell(words, Mood::Bad);
                (self.hunt.wanted, self.hunt.ways, self.hunt.instead) = (wish.text, wish.ways, new);
            }
            return true;
        }
        match self.hunt.job.as_ref().map(Receiver::try_recv) {
            Some(Ok(answer)) => {
                self.hunt.answer = answer;
                self.hunt.job = None;
                true
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.hunt.job = None;
                true
            }
            _ => false,
        }
    }

    pub(crate) fn put_text(&mut self, path: &Path, before: &str, after: &str) -> thrust_core::Result<bool> {
        let now = self.now;
        if let Some(page) = self.desk.pages.iter_mut().find(|page| page.path == path) {
            if page.text.text != before.replace("\r\n", "\n") {
                return Ok(false);
            }
            Page::put_whole(page, &after.replace("\r\n", "\n"), now);
            return Ok(true);
        }
        let own = std::fs::read_to_string(path).unwrap_or_default();
        if own != before {
            return Ok(false);
        }
        crate::home::write(path, after.as_bytes()).map(|()| true)
    }

    pub(crate) fn text_of(&self, path: &Path) -> Option<String> {
        let page = self.desk.pages.iter().find(|page| page.path == path);
        page.map(|page| page.text.text.clone())
            .or_else(|| std::fs::read_to_string(path).ok())
    }

    fn replace_all(&mut self) {
        let Some(needle) = Needle::new(&self.hunt.wanted, self.hunt.ways) else {
            return;
        };
        let files = self.hunt.answer.files.iter().filter(|file| is_code(file.kind));
        let files: Vec<_> = files.map(|file| (file.path.clone(), file.kind)).collect();
        let instead = self.hunt.instead.clone();
        let mut changes = Vec::new();
        for (path, kind) in files {
            let Some(before) = self.text_of(&path) else {
                continue;
            };
            let Some(after) = replaced(kind, &before, &needle, &instead) else {
                continue;
            };
            match self.put_text(&path, &before, &after) {
                Ok(true) => changes.push(Change { path, before, after }),
                Ok(false) => {}
                Err(error) => self.tell(error.message, Mood::Bad),
            }
        }
        if !changes.is_empty() {
            self.tell(format!("{}: {}", self.t("hunt.done"), changes.len()), Mood::Good);
            self.hunt.changes = changes;
        }
        self.hunt.stale();
    }

    fn replace_back(&mut self) {
        let mut kept = 0;
        for change in std::mem::take(&mut self.hunt.changes) {
            match self.put_text(&change.path, &change.after, &change.before) {
                Ok(true) => {}
                Ok(false) => kept += 1,
                Err(error) => self.tell(error.message, Mood::Bad),
            }
        }
        if kept > 0 {
            self.tell(format!("{}: {kept}", self.t("hunt.kept")), Mood::Bad);
        }
        self.hunt.stale();
    }

    fn go_to(&mut self, path: PathBuf, kind: Kind, spot: &Spot) {
        match (kind, spot) {
            (Kind::Scene, Spot::Thing(thing)) => {
                let name = crate::project::scene_name(&path);
                self.open_scene(&name);
                if self.scene == name && self.document.state.find(*thing).is_some() {
                    self.bare_around(*thing);
                    self.select(*thing);
                    self.act(Act::Focus);
                }
            }
            (Kind::Prefab, _) => {
                let name = self.prefab_scene(&path);
                self.act(Act::OpenScene(name));
            }
            (_, Spot::Line(line)) => self.act(Act::OpenFile(path, *line)),
            _ => self.act(Act::OpenFile(path, 1)),
        }
    }
}

fn head(ui: &mut Ui, work: &mut Work, mut bar: Rect) {
    if std::mem::take(&mut work.hunt.focus) {
        ui.focus("hunt-find", &work.hunt.wanted);
    }
    let field = bar.take_left((bar.w * 0.3).clamp(110.0, 280.0));
    let (hint, clear) = (work.t("hunt.find"), work.t("find.clear"));
    let mut wanted = work.hunt.wanted.clone();
    let typed = ui.search_field("hunt-find", field, &mut wanted, hint, clear);
    work.hunt.wanted = typed;
    bar.take_left(6.0);
    let mut ways = work.hunt.ways;
    for (key, sign, on) in [
        ("hunt.exact", "Aa", &mut ways.exact),
        ("hunt.whole", "ab|", &mut ways.whole),
        ("hunt.quoted", "\"…\"", &mut ways.quoted),
    ] {
        let place = bar.take_left(40.0);
        let tone = if *on { Tone::Main } else { Tone::Quiet };
        if ui.button(key, place, sign, tone) {
            *on = !*on;
        }
        let held = ui.touch(id((key, "tip")), place);
        ui.tooltip(held, place, work.t(key));
        bar.take_left(3.0);
    }
    work.hunt.ways = ways;
    bar.take_left(8.0);
    if bar.w < 200.0 {
        return;
    }
    let field = bar.take_left((bar.w * 0.36).clamp(100.0, 240.0));
    let mut instead = work.hunt.instead.clone();
    let typed = ui.search_field("hunt-instead", field, &mut instead, work.t("hunt.instead"), clear);
    work.hunt.instead = typed;
    bar.take_left(6.0);
    let count = work.hunt.answer.count(is_code);
    if count > 0 && work.hunt.job.is_none() {
        let words = format!("{}  {count}", work.t("hunt.replace"));
        let wide = ui.draw.width(&words, Theme::SIZE) + 24.0;
        let place = bar.take_left(wide.min(bar.w));
        if ui.button("hunt-replace", place, &words, Tone::Plain) {
            ui.stop_typing();
            work.replace_all();
        }
        bar.take_left(6.0);
    }
    if !work.hunt.changes.is_empty() {
        let words = work.t("hunt.back");
        let wide = ui.draw.width(words, Theme::SIZE) + 24.0;
        if ui.button("hunt-back", bar.take_left(wide.min(bar.w)), words, Tone::Plain) {
            work.replace_back();
        }
    }
}

fn piece(found: &Found) -> [&str; 3] {
    let [from, to] = found.mark;
    let before = found.text[..from].trim_start();
    let skipped = before.chars().count().saturating_sub(LEAD);
    let start = before.char_indices().nth(skipped).map_or(0, |(at, _)| at);
    [
        &before[start..],
        &found.text[from..to],
        found.text[to..].trim_end(),
    ]
}

fn line(ui: &mut Ui, found: &Found, mut place: Rect) {
    place.take_left(26.0);
    let label = match found.spot {
        Spot::Line(line) => line.to_string(),
        _ => found.label.clone(),
    };
    let least = if matches!(found.spot, Spot::Line(_)) {
        34.0
    } else {
        0.0
    };
    let wide = (ui.draw.width(&label, Theme::SMALL) + 14.0).clamp(least, place.w * 0.5);
    ui.draw
        .label(place.take_left(wide), &label, Theme::SMALL, Theme::faint(), 0.0);
    let [before, own, after] = piece(found);
    for (text, marked) in [(before, false), (own, true), (after, false)] {
        let wide = ui.draw.width(text, Theme::SIZE).min(place.w);
        let spot = place.take_left(wide);
        if marked {
            ui.draw
                .fill(spot.inset(-1.0, 3.0), 3.0, with_alpha(Theme::accent(), 90));
        }
        let ink = if marked { Theme::text() } else { Theme::soft() };
        ui.draw.label(
            Rect::new(spot.x, spot.y, spot.w + 1.0, spot.h),
            text,
            Theme::SIZE,
            ink,
            0.0,
        );
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, mut inner: Rect) {
    head(ui, work, inner.take_top(28.0));
    inner.take_top(6.0);
    let wish = Wish {
        text: work.hunt.wanted.clone(),
        ways: work.hunt.ways,
        edition: work.hunt.edition,
    };
    if wish != work.hunt.asked {
        work.hunt.turn.fetch_add(1, Ordering::Relaxed);
        work.hunt.job = work.hunt.start(&work.project.root, work.pages_unsaved(), &wish);
        if work.hunt.job.is_none() {
            work.hunt.answer = Answer::default();
        }
        work.hunt.asked = wish;
    }
    let answer = std::mem::take(&mut work.hunt.answer);
    let key = match (work.hunt.wanted.is_empty(), answer.files.is_empty()) {
        (true, _) => Some("hunt.about"),
        (_, true) if work.hunt.job.is_none() => Some("shelf.nothing"),
        _ => None,
    };
    if let Some(key) = key {
        crate::hollow::show(ui, inner, Icon::Search, work.t(key));
        work.hunt.answer = answer;
        return;
    }
    let rows = answer.files.len() + answer.count(|_| true) + usize::from(answer.more);
    let offset = ui.scroll("hunt", inner, rows as f32 * ROW);
    ui.draw.push_clip(inner);
    let mut top = inner.y - offset;
    let mut asked = None;
    for (index, file) in answer.files.iter().enumerate() {
        let tall = ROW * (1 + file.found.len()) as f32;
        if top + tall < inner.y || top > inner.bottom() {
            top += tall;
            continue;
        }
        let mut place = Rect::new(inner.x, top, inner.w - 8.0, ROW);
        let icon = match file.kind {
            Kind::Code | Kind::Drawn => Icon::Code,
            Kind::Blocks => Icon::Blocks,
            Kind::Scene => Icon::Film,
            Kind::Prefab => Icon::Box,
        };
        ui.icon(icon, place.take_left(20.0).center(), 12.0, Theme::accent());
        let name = file.path.strip_prefix(&work.project.root).unwrap_or(&file.path);
        let name = name.to_string_lossy().replace('\\', "/");
        let words = format!("{name}   {}", file.found.len());
        ui.draw.label(place, &words, Theme::SIZE, Theme::text(), 0.0);
        for (row, found) in file.found.iter().enumerate() {
            let place = Rect::new(inner.x, top + ROW * (row + 1) as f32, inner.w - 8.0, ROW);
            if place.bottom() < inner.y || place.y > inner.bottom() {
                continue;
            }
            let held = ui.touch(id(("hunt-row", index, row)), place);
            if held.over {
                ui.draw.fill(place, 4.0, Theme::raised());
            }
            line(ui, found, place);
            if held.clicked {
                asked = Some((index, row));
            }
        }
        top += tall;
    }
    if answer.more {
        let place = Rect::new(inner.x, top, inner.w, ROW);
        ui.draw
            .label(place, work.t("hunt.more"), Theme::SMALL, Theme::faint(), 0.0);
    }
    ui.draw.pop_clip();
    if let Some((index, row)) = asked {
        let file = &answer.files[index];
        ui.stop_typing();
        work.go_to(file.path.clone(), file.kind, &file.found[row].spot);
    }
    work.hunt.answer = answer;
}

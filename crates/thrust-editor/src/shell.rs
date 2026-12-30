mod keys;
mod link;
pub mod screen;

use crate::menu::{Menu, item};
use crate::terminal::spot;
use crate::work::{Act, Mood, Work};
use link::Link;
use screen::{BOLD, Cell, FAINT, Ink, Screen, TURNED, UNDER};
use std::path::{Path, PathBuf};
use thrust_ui::{Color, Cursor, Icon, Rect, Theme, Tone, Typed, Ui, id, mix, with_alpha};

const SIZE: f32 = 13.0;
const ROW: f32 = 17.0;
const PIECES: usize = 32;
const MOST: usize = 8;

const INKS: [Color; 16] = [
    [90, 96, 110, 255],
    [224, 86, 80, 255],
    [74, 174, 98, 255],
    [208, 158, 50, 255],
    [78, 136, 232, 255],
    [186, 106, 212, 255],
    [46, 168, 184, 255],
    [158, 164, 176, 255],
    [120, 128, 144, 255],
    [240, 110, 104, 255],
    [96, 196, 118, 255],
    [226, 180, 74, 255],
    [106, 160, 246, 255],
    [206, 132, 230, 255],
    [70, 190, 206, 255],
    [190, 196, 208, 255],
];

pub struct Shell {
    number: u32,
    screen: Screen,
    link: Option<Link>,
    line: String,
    from: [usize; 2],
    marked: Option<[[usize; 2]; 2]>,
}

#[derive(Default)]
pub struct Shells {
    all: Vec<Shell>,
    chosen: usize,
    count: u32,
    pub focused: bool,
    seen: Option<Rect>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Deed {
    Fresh,
    Close,
    Copy,
    Paste,
    Clear,
    Pick(usize),
}

impl Shell {
    fn new(number: u32, root: &Path, size: [usize; 2]) -> Self {
        let mut shell = Self {
            number,
            screen: Screen::new(size),
            link: None,
            line: String::new(),
            from: [0; 2],
            marked: None,
        };
        shell.start(root);
        shell
    }

    fn start(&mut self, root: &Path) {
        match Link::start(root, self.screen.size()) {
            Ok(link) => {
                self.screen.raw = link.whole;
                self.link = Some(link);
            }
            Err(error) => self.screen.feed(error.message.as_bytes()),
        }
    }

    fn poll(&mut self, ended: &str) -> bool {
        let Some(link) = &mut self.link else {
            return false;
        };
        let mut news = false;
        for _ in 0..PIECES {
            let Ok(piece) = link.heard.try_recv() else {
                break;
            };
            self.screen.feed(&piece);
            news = true;
        }
        let answers = std::mem::take(&mut self.screen.answers);
        if !answers.is_empty() {
            link.send(answers);
        }
        if !news && link.is_over() {
            self.link = None;
            self.screen
                .feed(format!("\r\n\u{1b}[0;2m{ended}\u{1b}[0m\r\n").as_bytes());
            return true;
        }
        news
    }

    fn send(&mut self, bytes: Vec<u8>) {
        let Some(link) = &self.link else { return };
        if link.whole {
            return link.send(bytes);
        }
        for letter in String::from_utf8_lossy(&bytes).chars() {
            match letter {
                '\r' | '\n' => {
                    self.screen.feed(b"\r\n");
                    let line = std::mem::take(&mut self.line) + "\r\n";
                    link.send(line.into_bytes());
                }
                '\u{7f}' if self.line.pop().is_some() => self.screen.feed(b"\x08 \x08"),
                letter if !letter.is_control() => {
                    self.line.push(letter);
                    self.screen.feed(letter.to_string().as_bytes());
                }
                _ => {}
            }
        }
    }

    fn paste(&mut self, text: &str) {
        let text = text.replace("\r\n", "\r").replace('\n', "\r");
        let text = text.replace('\u{1b}', "");
        let text = if self.screen.framed {
            format!("\u{1b}[200~{text}\u{1b}[201~")
        } else {
            text
        };
        self.send(text.into_bytes());
    }

    fn range(&self) -> Option<[[usize; 2]; 2]> {
        let [one, two] = self.marked?;
        let turned = (one[1], one[0]) > (two[1], two[0]);
        Some(if turned { [two, one] } else { [one, two] })
    }

    fn marked_text(&self) -> Option<String> {
        let [low, high] = self.range()?;
        let lines = (low[1]..=high[1]).map(|line| {
            let from = if line == low[1] { low[0] } else { 0 };
            let to = if line == high[1] { high[0] + 1 } else { usize::MAX };
            self.screen.words(line, from, to)
        });
        Some(lines.collect::<Vec<_>>().join("\n"))
    }
}

impl Shells {
    fn own(&mut self) -> Option<&mut Shell> {
        self.all.get_mut(self.chosen)
    }

    pub fn poll(&mut self, ended: &str) -> bool {
        let polled = self.all.iter_mut().map(|shell| shell.poll(ended));
        polled.fold(false, |any, news| any | news)
    }

    fn add(&mut self, root: &Path, size: [usize; 2]) {
        if self.all.len() < MOST {
            self.count += 1;
            self.all.push(Shell::new(self.count, root, size));
            self.chosen = self.all.len() - 1;
        }
    }

    pub fn describe(&self) -> serde_json::Value {
        let lines = self.all.get(self.chosen).map(|shell| {
            let lines = (0..shell.screen.count()).rev();
            let lines = lines.map(|line| shell.screen.words(line, 0, usize::MAX));
            lines.filter(|line| !line.is_empty()).take(20).collect::<Vec<_>>()
        });
        serde_json::json!({ "lines": lines, "count": self.all.len(), "focused": self.focused })
    }
}

impl Work {
    pub fn do_shell(&mut self, deed: Deed, clipboard: &mut thrust_ui::Clipboard) {
        let size = self.shells.own().map_or([80, 24], |shell| shell.screen.size());
        match deed {
            Deed::Fresh => {
                let root = self.project.root.clone();
                self.shells.add(&root, size);
            }
            Deed::Pick(index) => self.shells.chosen = index,
            Deed::Close => {
                if self.shells.chosen < self.shells.all.len() {
                    self.shells.all.remove(self.shells.chosen);
                }
                self.shells.chosen = self.shells.chosen.min(self.shells.all.len().saturating_sub(1));
            }
            Deed::Copy => {
                if let Some(text) = self.shells.own().and_then(|shell| shell.marked_text()) {
                    clipboard.put(&text);
                }
            }
            Deed::Paste => {
                let text = clipboard.get();
                if let Some(shell) = self.shells.own() {
                    shell.paste(&text);
                }
            }
            Deed::Clear => {
                if let Some(shell) = self.shells.own() {
                    shell.screen.past.clear();
                    shell.marked = None;
                    shell.send(vec![12]);
                }
            }
        }
    }
}

pub fn keys(ui: &mut Ui, work: &mut Work) {
    let seen = work.shells.seen.take();
    let away = ui.pressed() && !seen.is_some_and(|rect| rect.contains(ui.pointer.at));
    if seen.is_none() || away {
        work.shells.focused = false;
    }
    let above = work.palette.is_some()
        || work.menu.is_some()
        || work.picker.is_some()
        || work.settings.is_some()
        || work.question.is_some()
        || work.helping;
    if !work.shells.focused || above || ui.is_typing() {
        return;
    }
    let strokes: Vec<_> = {
        let typed = &mut ui.pointer.typed;
        let own = |typed: Typed| !matches!(typed, Typed::Function(_));
        let taken = typed.iter().copied().filter(|stroke| own(stroke.typed)).collect();
        typed.retain(|stroke| !own(stroke.typed));
        taken
    };
    let root = work.project.root.clone();
    for stroke in strokes {
        let Some(shell) = work.shells.own() else {
            return;
        };
        let modifiers = stroke.modifiers;
        let marks = shell.marked.is_some();
        let deed = match stroke.typed {
            Typed::Shortcut('c') if modifiers.control && (modifiers.shift || marks) => Some(Deed::Copy),
            Typed::Shortcut('v') if modifiers.control => Some(Deed::Paste),
            Typed::Shortcut('t') if modifiers.control && modifiers.shift => Some(Deed::Fresh),
            Typed::Shortcut('w') if modifiers.control && modifiers.shift => Some(Deed::Close),
            _ => None,
        };
        if deed.is_none() && shell.link.is_none() {
            if stroke.typed == Typed::Enter {
                shell.start(&root);
            }
            continue;
        }
        if let Some(deed) = deed {
            work.do_shell(deed, &mut ui.clipboard);
        } else {
            let bytes = keys::bytes(&stroke, shell.screen.keys_mode);
            shell.send(bytes);
            ui.scroll_to(("shell", shell.number), 0.0);
        }
        if let Some(shell) = work.shells.own() {
            shell.marked = None;
        }
    }
}

fn color(ink: Ink, usual: Color) -> Color {
    match ink {
        Ink::Usual => usual,
        Ink::Exact([red, green, blue]) => [red, green, blue, 255],
        Ink::Index(15) if usual == Theme::text() => usual,
        Ink::Index(index @ 0..=15) => INKS[usize::from(index)],
        Ink::Index(index @ 16..=231) => {
            let index = index - 16;
            let side = |step: u8| if step == 0 { 0 } else { 55 + step * 40 };
            [side(index / 36), side(index / 6 % 6), side(index % 6), 255]
        }
        Ink::Index(index) => {
            let grey = 8 + (index - 232) * 10;
            [grey, grey, grey, 255]
        }
    }
}

fn inks(cell: &Cell) -> [Color; 2] {
    let mut ink = color(cell.ink, Theme::text());
    let mut ground = color(cell.ground, Theme::ground());
    if cell.style & TURNED != 0 {
        std::mem::swap(&mut ink, &mut ground);
    }
    if cell.style & FAINT != 0 {
        ink = mix(ink, ground, 0.45);
    }
    if cell.style & BOLD != 0 {
        ink = mix(ink, Theme::text(), 0.25);
    }
    [ink, ground]
}

fn draw_line(ui: &mut Ui, line: &[Cell], [x, y]: [f32; 2], cell: f32) {
    let mut from = 0;
    while from < line.len() {
        let same = |other: &Cell| {
            (other.ink, other.ground, other.style) == (line[from].ink, line[from].ground, line[from].style)
        };
        let count = line[from..].iter().take_while(|cell| same(cell)).count();
        let run = &line[from..from + count];
        let [ink, ground] = inks(&line[from]);
        let place = Rect::new(x + from as f32 * cell, y, count as f32 * cell, ROW);
        if ground != Theme::ground() {
            ui.draw.fill(place, 0.0, ground);
        }
        if line[from].style & UNDER != 0 {
            let under = Rect::new(place.x, place.bottom() - 2.0, place.w, 1.0);
            ui.draw.fill(under, 0.0, ink);
        }
        if run.iter().any(|cell| !matches!(cell.letter, ' ' | '\0')) {
            let letters = run.iter().map(|cell| cell.letter);
            let text: String = letters
                .map(|letter| if letter == '\0' { ' ' } else { letter })
                .collect();
            ui.draw.code(&text, [place.x, y + ROW - 4.5], SIZE, ink);
        }
        from += count;
    }
}

fn head(ui: &mut Ui, work: &mut Work, mut bar: Rect) -> Option<Deed> {
    let mut deed = None;
    for (icon, key, own) in [
        (Icon::Cross, "shell.close", Deed::Close),
        (Icon::Trash, "shell.clear", Deed::Clear),
        (Icon::Plus, "shell.new", Deed::Fresh),
    ] {
        if ui.icon_button(key, bar.take_right(28.0), icon, Tone::Quiet, work.t(key)) {
            deed = Some(own);
        }
        bar.take_right(4.0);
    }
    for (index, shell) in work.shells.all.iter().enumerate() {
        let title = format!("{} {}", work.t("drawer.shell"), shell.number);
        let wide = ui.draw.width(&title, Theme::SIZE) + 24.0;
        if wide > bar.w {
            break;
        }
        let tone = if index == work.shells.chosen {
            Tone::Main
        } else {
            Tone::Quiet
        };
        if ui.button(("shell-tab", index), bar.take_left(wide), &title, tone) {
            deed = Some(Deed::Pick(index));
        }
        bar.take_left(4.0);
    }
    deed
}

fn place_at(text: &str, column: usize, root: &Path) -> Option<(PathBuf, u32)> {
    if let Some((path, line)) = spot(text) {
        return Some((root.join(path), line));
    }
    let letters: Vec<char> = text.chars().collect();
    let part = |letter: &char| !letter.is_whitespace() && !matches!(letter, '"' | '\'' | '(' | ')');
    let start = letters
        .get(..column)?
        .iter()
        .rev()
        .take_while(|l| part(l))
        .count();
    let word: String = letters[column - start..].iter().take_while(|l| part(l)).collect();
    let mut pieces = word.split(':');
    let path = root.join(pieces.next()?);
    let line = pieces.next().and_then(|line| line.parse().ok()).unwrap_or(1);
    let known = path.extension().is_some() && path.is_file();
    known.then_some((path, line))
}

pub fn show(ui: &mut Ui, work: &mut Work, mut inner: Rect) {
    let whole = inner;
    let asked = head(ui, work, inner.take_top(26.0));
    inner.take_top(6.0);
    let cell = ui.draw.code_cell(SIZE).max(1.0);
    let text = inner.inset(8.0, 4.0);
    let size = [
        (((text.w - 6.0) / cell) as usize).max(2),
        ((text.h / ROW) as usize).max(1),
    ];
    work.shells.seen = Some(whole);
    if work.shells.count == 0 {
        let root = work.project.root.clone();
        work.shells.add(&root, size);
    }
    if let Some(deed) = asked {
        work.do_shell(deed, &mut ui.clipboard);
        work.shells.focused = true;
    }
    ui.draw.fill(inner, Theme::RADIUS, Theme::ground());
    let focused = work.shells.focused;
    if focused {
        let ink = with_alpha(Theme::accent(), 120);
        ui.draw.frame(inner, Theme::RADIUS, 1.0, ink);
    }
    let words = ["shell.empty", "act.copy", "act.paste", "shell.clear"].map(|key| work.t(key));
    let root = work.project.root.clone();
    let Some(shell) = work.shells.own() else {
        ui.draw.label(inner, words[0], Theme::SIZE, Theme::faint(), 0.5);
        return;
    };
    if shell.screen.size() != size {
        shell.screen.resize(size);
        if let Some(link) = &shell.link {
            link.resize(size);
        }
    }
    let held = ui.touch(id("shell"), inner);
    if held.over {
        ui.cursor = Cursor::Text;
    }
    if shell.screen.is_whole() && ui.over(inner) && ui.pointer.scroll != 0.0 {
        let key: &[u8] = if ui.pointer.scroll > 0.0 {
            b"\x1bOA"
        } else {
            b"\x1bOB"
        };
        shell.send(key.repeat(3));
    }
    let lines = if shell.screen.is_whole() {
        shell.screen.lines.len()
    } else {
        shell.screen.count()
    };
    let hidden = shell.screen.count() - lines;
    let view = Rect::new(text.x, text.y, text.w, size[1] as f32 * ROW);
    let offset = ui.scroll_from_end(("shell", shell.number), view, lines as f32 * ROW);
    let first = (offset / ROW).round() as usize;
    let cell_at = |at: [f32; 2]| {
        let column = ((at[0] - text.x) / cell).max(0.0) as usize;
        let line = ((at[1] - text.y) / ROW).max(0.0) as usize;
        let line = (hidden + first + line).min(shell.screen.count() - 1);
        [column.min(size[0] - 1), line]
    };
    let at = cell_at(ui.pointer.at);
    if held.started {
        (shell.from, shell.marked) = (at, None);
    }
    if held.down && ui.travelled() {
        shell.marked = Some([shell.from, at]);
    }
    let marked = shell.range();
    ui.draw.push_clip(inner);
    for row in 0..size[1] {
        let index = hidden + first + row;
        let Some(line) = shell.screen.line(index) else {
            break;
        };
        let place = [text.x, text.y + row as f32 * ROW];
        draw_line(ui, line, place, cell);
        if let Some([low, high]) = marked.filter(|[low, high]| (low[1]..=high[1]).contains(&index)) {
            let from = if index == low[1] { low[0] } else { 0 };
            let to = if index == high[1] { high[0] + 1 } else { size[0] };
            let wide = to.saturating_sub(from) as f32 * cell;
            let mark = Rect::new(place[0] + from as f32 * cell, place[1], wide, ROW);
            ui.draw.fill(mark, 0.0, with_alpha(Theme::accent(), 90));
        }
    }
    let [x, y] = shell.screen.at;
    let own = shell.screen.past.len() + y;
    if !shell.screen.hidden && shell.link.is_some() && own >= hidden + first {
        let row = (own - hidden - first) as f32;
        let place = Rect::new(
            text.x + x.min(size[0] - 1) as f32 * cell,
            text.y + row * ROW,
            cell,
            ROW,
        );
        if focused {
            ui.draw.fill(place, 1.0, with_alpha(Theme::accent(), 150));
        } else {
            ui.draw.frame(place, 1.0, 1.0, Theme::faint());
        }
    }
    ui.draw.pop_clip();
    let mut open = None;
    if held.clicked && !ui.travelled() && ui.pointer.modifiers.control {
        let line = shell.screen.words(at[1], 0, usize::MAX);
        open = place_at(&line, at[0].min(line.chars().count()), &root);
    }
    let paste = ui.over(inner) && ui.middle_pressed();
    let marks = shell.marked.is_some();
    if held.started || paste {
        ui.stop_typing();
        work.desk.focused = false;
        work.shells.focused = true;
    }
    if paste {
        work.do_shell(Deed::Paste, &mut ui.clipboard);
    }
    if ui.over(inner) && ui.right_clicked() {
        let mut rows = Vec::new();
        if marks {
            rows.push(item(words[1], "Ctrl+Shift+C", Act::Shell(Deed::Copy)));
        }
        rows.push(item(words[2], "Ctrl+Shift+V", Act::Shell(Deed::Paste)));
        rows.push(item(words[3], "Ctrl+L", Act::Shell(Deed::Clear)));
        work.menu = Some(Menu::new(ui.pointer.at, 240.0, vec![rows]));
    }
    match open {
        Some((file, line)) if file.extension().is_some_and(|end| end != "png" && end != "jpg") => {
            work.act(Act::OpenFile(file, line));
        }
        Some((file, _)) => work.tell(file.display().to_string(), Mood::Good),
        None => {}
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_real_shell_answers() {
        let mut shell = Shell::new(1, Path::new("/"), [60, 10]);
        shell.send(b"echo a$((40+2))b; pwd; exit\r".to_vec());
        let begun = Instant::now();
        while shell.link.is_some() && begun.elapsed() < Duration::from_secs(20) {
            shell.poll("over");
            std::thread::sleep(Duration::from_millis(5));
        }
        let lines: Vec<_> = (0..shell.screen.count())
            .map(|line| shell.screen.words(line, 0, usize::MAX))
            .collect();
        assert!(lines.iter().any(|line| line == "a42b"), "{lines:?}");
        assert!(lines.iter().any(|line| line == "/"), "{lines:?}");
        assert!(lines.iter().any(|line| line == "over"), "{lines:?}");
    }

    #[test]
    fn control_c_stops_a_program() {
        let mut shell = Shell::new(1, Path::new("/"), [60, 10]);
        shell.send(b"cat\r".to_vec());
        let begun = Instant::now();
        let mut last = begun;
        let mut keys = [&b"\x03"[..], &b"exit\r"[..]].into_iter().cycle();
        while shell.link.is_some() && begun.elapsed() < Duration::from_secs(20) {
            shell.poll("over");
            if last.elapsed() > Duration::from_secs(1) {
                last = Instant::now();
                shell.send(keys.next().unwrap().to_vec());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let lines: Vec<_> = (0..shell.screen.count())
            .map(|line| shell.screen.words(line, 0, usize::MAX))
            .collect();
        let last = &lines[lines.len().saturating_sub(12)..];
        assert!(shell.link.is_none(), "{last:?}");
    }
}

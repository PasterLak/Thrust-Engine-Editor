use crate::checks::{Finding, Place};
use crate::work::{Act, Work};
use std::collections::VecDeque;
use thrust_ui::{Color, Cursor, Icon, Rect, Theme, Tone, Ui, id};

const ROW: f32 = 21.0;
const SIZE: f32 = 13.0;
const MOST: usize = 4000;
const LONGEST: usize = 2000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Voice {
    Game,
    Build,
    Editor,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Filter {
    #[default]
    All,
    Bad,
    Checks,
    Only(Voice),
}

#[derive(PartialEq, Debug)]
pub struct Line {
    pub voice: Voice,
    pub bad: bool,
    pub text: String,
    pub count: u32,
    pub at: f64,
}

#[derive(Default)]
pub struct Terminal {
    pub lines: VecDeque<Line>,
    pub filter: Filter,
    pub wanted: String,
    pub unfolded: Option<Finding>,
}

fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '\u{1b}' => {
                if letters.next_if_eq(&'[').is_some() {
                    for code in letters.by_ref() {
                        if code.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
            }
            '\t' => out.push_str("    "),
            _ if letter.is_control() => {}
            _ => out.push(letter),
        }
        if out.len() > LONGEST {
            out.push('…');
            break;
        }
    }
    out
}

impl Terminal {
    pub fn put(&mut self, voice: Voice, bad: bool, text: &str, count: u32, at: f64) {
        for text in text.lines() {
            let text = plain(text.trim_end());
            if text.trim().is_empty() {
                continue;
            }
            if let Some(last) = self.lines.back_mut()
                && (last.voice, last.bad, &last.text) == (voice, bad, &text)
            {
                last.count += count;
                last.at = at;
                continue;
            }
            self.lines.push_back(Line {
                voice,
                bad,
                text,
                count,
                at,
            });
            if self.lines.len() > MOST {
                self.lines.pop_front();
            }
        }
    }

    fn seen(&self) -> Vec<usize> {
        let wanted = self.wanted.to_lowercase();
        let fits = |line: &Line| {
            let own = match self.filter {
                Filter::All => true,
                Filter::Bad => line.bad,
                Filter::Checks => false,
                Filter::Only(voice) => line.voice == voice,
            };
            own && (wanted.is_empty() || line.text.to_lowercase().contains(&wanted))
        };
        let lines = self.lines.iter().enumerate();
        lines
            .filter(|(_, line)| fits(line))
            .map(|(index, _)| index)
            .collect()
    }
}

pub fn spot(text: &str) -> Option<(&str, u32)> {
    let ends = [
        ".cs:", ".rs:", ".lua:", ".thrust:", ".blocks:", ".glsl:", ".rules:", ".mind:",
    ];
    let ends = ends
        .iter()
        .filter_map(|end| Some(text.find(end)? + end.len() - 1));
    let end = ends.min()?;
    let usual = ["scripts/", "shaders/", "rules/", "checks/", "minds/"];
    let usual = usual.iter().filter_map(|folder| text[..end].find(folder));
    let after = |mark: &str| text[..end].rfind(mark).map(|at| at + mark.len());
    let bare = after(": ").max(after("  ")).unwrap_or(0);
    let start = usual.min().filter(|at| *at <= bare || text[..*at].ends_with(' '));
    let start = start.unwrap_or(bare);
    let (rest, end) = (&text[start..], end - start);
    if rest[..end].contains("://") {
        return None;
    }
    let line: String = rest[end + 1..].chars().take_while(char::is_ascii_digit).collect();
    Some((&rest[..end], line.parse().ok()?))
}

fn clock(at: f64) -> String {
    let whole = at.max(0.0) as u64;
    format!("{:02}:{:02}", whole / 60, whole % 60)
}

fn ink_of(voice: Voice) -> Color {
    match voice {
        Voice::Game => Theme::live(),
        Voice::Build => Theme::warn(),
        Voice::Editor => Theme::faint(),
    }
}

fn head(ui: &mut Ui, work: &mut Work, mut bar: Rect) {
    let voices = [Voice::Game, Voice::Build, Voice::Editor].map(Filter::Only);
    let own = [Filter::All, Filter::Bad, Filter::Checks];
    for filter in own.into_iter().chain(voices) {
        let key = match filter {
            Filter::All => "log.all",
            Filter::Bad => "log.bad",
            Filter::Checks => "log.checks",
            Filter::Only(Voice::Game) => "log.game",
            Filter::Only(Voice::Build) => "log.build",
            Filter::Only(Voice::Editor) => "log.editor",
        };
        let mut words = work.t(key).to_owned();
        if filter == Filter::Bad {
            let severe = work.problems.iter().filter(|problem| problem.severe).count();
            let severe = severe + work.checks.severe();
            let bad = severe + work.terminal.lines.iter().filter(|line| line.bad).count();
            if bad > 0 {
                words = format!("{words}  {bad}");
            }
        }
        if filter == Filter::Checks && !work.checks.found.is_empty() {
            words = format!("{words}  {}", work.checks.found.len());
        }
        let tone = if work.terminal.filter == filter {
            Tone::Main
        } else {
            Tone::Quiet
        };
        let wide = ui.draw.width(&words, Theme::SIZE) + 20.0;
        if ui.button(key, bar.take_left(wide), &words, tone) {
            work.terminal.filter = filter;
        }
        bar.take_left(3.0);
    }
    for (icon, key, act) in [
        (Icon::Trash, "log.clear", Act::ClearLog),
        (Icon::Copy, "log.copy", Act::CopyLog),
    ] {
        if ui.icon_button(key, bar.take_right(26.0), icon, Tone::Quiet, work.t(key)) {
            work.act(act);
        }
    }
    bar.take_right(6.0);
    let field = bar.take_right(bar.w.min(220.0));
    let hint = work.t("log.find");
    if ui.typed_in("log-find").is_some() {
        ui.live_field("log-find", field, hint);
        ui.typed_in("log-find")
            .unwrap_or_default()
            .clone_into(&mut work.terminal.wanted);
        if ui.take(thrust_ui::Typed::Escape) || (ui.pressed() && !field.contains(ui.pointer.at)) {
            ui.stop_typing();
        }
    } else {
        ui.text_field("log-find", field, &work.terminal.wanted, hint);
    }
}

fn finding(ui: &mut Ui, work: &mut Work, index: usize, mut place: Rect) -> Option<Act> {
    let own = work.checks.found.get(index)?.clone();
    let whole = place;
    let held = ui.touch(id(("finding", index)), place);
    if held.over {
        ui.draw.fill(place, 3.0, Theme::raised());
    }
    let ink = if own.severe { Theme::bad() } else { Theme::warn() };
    ui.draw.dot([place.x + 7.0, place.center()[1]], 4.0, ink);
    place.take_left(16.0);
    if let Some((file, line)) = &own.rule {
        let short = file.rsplit('/').next().unwrap_or_default();
        let tail = format!("{short}:{line}");
        let wide = ui.draw.width(&tail, Theme::SMALL) + 12.0;
        let tail_place = place.take_right(wide);
        ui.draw
            .label(tail_place, &tail, Theme::SMALL, Theme::accent(), 1.0);
        let linked = held.over && tail_place.contains(ui.pointer.at);
        if linked {
            ui.cursor = Cursor::Hand;
        }
        if held.clicked && linked {
            return Some(Act::OpenFile(work.project.root.join(file), *line));
        }
    }
    let text = own.line(work.language);
    ui.draw.label(place, &text, SIZE, Theme::text(), 0.0);
    if ui.draw.width(&text, SIZE) > place.w {
        ui.tooltip(held, whole, &text);
    }
    if !held.clicked {
        return None;
    }
    let shown = (own.place != Place::Nowhere).then(|| Act::Show(own.place.clone()));
    let same = work.terminal.unfolded.as_ref() == Some(&own);
    work.terminal.unfolded = (!same).then_some(own);
    shown
}

fn reason(ui: &mut Ui, text: &str, mut place: Rect) {
    let deep = text.len() - text.trim_start().len();
    place.take_left(32.0 + deep as f32 * 8.0);
    ui.draw
        .label(place, text.trim_start(), Theme::SMALL, Theme::soft(), 0.0);
}

#[derive(Clone, Copy)]
enum Row {
    Told(usize),
    Found(usize),
    Why(usize, usize),
}

fn row(ui: &mut Ui, work: &Work, index: usize, mut place: Rect) -> Option<Act> {
    let whole = place;
    let held = ui.touch(id(("log-line", index)), place);
    if held.over {
        ui.draw.fill(place, 3.0, Theme::raised());
    }
    let (ink, words, tail, target, text) = if index < work.problems.len() {
        let problem = &work.problems[index];
        let ink = if problem.severe {
            Theme::bad()
        } else {
            Theme::warn()
        };
        let name = problem.file.as_ref().and_then(|file| file.file_name());
        let tail = name.map_or_else(String::new, |name| {
            format!("{}:{}", name.to_string_lossy(), problem.line)
        });
        let text = if problem.detail.is_empty() {
            problem.text.clone()
        } else {
            format!("{}: {}", problem.text, problem.detail)
        };
        let target = problem.file.clone().map(|file| (file, problem.line));
        ui.draw.dot([place.x + 7.0, place.center()[1]], 4.0, ink);
        (ink, Theme::text(), tail, target, text)
    } else {
        let line = work.terminal.lines.get(index - work.problems.len())?;
        let ink = if line.bad {
            Theme::bad()
        } else {
            ink_of(line.voice)
        };
        let words = if line.bad { Theme::bad() } else { Theme::text() };
        let bar = Rect::new(place.x + 5.0, place.y + 4.0, 3.0, place.h - 8.0);
        ui.draw.fill(bar, 1.5, ink);
        let tail = if line.count > 1 {
            format!("×{}   {}", line.count, clock(line.at))
        } else {
            clock(line.at)
        };
        let target = spot(&line.text).map(|(path, line)| (work.project.root.join(path), line));
        (ink, words, tail, target, line.text.clone())
    };
    place.take_left(16.0);
    let wide = ui.draw.width(&tail, Theme::SMALL) + 12.0;
    let tail_ink = if target.is_some() {
        Theme::accent()
    } else {
        Theme::faint()
    };
    ui.draw
        .label(place.take_right(wide), &tail, Theme::SMALL, tail_ink, 1.0);
    let _ = ink;
    ui.draw.label(place, &text, SIZE, words, 0.0);
    if ui.draw.width(&text, SIZE) > place.w {
        ui.tooltip(held, whole, &text);
    }
    if held.clicked {
        return Some(match target {
            Some((file, line)) => Act::OpenFile(file, line),
            None => Act::CopyText(text),
        });
    }
    None
}

fn found_rows(work: &Work, wanted: &str) -> Vec<Row> {
    let (all, only_severe) = match work.terminal.filter {
        Filter::Checks => (true, false),
        Filter::All | Filter::Bad => (true, true),
        Filter::Only(_) => (false, true),
    };
    let mut rows = Vec::new();
    let found = work.checks.found.iter().enumerate();
    for (index, own) in found.filter(|(_, own)| all && (own.severe || !only_severe)) {
        if !own.line(work.language).to_lowercase().contains(wanted) {
            continue;
        }
        rows.push(Row::Found(index));
        if work.terminal.unfolded.as_ref() == Some(own) {
            rows.extend((0..own.why.lines().count()).map(|line| Row::Why(index, line)));
        }
    }
    rows
}

pub fn show(ui: &mut Ui, work: &mut Work, mut inner: Rect) {
    head(ui, work, inner.take_top(26.0));
    inner.take_top(6.0);
    let problems = match work.terminal.filter {
        Filter::All | Filter::Bad | Filter::Only(Voice::Build) => work.problems.len(),
        Filter::Checks | Filter::Only(_) => 0,
    };
    let wanted = work.terminal.wanted.to_lowercase();
    let fits = |index: &usize| {
        let problem = &work.problems[*index];
        wanted.is_empty() || problem.text.to_lowercase().contains(&wanted)
    };
    let known = work.problems.len();
    let mut rows: Vec<_> = work
        .terminal
        .seen()
        .into_iter()
        .map(|line| Row::Told(known + line))
        .collect();
    rows.extend(found_rows(work, &wanted));
    rows.extend((0..problems).filter(fits).map(Row::Told));
    if rows.is_empty() {
        let key = if work.terminal.filter == Filter::Checks {
            "log.clean"
        } else {
            "log.empty"
        };
        let words = work.t(key);
        ui.draw
            .label(inner.take_top(ROW), words, Theme::SIZE, Theme::faint(), 0.0);
        return;
    }
    let tall = rows.len() as f32 * ROW;
    let offset = if work.terminal.filter == Filter::Checks {
        ui.scroll("log-checks", inner, tall)
    } else {
        ui.scroll_from_end("log", inner, tall)
    };
    ui.draw.push_clip(inner);
    let first = (offset / ROW) as usize;
    let count = (inner.h / ROW) as usize + 2;
    let mut asked = None;
    for (line, index) in rows.iter().enumerate().skip(first).take(count) {
        let y = inner.y + line as f32 * ROW - offset;
        let place = Rect::new(inner.x, y, inner.w - 8.0, ROW);
        let own = match *index {
            Row::Told(index) => row(ui, work, index, place),
            Row::Found(index) => finding(ui, work, index, place),
            Row::Why(index, line) => {
                let own = work.checks.found.get(index);
                let text = own.and_then(|own| own.why.lines().nth(line));
                reason(ui, text.unwrap_or_default(), place);
                None
            }
        };
        asked = own.or(asked);
    }
    ui.draw.pop_clip();
    if let Some(act) = asked {
        work.act(act);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_leads_to_its_script() {
        let text = "script.error  a::b: scripts/Bad One.cs:12: IndexOutOfRangeException: x";
        assert_eq!(spot(text), Some(("scripts/Bad One.cs", 12)));
        assert_eq!(spot("x: scripts/a.lua:3: b"), Some(("scripts/a.lua", 3)));
        assert_eq!(spot("scripts/a.thrust:4: b"), Some(("scripts/a.thrust", 4)));
        assert_eq!(spot("rules/a.rules:2: b"), Some(("rules/a.rules", 2)));
        assert_eq!(spot("shaders/a.glsl:7: b"), Some(("shaders/a.glsl", 7)));
        assert_eq!(spot("build  Live 2.2 s"), None);
    }

    #[test]
    fn lines_are_split_cleaned_and_counted() {
        let mut terminal = Terminal::default();
        let text = "\u{1b}[31mred\u{1b}[0m\n\n\tin\n";
        terminal.put(Voice::Game, false, text, 1, 0.0);
        let lines = |terminal: &Terminal| -> Vec<_> {
            let lines = terminal.lines.iter();
            lines.map(|line| (line.text.clone(), line.count)).collect()
        };
        assert_eq!(lines(&terminal), [("red".into(), 1), ("    in".into(), 1)]);
        terminal.put(Voice::Game, false, "    in", 4, 1.0);
        assert_eq!(terminal.lines.back().map(|line| line.count), Some(5));
        terminal.put(Voice::Build, true, "    in", 1, 1.0);
        assert_eq!(terminal.lines.len(), 3);
        terminal.filter = Filter::Bad;
        assert_eq!(terminal.seen(), [2]);
        for step in 0..MOST + 10 {
            terminal.put(Voice::Game, false, &step.to_string(), 1, 0.0);
        }
        assert_eq!(terminal.lines.len(), MOST);
    }
}

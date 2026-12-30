use crate::desk::disk::Pick;
use crate::journal::Kept;
use crate::words::{Language, find};
use crate::work::{Act, Work};
use std::path::{Path, PathBuf};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui};

const WIDE: f32 = 500.0;
const LINE: f32 = 20.0;

#[derive(Clone, PartialEq, Debug)]
pub enum Answer {
    Mine,
    Theirs,
    Both,
    Leave,
    Restart,
    Wait,
    Trust,
    Look,
    Page(Pick, PathBuf),
    Recover(bool),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Matter {
    Clash,
    Page,
    Journal,
    Unsaved,
    Hung,
    Trust,
    Version,
}

pub struct Question {
    pub matter: Matter,
    pub title: String,
    pub text: String,
    pub answers: Vec<(String, Option<Act>)>,
    pub forced: bool,
}

impl Question {
    pub fn of_page(language: Language, path: &Path) -> Self {
        let t = |key: &'static str| find(language, key).unwrap_or(key).to_owned();
        let answer = |key, pick| {
            let act = Act::Answer(Answer::Page(pick, path.to_owned()));
            (t(key), Some(act))
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        Self {
            matter: Matter::Page,
            title: format!("{name}: {}", t("clash.code.title")),
            text: t("clash.code.text"),
            answers: vec![
                answer("clash.both", Pick::Both),
                answer("clash.theirs", Pick::Theirs),
                answer("clash.mine", Pick::Mine),
            ],
            forced: true,
        }
    }

    pub fn of_journal(language: Language, kept: &Kept) -> Self {
        let t = |key: &'static str| find(language, key).unwrap_or(key).to_owned();
        Self {
            matter: Matter::Journal,
            title: t("journal.title"),
            text: kept.describe(language),
            answers: vec![
                (t("journal.restore"), Some(Act::Answer(Answer::Recover(true)))),
                (t("journal.drop"), Some(Act::Answer(Answer::Recover(false)))),
            ],
            forced: true,
        }
    }

    pub fn of_closing(language: Language, [title, text]: [&'static str; 2]) -> Self {
        let t = |key: &'static str| find(language, key).unwrap_or(key).to_owned();
        Self {
            matter: Matter::Unsaved,
            title: t(title),
            text: t(text),
            answers: vec![
                (t("unsaved.again"), Some(Act::Close)),
                (t("unsaved.leave"), Some(Act::Answer(Answer::Leave))),
                (t("unsaved.stay"), None),
            ],
            forced: false,
        }
    }
}

fn lines(ui: &mut Ui, text: &str, room: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.split('\n') {
        let mut line = String::new();
        for word in part.split(' ') {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && ui.draw.width(&longer, Theme::SIZE) > room {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = longer;
            }
        }
        lines.push(line);
    }
    lines
}

pub fn show(ui: &mut Ui, work: &mut Work) {
    if let Some(act) = ask(ui, &mut work.question) {
        work.act(act);
    }
}

pub fn ask(ui: &mut Ui, asked: &mut Option<Question>) -> Option<Act> {
    let question = asked.take()?;
    let wide = WIDE.min(ui.screen.w - 30.0);
    let words = lines(ui, &question.text, wide - 48.0);
    let rows = question.answers.len() as f32;
    let high = 96.0 + words.len() as f32 * LINE + rows * 42.0;
    let place = ui.screen.middle(wide, high.min(ui.screen.h - 30.0));
    ui.open_modal(place);
    ui.draw.fill(ui.screen, 0.0, [0, 0, 0, 120]);
    ui.draw.shadow(place, 12.0, 24.0);
    ui.draw.fill(place, 12.0, Theme::panel());
    ui.draw.frame(place, 12.0, 1.0, Theme::edge());
    let mut rest = place.inset(24.0, 20.0);
    let mut head = rest.take_top(28.0);
    let mark = head.take_left(26.0);
    ui.icon(Icon::Warning, mark.center(), 17.0, Theme::warn());
    head.take_left(6.0);
    ui.draw.label(head, &question.title, 17.0, Theme::text(), 0.0);
    rest.take_top(8.0);
    for line in &words {
        ui.draw
            .label(rest.take_top(LINE), line, Theme::SIZE, Theme::soft(), 0.0);
    }
    rest.take_top(12.0);
    let mut chosen = None;
    for (index, (name, act)) in question.answers.iter().enumerate() {
        let tone = if index == 0 { Tone::Main } else { Tone::Plain };
        let row: Rect = rest.take_top(34.0);
        rest.take_top(8.0);
        if ui.button(("answer", index), row, name, tone) {
            chosen = Some(act.clone());
        }
    }
    if !question.forced && ui.take(thrust_ui::Typed::Escape) {
        chosen = Some(None);
    }
    ui.close_modal();
    if chosen.is_none() {
        *asked = Some(question);
    }
    chosen.flatten()
}

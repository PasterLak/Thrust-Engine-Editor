use super::Desk;
use super::ink::Ink;
use super::view::{Paper, color};
use thrust_ui::{Icon, Rect, Theme, Ui, with_alpha};

pub const SHOWN: usize = 10;
const LINES: usize = 14;
const LETTERS: usize = 92;

pub(super) fn sheet(ui: &mut Ui, place: Rect) {
    ui.draw.push_clip(ui.screen);
    ui.draw.shadow(place, 6.0, 12.0);
    ui.draw.fill(place, 6.0, Theme::raised());
    ui.draw.frame(place, 6.0, 1.0, Theme::edge());
}

fn sign(kind: u64, text: &str) -> (Icon, Ink) {
    match kind {
        0 if text.starts_with(char::is_uppercase) => (Icon::Box, Ink::Kind),
        7 | 8 | 13 | 22 | 25 => (Icon::Box, Ink::Kind),
        5 | 6 | 10 => (Icon::Tag, Ink::Plain),
        14 => (Icon::Key, Ink::Key),
        12 | 20 | 21 => (Icon::Tag, Ink::Number),
        _ => (Icon::Tag, Ink::Call),
    }
}

fn cut(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let short: String = text.chars().take(most.saturating_sub(1)).collect();
    format!("{short}…")
}

pub fn wrap(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            if lines.last().is_some_and(|last| !last.is_empty()) {
                lines.push(String::new());
            }
            continue;
        }
        let depth: String = line.chars().take_while(|letter| *letter == ' ').collect();
        let mut row = depth.clone();
        for word in line.split_whitespace() {
            if row.chars().count() + word.chars().count() > LETTERS && row.trim() != "" {
                lines.push(std::mem::replace(&mut row, format!("{depth}  ")));
            }
            row.push_str(word);
            row.push(' ');
        }
        lines.push(cut(row.trim_end(), LETTERS));
    }
    if lines.len() > LINES {
        lines.truncate(LINES - 1);
        lines.push("…".into());
    }
    lines
}

pub fn offers(ui: &mut Ui, desk: &mut Desk, paper: &Paper) {
    let (Some(offer), Some(page)) = (&mut desk.offer, desk.pages.get(desk.shown)) else {
        return;
    };
    let count = offer.words.len().min(SHOWN);
    let last = offer.chosen.saturating_sub(count - 1);
    offer.first = offer.first.clamp(last, offer.chosen.max(last));
    let text = &page.text;
    let line = text.line_of(text.caret);
    let left = paper.x(text.column(
        offer
            .range
            .map_or_else(|| text.word_at(text.caret)[0], |[from, _]| from),
    )) - 8.0;
    let longest = |letters: &dyn Fn(&super::think::Word) -> usize| offer.words.iter().map(letters).max();
    let long = longest(&|word| word.text.chars().count()).unwrap_or(0);
    let about = longest(&|word| word.detail.chars().count().min(48)).unwrap_or(0);
    let gap = if about > 0 { 24.0 } else { 0.0 };
    let wide = (long + about) as f32 * paper.cell + 44.0 + gap;
    let high = count as f32 * paper.row + 8.0;
    let below = paper.y(line + 1, page.scroll) + 3.0;
    let top = if below + high > ui.screen.h {
        below - high - paper.row - 6.0
    } else {
        below
    };
    let place = Rect::new(left.min(ui.screen.w - wide - 6.0).max(6.0), top, wide, high);
    offer.place = Some(place);
    let was = ui.draw.lift(true);
    sheet(ui, place);
    let mut rest = place.inset(4.0, 4.0);
    for (index, word) in offer.words.iter().enumerate().skip(offer.first).take(count) {
        let row = rest.take_top(paper.row);
        if index == offer.chosen {
            let strength = if offer.sure { 70 } else { 26 };
            ui.draw.fill(row, 4.0, with_alpha(Theme::accent(), strength));
        }
        let (icon, ink) = sign(word.kind, &word.text);
        ui.icon(icon, [row.x + 12.0, row.center()[1]], 11.0, color(ink));
        let baseline = row.center()[1] + paper.size * 0.34;
        ui.draw
            .code(&word.text, [row.x + 26.0, baseline], paper.size, Theme::text());
        for (place, letter) in word.text.chars().enumerate() {
            if word.marks.contains(&place) {
                let left = row.x + 26.0 + place as f32 * paper.cell;
                let mut own = [0; 4];
                let letter = letter.encode_utf8(&mut own);
                ui.draw
                    .code(letter, [left, baseline], paper.size, Theme::accent());
            }
        }
        let detail = cut(&word.detail, 48);
        let left = row.right() - 8.0 - detail.chars().count() as f32 * paper.cell;
        ui.draw
            .code(&detail, [left, baseline], paper.size, Theme::faint());
    }
    if offer.words.len() > count {
        let share = place.h - 8.0;
        let all = offer.words.len() as f32;
        let bar = Rect::new(
            place.right() - 4.0,
            place.y + 4.0 + share * offer.first as f32 / all,
            2.0,
            share * count as f32 / all,
        );
        ui.draw.fill(bar, 1.0, Theme::soft());
    }
    ui.draw.pop_clip();
    ui.draw.lift(was);
}

pub fn call(ui: &mut Ui, desk: &Desk, paper: &Paper) {
    let (Some(call), Some(page)) = (&desk.thought.call, desk.pages.get(desk.shown)) else {
        return;
    };
    let line = page.text.line_of(page.text.caret);
    let most = ((ui.screen.w - 40.0) / paper.cell).max(10.0) as usize;
    let label = cut(&call.label, most);
    let wide = label.chars().count() as f32 * paper.cell + 20.0;
    let left = paper.x(page.text.column(page.text.caret)) - 20.0;
    let y = paper.y(line, page.scroll) - paper.row - 10.0;
    let place = Rect::new(
        left.min(ui.screen.w - wide - 6.0).max(6.0),
        y,
        wide,
        paper.row + 6.0,
    );
    let was = ui.draw.lift(true);
    sheet(ui, place);
    let at = [place.x + 10.0, place.center()[1] + paper.size * 0.34];
    ui.draw.code(&label, at, paper.size, Theme::soft());
    if let Some([from, to]) = call.part
        && let Some(part) = label.get(from..to)
    {
        let x = at[0] + label[..from].chars().count() as f32 * paper.cell;
        ui.draw.code(part, [x, at[1]], paper.size, Theme::accent());
    }
    ui.draw.pop_clip();
    ui.draw.lift(was);
}

pub fn about(ui: &mut Ui, desk: &Desk, paper: &Paper) {
    let (Some(aim), Some(page)) = (&desk.thought.aim, desk.pages.get(desk.shown)) else {
        return;
    };
    if aim.about.is_empty() {
        return;
    }
    let lines = wrap(&aim.about);
    let long = lines.iter().map(|line| line.chars().count()).max().unwrap_or(0);
    let (row, size) = (paper.row - 2.0, paper.size - 1.0);
    let cell = ui.draw.code_cell(size);
    let (wide, high) = (long as f32 * cell + 24.0, lines.len() as f32 * row + 14.0);
    let line = page.text.line_of(aim.range[0]);
    let below = paper.y(line + 1, page.scroll) + 4.0;
    let top = if below + high > ui.screen.h {
        (below - high - paper.row - 8.0).max(4.0)
    } else {
        below
    };
    let left = paper.x(page.text.column(aim.range[0])) - 12.0;
    let place = Rect::new(left.min(ui.screen.w - wide - 6.0).max(6.0), top, wide, high);
    let was = ui.draw.lift(true);
    sheet(ui, place);
    for (index, line) in lines.iter().enumerate() {
        let ink = if index == 0 { Theme::soft() } else { Theme::text() };
        let y = place.y + 7.0 + (index as f32 + 0.5) * row + size * 0.34;
        ui.draw.code(line, [place.x + 12.0, y], size, ink);
    }
    ui.draw.pop_clip();
    ui.draw.lift(was);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_words_about_a_thing_become_a_few_lines() {
        let lines = wrap(&format!("a::B\n\n\n\nfn c()\n{}", "word ".repeat(400)));
        assert_eq!(
            (lines[0].as_str(), lines[1].as_str(), lines[2].as_str()),
            ("a::B", "", "fn c()")
        );
        assert_eq!(lines.len(), LINES);
        assert!(lines.iter().all(|line| line.chars().count() <= LETTERS));
    }
}

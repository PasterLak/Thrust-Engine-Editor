const MOST_STEPS: usize = 200;
const PAUSE: f64 = 0.8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Left,
    Right,
    Up(usize),
    Down(usize),
    WordLeft,
    WordRight,
    Home,
    End,
    Top,
    Bottom,
}

#[derive(Clone)]
struct Kept {
    text: String,
    caret: usize,
    mark: usize,
}

pub struct Text {
    pub text: String,
    pub caret: usize,
    pub mark: usize,
    pub edition: u64,
    starts: Vec<usize>,
    undo: Vec<Kept>,
    redo: Vec<Kept>,
    last: (char, f64),
    goal: Option<usize>,
}

pub fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

impl Text {
    pub fn new(text: String) -> Self {
        let mut own = Self {
            text,
            caret: 0,
            mark: 0,
            edition: 0,
            starts: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            last: (' ', 0.0),
            goal: None,
        };
        own.measure();
        own
    }

    fn measure(&mut self) {
        self.starts.clear();
        self.starts.push(0);
        let breaks = self.text.match_indices('\n').map(|(index, _)| index + 1);
        self.starts.extend(breaks);
        self.edition += 1;
        self.goal = None;
    }

    pub fn lines(&self) -> usize {
        self.starts.len()
    }

    pub fn start(&self, line: usize) -> usize {
        self.starts.get(line).copied().unwrap_or(self.text.len())
    }

    pub fn line(&self, line: usize) -> &str {
        let end = self.starts.get(line + 1).map_or(self.text.len(), |next| next - 1);
        &self.text[self.start(line)..end]
    }

    pub fn line_of(&self, place: usize) -> usize {
        self.starts
            .partition_point(|start| *start <= place)
            .saturating_sub(1)
    }

    pub fn column(&self, place: usize) -> usize {
        self.text[self.start(self.line_of(place))..place].chars().count()
    }

    pub fn at(&self, line: usize, column: usize) -> usize {
        let line = line.min(self.lines() - 1);
        let own = self.line(line);
        let inside = own
            .char_indices()
            .nth(column)
            .map_or(own.len(), |(index, _)| index);
        self.start(line) + inside
    }

    pub fn range(&self) -> [usize; 2] {
        [self.caret.min(self.mark), self.caret.max(self.mark)]
    }

    pub fn chosen(&self) -> &str {
        let [from, to] = self.range();
        &self.text[from..to]
    }

    fn keep(&mut self, kind: char, now: f64) {
        let same = kind != ' ' && self.last.0 == kind && now - self.last.1 < PAUSE;
        self.last = (kind, now);
        self.redo.clear();
        if same {
            return;
        }
        self.undo.push(self.kept());
        if self.undo.len() > MOST_STEPS {
            self.undo.remove(0);
        }
    }

    fn kept(&self) -> Kept {
        Kept {
            text: self.text.clone(),
            caret: self.caret,
            mark: self.mark,
        }
    }

    fn swap(&mut self, [from, to]: [usize; 2], text: &str) {
        self.text.replace_range(from..to, text);
        self.caret = from + text.len();
        self.mark = self.caret;
        self.measure();
    }

    pub fn put(&mut self, text: &str, now: f64) {
        let single = text.chars().count() == 1 && self.caret == self.mark;
        let kind = match text.chars().next() {
            Some(letter) if single && letter != '\n' => 'a',
            _ => ' ',
        };
        self.keep(kind, now);
        self.swap(self.range(), text);
        if text == " " {
            self.last.0 = ' ';
        }
    }

    pub fn type_letter(&mut self, letter: char, now: f64) {
        let next = self.text[self.caret..].chars().next();
        let empty = self.caret == self.mark;
        if empty && next == Some(letter) && ")]}\"".contains(letter) {
            self.caret += letter.len_utf8();
            self.mark = self.caret;
            return;
        }
        let close = match letter {
            '(' => ")",
            '[' => "]",
            '{' => "}",
            '"' => "\"",
            _ => "",
        };
        let fits = next.is_none_or(|next| next.is_whitespace() || ")]},;".contains(next));
        if close.is_empty() || !(fits || !empty) {
            self.put(letter.encode_utf8(&mut [0; 4]), now);
            return;
        }
        let inside = self.chosen().to_owned();
        self.put(&format!("{letter}{inside}{close}"), now);
        self.caret -= close.len();
        self.mark = self.caret - inside.len();
    }

    pub fn enter(&mut self, now: f64) {
        let [from, to] = self.range();
        let own = &self.text[self.start(self.line_of(from))..from];
        let mut indent: String = own.chars().take_while(|letter| *letter == ' ').collect();
        let line = own.trim();
        let begins = |word: &str| {
            line.strip_suffix(word)
                .is_some_and(|rest| rest.is_empty() || rest.ends_with(' '))
        };
        let lua = line.contains("function") && !line.contains(';') && line.ends_with(')')
            || ["then", "do", "else", "repeat"].into_iter().any(begins);
        let opened = lua || line.ends_with(['{', '(', '[']);
        let closed = self.text[to..].starts_with(['}', ')', ']']);
        let outer = indent.clone();
        if opened {
            indent.push_str("    ");
        }
        if opened && closed {
            self.put(&format!("\n{indent}\n{outer}"), now);
            self.caret -= outer.len() + 1;
            self.mark = self.caret;
        } else {
            self.put(&format!("\n{indent}"), now);
        }
    }

    pub fn erase(&mut self, way: Way, now: f64) {
        if self.caret == self.mark {
            let from = self.caret;
            let before = self.text[..from].chars().next_back();
            let after = self.text[from..].chars().next();
            let pair = matches!(
                (before, after),
                (Some('('), Some(')'))
                    | (Some('['), Some(']'))
                    | (Some('{'), Some('}'))
                    | (Some('"'), Some('"'))
            );
            let own = &self.text[self.start(self.line_of(from))..from];
            let indent = own.len() >= 4 && own.bytes().all(|letter| letter == b' ');
            if way == Way::Left && indent {
                self.mark = from - ((own.len() - 1) % 4 + 1);
            } else {
                self.mark = self.toward(way);
                if way == Way::Left && pair {
                    self.caret += 1;
                }
            }
        }
        if self.caret != self.mark {
            self.keep(if way == Way::Left { 'b' } else { ' ' }, now);
            self.swap(self.range(), "");
        }
    }

    fn toward(&self, way: Way) -> usize {
        let (before, after) = (&self.text[..self.caret], &self.text[self.caret..]);
        let line = self.line_of(self.caret);
        match way {
            Way::Left => before.char_indices().next_back().map_or(0, |(index, _)| index),
            Way::Right => after
                .chars()
                .next()
                .map_or(self.caret, |next| self.caret + next.len_utf8()),
            Way::WordLeft => {
                let rest = before.trim_end_matches(|letter| !is_word(letter));
                rest.trim_end_matches(is_word).len()
            }
            Way::WordRight => {
                let rest = after.trim_start_matches(is_word);
                self.text.len() - rest.trim_start_matches(|letter| !is_word(letter)).len()
            }
            Way::Home => {
                let own = self.line(line);
                let first = self.start(line) + own.len() - own.trim_start().len();
                if self.caret == first {
                    self.start(line)
                } else {
                    first
                }
            }
            Way::End => self.start(line) + self.line(line).len(),
            Way::Top => 0,
            Way::Bottom => self.text.len(),
            Way::Up(count) if line < count => 0,
            Way::Down(count) if line + count >= self.lines() => self.text.len(),
            Way::Up(count) | Way::Down(count) => {
                let next = if matches!(way, Way::Up(_)) {
                    line - count
                } else {
                    line + count
                };
                self.at(next, self.goal.unwrap_or_else(|| self.column(self.caret)))
            }
        }
    }

    pub fn go(&mut self, way: Way, select: bool) {
        let goal = matches!(way, Way::Up(_) | Way::Down(_))
            .then(|| self.goal.unwrap_or_else(|| self.column(self.caret)));
        let [from, to] = self.range();
        self.caret = match way {
            Way::Left if !select && from != to => from,
            Way::Right if !select && from != to => to,
            _ => self.toward(way),
        };
        if !select {
            self.mark = self.caret;
        }
        self.goal = goal;
        self.last.0 = ' ';
    }

    pub fn place(&mut self, place: usize, select: bool) {
        self.caret = place.min(self.text.len());
        if !select {
            self.mark = self.caret;
        }
        self.goal = None;
        self.last.0 = ' ';
    }

    pub fn word_at(&self, place: usize) -> [usize; 2] {
        let before = self.text[..place].trim_end_matches(is_word).len();
        let after = self.text.len() - self.text[place..].trim_start_matches(is_word).len();
        [before, after]
    }

    pub fn choose(&mut self, [from, to]: [usize; 2]) {
        (self.mark, self.caret) = (from, to);
        self.last.0 = ' ';
    }

    fn chosen_lines(&self) -> [usize; 2] {
        let [from, to] = self.range();
        let last = self.line_of(to);
        let first = self.line_of(from);
        let ends_early = last > first && to == self.start(last);
        [first, last - usize::from(ends_early)]
    }

    fn change_lines(&mut self, now: f64, change: impl Fn(&str) -> String) {
        let [first, last] = self.chosen_lines();
        let lines: Vec<_> = (first..=last).map(|line| change(self.line(line))).collect();
        let from = self.start(first);
        let to = self.start(last) + self.line(last).len();
        let (single, column) = (self.caret == self.mark, self.caret - from);
        let grown = lines[0].len() as isize - self.line(first).len() as isize;
        self.keep(' ', now);
        self.swap([from, to], &lines.join("\n"));
        if single {
            self.caret = (from + column)
                .saturating_add_signed(grown)
                .clamp(from, self.caret);
            self.mark = self.caret;
        } else {
            self.mark = from;
        }
    }

    pub fn indent(&mut self, back: bool, now: f64) {
        if self.caret == self.mark && !back {
            let gap = 4 - self.column(self.caret) % 4;
            self.put(&" ".repeat(gap), now);
            return;
        }
        self.change_lines(now, |line| {
            if back {
                let gap = line.bytes().take(4).take_while(|letter| *letter == b' ').count();
                line[gap..].to_owned()
            } else if line.is_empty() {
                String::new()
            } else {
                format!("    {line}")
            }
        });
    }

    pub fn comment(&mut self, now: f64, note: &str) {
        let [first, last] = self.chosen_lines();
        let all = (first..=last).all(|line| {
            let own = self.line(line).trim_start();
            own.is_empty() || own.starts_with(note)
        });
        self.change_lines(now, |line| {
            let own = line.trim_start();
            let gap = &line[..line.len() - own.len()];
            if own.is_empty() {
                line.to_owned()
            } else if all {
                let bare = own.trim_start_matches(note);
                format!("{gap}{}", bare.strip_prefix(' ').unwrap_or(bare))
            } else {
                format!("{gap}{note} {own}")
            }
        });
    }

    pub fn double(&mut self, now: f64) {
        let [first, last] = self.chosen_lines();
        let end = self.start(last) + self.line(last).len();
        let block = format!("\n{}", &self.text[self.start(first)..end]);
        let (caret, mark) = (self.caret + block.len(), self.mark + block.len());
        self.keep(' ', now);
        self.swap([end, end], &block);
        (self.caret, self.mark) = (caret, mark);
    }

    pub fn whole_line(&mut self) {
        let line = self.line_of(self.caret);
        let end = (self.start(line) + self.line(line).len() + 1).min(self.text.len());
        self.choose([self.start(line), end]);
    }

    pub fn travel(&mut self, back: bool) {
        let own = self.kept();
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(kept) = from.pop() else { return };
        to.push(own);
        self.text = kept.text;
        (self.caret, self.mark) = (kept.caret, kept.mark);
        self.last.0 = ' ';
        self.measure();
    }

    pub fn find(&mut self, wanted: &str, back: bool) -> bool {
        if wanted.is_empty() {
            return false;
        }
        let [from, to] = self.range();
        let found = if back {
            let before = self.text[..from].rfind(wanted);
            before.or_else(|| self.text.rfind(wanted))
        } else {
            let after = self.text[to..].find(wanted).map(|index| index + to);
            after.or_else(|| self.text.find(wanted))
        };
        if let Some(place) = found {
            self.choose([place, place + wanted.len()]);
        }
        found.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(start: &str, keys: &str) -> Text {
        let mut text = Text::new(start.into());
        text.go(Way::Bottom, false);
        for letter in keys.chars() {
            if letter == '\n' {
                text.enter(0.0);
            } else {
                text.type_letter(letter, 0.0);
            }
        }
        text
    }

    #[test]
    fn brackets_close_and_enter_keeps_the_depth() {
        let text = typed("", "fn run() {\nlet a = 1;");
        assert_eq!(text.text, "fn run() {\n    let a = 1;\n}");
        assert_eq!(text.column(text.caret), 14);
    }

    #[test]
    fn typing_is_one_step_of_undo() {
        let mut text = typed("", "a.b +");
        text.travel(true);
        assert_eq!(text.text, "a.b ");
        text.travel(true);
        assert_eq!(text.text, "");
        text.travel(false);
        assert_eq!(text.text, "a.b ");
    }

    #[test]
    fn letters_of_any_width_are_safe() {
        let mut text = typed("Привет\nмир", "é");
        text.erase(Way::Left, 0.0);
        text.go(Way::Up(1), false);
        assert_eq!(text.column(text.caret), 3);
        text.erase(Way::WordLeft, 0.0);
        assert_eq!(text.text, "вет\nмир");
        text.go(Way::WordRight, true);
        assert_eq!(text.chosen(), "вет\n");
    }

    #[test]
    fn lines_move_and_become_comments() {
        let mut text = Text::new("a\n    b\n\nc".into());
        text.choose([0, 7]);
        text.indent(false, 0.0);
        assert_eq!(text.text, "    a\n        b\n\nc");
        text.indent(true, 0.0);
        text.comment(0.0, "//");
        assert_eq!(text.text, "// a\n    // b\n\nc");
        text.comment(0.0, "//");
        assert_eq!(text.text, "a\n    b\n\nc");
        text.place(0, false);
        text.double(0.0);
        assert_eq!(text.text, "a\na\n    b\n\nc");
    }

    #[test]
    fn an_empty_pair_and_an_indent_leave_at_once() {
        let mut text = typed("", "(");
        text.erase(Way::Left, 0.0);
        assert_eq!(text.text, "");
        let mut text = Text::new("      a".into());
        text.place(6, false);
        text.erase(Way::Left, 0.0);
        assert_eq!(text.text, "    a");
    }

    #[test]
    fn search_goes_around() {
        let mut text = Text::new("one two one".into());
        assert!(text.find("one", false) && text.find("one", false));
        assert_eq!(text.range(), [8, 11]);
        assert!(text.find("one", false));
        assert_eq!(text.range(), [0, 3]);
        assert!(text.find("one", true));
        assert_eq!(text.range(), [8, 11]);
        assert!(!text.find("three", false));
    }
}

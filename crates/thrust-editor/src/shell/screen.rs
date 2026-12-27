use std::collections::VecDeque;

const KEPT: usize = 5000;
const LONGEST: usize = 256;

pub const BOLD: u8 = 1;
pub const FAINT: u8 = 2;
pub const UNDER: u8 = 4;
pub const TURNED: u8 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Ink {
    #[default]
    Usual,
    Index(u8),
    Exact([u8; 3]),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub letter: char,
    pub ink: Ink,
    pub ground: Ink,
    pub style: u8,
}

const BLANK: Cell = Cell {
    letter: ' ',
    ink: Ink::Usual,
    ground: Ink::Usual,
    style: 0,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Ground,
    Escape,
    Skip,
    Code,
    Words,
    WordsEnd,
}

pub struct Screen {
    pub past: VecDeque<Vec<Cell>>,
    pub lines: Vec<Vec<Cell>>,
    pub at: [usize; 2],
    pub hidden: bool,
    pub keys_mode: bool,
    pub framed: bool,
    pub answers: Vec<u8>,
    pub raw: bool,
    wide: usize,
    pen: Cell,
    kept: [usize; 2],
    region: [usize; 2],
    other: Option<(Vec<Vec<Cell>>, [usize; 2])>,
    state: State,
    code: String,
    rest: Vec<u8>,
}

fn cells_of(letter: char) -> usize {
    match letter as u32 {
        0x0300..=0x036F | 0x200B..=0x200F | 0xFE00..=0xFE0F => 0,
        0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF => 2,
        0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF => 2,
        _ => 1,
    }
}

impl Screen {
    pub fn new([wide, high]: [usize; 2]) -> Self {
        Self {
            past: VecDeque::new(),
            lines: vec![vec![BLANK; wide]; high],
            at: [0; 2],
            hidden: false,
            keys_mode: false,
            framed: false,
            answers: Vec::new(),
            raw: true,
            wide,
            pen: BLANK,
            kept: [0; 2],
            region: [0, high],
            other: None,
            state: State::Ground,
            code: String::new(),
            rest: Vec::new(),
        }
    }

    pub fn size(&self) -> [usize; 2] {
        [self.wide, self.lines.len()]
    }

    pub fn resize(&mut self, [wide, high]: [usize; 2]) {
        if self.size() == [wide, high] || wide == 0 || high == 0 {
            return;
        }
        let fit = |lines: &mut Vec<Vec<Cell>>| {
            for line in lines.iter_mut() {
                line.resize(wide, BLANK);
            }
        };
        fit(&mut self.lines);
        while self.lines.len() > high {
            if self.at[1] + 1 < self.lines.len() {
                self.lines.pop();
            } else {
                let line = self.lines.remove(0);
                if self.other.is_none() {
                    self.keep(line);
                }
                self.at[1] = self.at[1].saturating_sub(1);
            }
        }
        while self.lines.len() < high {
            let known = if self.other.is_none() {
                self.past.pop_back()
            } else {
                None
            };
            if let Some(mut line) = known {
                line.resize(wide, BLANK);
                self.lines.insert(0, line);
                self.at[1] += 1;
            } else {
                self.lines.push(vec![BLANK; wide]);
            }
        }
        if let Some((lines, at)) = &mut self.other {
            lines.resize(high, Vec::new());
            fit(lines);
            *at = [at[0].min(wide - 1), at[1].min(high - 1)];
        }
        self.wide = wide;
        self.region = [0, high];
        self.at = [self.at[0].min(wide), self.at[1].min(high - 1)];
        self.kept = [self.kept[0].min(wide - 1), self.kept[1].min(high - 1)];
    }

    fn keep(&mut self, line: Vec<Cell>) {
        self.past.push_back(line);
        if self.past.len() > KEPT {
            self.past.pop_front();
        }
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        let mut all = std::mem::take(&mut self.rest);
        all.extend_from_slice(bytes);
        let mut rest = all.as_slice();
        while !rest.is_empty() {
            match std::str::from_utf8(rest) {
                Ok(text) => {
                    text.chars().for_each(|letter| self.take(letter));
                    return;
                }
                Err(error) => {
                    let (good, bad) = rest.split_at(error.valid_up_to());
                    let text = std::str::from_utf8(good).unwrap_or_default();
                    text.chars().for_each(|letter| self.take(letter));
                    let Some(wrong) = error.error_len() else {
                        self.rest = bad.to_vec();
                        return;
                    };
                    self.take('\u{fffd}');
                    rest = &bad[wrong..];
                }
            }
        }
    }

    fn take(&mut self, letter: char) {
        match (self.state, letter) {
            (State::Words, '\u{7}') => self.state = State::Ground,
            (State::Words, '\u{1b}') => self.state = State::WordsEnd,
            (State::Words, _) => {}
            (State::WordsEnd, '\\') | (_, '\u{18}' | '\u{1a}') => self.state = State::Ground,
            (_, '\u{1b}') => self.state = State::Escape,
            (_, letter) if letter < ' ' || letter == '\u{7f}' => self.control(letter),
            (State::Ground, letter) => self.write(letter),
            (State::Skip, _) => self.state = State::Ground,
            (State::Code, '\u{40}'..='\u{7e}') => {
                self.state = State::Ground;
                let code = std::mem::take(&mut self.code);
                self.command(&code, letter);
            }
            (State::Code, letter) => {
                if self.code.len() < LONGEST {
                    self.code.push(letter);
                }
            }
            (State::Escape | State::WordsEnd, letter) => self.escape(letter),
        }
    }

    fn escape(&mut self, letter: char) {
        self.state = State::Ground;
        match letter {
            '[' => {
                self.code.clear();
                self.state = State::Code;
            }
            ']' | 'P' | '^' | '_' | 'X' => self.state = State::Words,
            '(' | ')' | '*' | '+' | '#' | '%' | ' ' => self.state = State::Skip,
            '7' => self.kept = self.at,
            '8' => self.at = self.kept,
            'D' => self.down(),
            'E' => {
                self.at[0] = 0;
                self.down();
            }
            'M' => {
                if self.at[1] == self.region[0] {
                    self.roll_down(self.region[0], 1);
                } else {
                    self.at[1] = self.at[1].saturating_sub(1);
                }
            }
            'c' => {
                let past = std::mem::take(&mut self.past);
                let raw = self.raw;
                *self = Self::new(self.size());
                (self.past, self.raw) = (past, raw);
            }
            _ => {}
        }
    }

    fn control(&mut self, letter: char) {
        match letter {
            '\n' | '\u{b}' | '\u{c}' => {
                if !self.raw {
                    self.at[0] = 0;
                }
                self.down();
            }
            '\r' => self.at[0] = 0,
            '\u{8}' => self.at[0] = self.at[0].min(self.wide).saturating_sub(1),
            '\t' => self.at[0] = ((self.at[0] / 8 + 1) * 8).min(self.wide - 1),
            _ => {}
        }
    }

    fn write(&mut self, letter: char) {
        let cells = cells_of(letter);
        if cells == 0 {
            return;
        }
        if self.at[0] + cells > self.wide {
            self.at[0] = 0;
            self.down();
        }
        let [x, y] = self.at;
        self.lines[y][x] = Cell { letter, ..self.pen };
        if cells == 2 && x + 1 < self.wide {
            self.lines[y][x + 1] = Cell {
                letter: '\0',
                ..self.pen
            };
        }
        self.at[0] = x + cells;
    }

    fn down(&mut self) {
        if self.at[1] + 1 == self.region[1] {
            self.roll_up(self.region[0], 1);
        } else {
            self.at[1] = (self.at[1] + 1).min(self.lines.len() - 1);
        }
    }

    fn blank(&self) -> Cell {
        Cell {
            ground: self.pen.ground,
            ..BLANK
        }
    }

    fn roll_up(&mut self, top: usize, count: usize) {
        for _ in 0..count.min(self.region[1].saturating_sub(top)) {
            let line = self.lines.remove(top);
            if top == 0 && self.other.is_none() {
                self.keep(line);
            }
            let fresh = vec![self.blank(); self.wide];
            self.lines.insert(self.region[1] - 1, fresh);
        }
    }

    fn roll_down(&mut self, top: usize, count: usize) {
        for _ in 0..count.min(self.region[1].saturating_sub(top)) {
            self.lines.remove(self.region[1] - 1);
            let fresh = vec![self.blank(); self.wide];
            self.lines.insert(top, fresh);
        }
    }

    fn wipe(&mut self, line: usize, from: usize, to: usize) {
        let blank = self.blank();
        let to = to.min(self.wide);
        if from < to {
            self.lines[line][from..to].fill(blank);
        }
    }

    fn command(&mut self, code: &str, last: char) {
        let own = code.starts_with('?');
        let numbers: Vec<usize> = code
            .trim_start_matches(['?', '>', '=', '!'])
            .split([';', ':'])
            .map(|number| number.trim().parse().unwrap_or(0))
            .collect();
        if own {
            if matches!(last, 'h' | 'l') {
                for mode in numbers {
                    self.mode(mode, last == 'h');
                }
            }
            return;
        }
        let nth = |index: usize| numbers.get(index).copied().unwrap_or(0);
        let one = nth(0).max(1);
        let (wide, high) = (self.wide, self.lines.len());
        let [x, y] = [self.at[0].min(wide - 1), self.at[1]];
        match last {
            'A' => self.at = [x, y.saturating_sub(one)],
            'B' | 'e' => self.at = [x, (y + one).min(high - 1)],
            'C' | 'a' => self.at = [(x + one).min(wide - 1), y],
            'D' => self.at = [x.saturating_sub(one), y],
            'E' => self.at = [0, (y + one).min(high - 1)],
            'F' => self.at = [0, y.saturating_sub(one)],
            'G' | '`' => self.at = [(one - 1).min(wide - 1), y],
            'd' => self.at = [x, (one - 1).min(high - 1)],
            'H' | 'f' => self.at = [(nth(1).max(1) - 1).min(wide - 1), (one - 1).min(high - 1)],
            'J' => {
                let (from, to) = match nth(0) {
                    0 => (y + 1, high),
                    1 => (0, y),
                    _ => (0, high),
                };
                (from..to).for_each(|line| self.wipe(line, 0, wide));
                match nth(0) {
                    0 => self.wipe(y, x, wide),
                    1 => self.wipe(y, 0, x + 1),
                    3 => self.past.clear(),
                    _ => {}
                }
            }
            'K' => match nth(0) {
                0 => self.wipe(y, x, wide),
                1 => self.wipe(y, 0, x + 1),
                _ => self.wipe(y, 0, wide),
            },
            'L' if (self.region[0]..self.region[1]).contains(&y) => self.roll_down(y, one),
            'M' if (self.region[0]..self.region[1]).contains(&y) => {
                for _ in 0..one.min(self.region[1] - y) {
                    self.lines.remove(y);
                    let fresh = vec![self.blank(); wide];
                    self.lines.insert(self.region[1] - 1, fresh);
                }
            }
            'P' => {
                let blank = self.blank();
                let line = &mut self.lines[y];
                line.drain(x..(x + one).min(wide));
                line.resize(wide, blank);
            }
            '@' => {
                let blank = self.blank();
                let line = &mut self.lines[y];
                line.splice(x..x, std::iter::repeat_n(blank, one.min(wide - x)));
                line.truncate(wide);
            }
            'X' => self.wipe(y, x, x + one),
            'S' => self.roll_up(self.region[0], one),
            'T' => self.roll_down(self.region[0], one),
            'r' => {
                let low = if nth(1) == 0 { high } else { nth(1).min(high) };
                if one < low {
                    self.region = [one - 1, low];
                    self.at = [0; 2];
                }
            }
            's' => self.kept = self.at,
            'u' => self.at = self.kept,
            'n' if nth(0) == 6 => {
                let answer = format!("\u{1b}[{};{}R", y + 1, x + 1);
                self.answers.extend(answer.bytes());
            }
            'c' if code.is_empty() || code == "0" => self.answers.extend(b"\x1b[?6c"),
            'm' if !code.starts_with('>') => self.paint(&numbers),
            _ => {}
        }
    }

    fn mode(&mut self, mode: usize, on: bool) {
        match mode {
            1 => self.keys_mode = on,
            25 => self.hidden = !on,
            2004 => self.framed = on,
            47 | 1047 | 1049 => {
                if on && self.other.is_none() {
                    let [wide, high] = self.size();
                    let lines = std::mem::replace(&mut self.lines, vec![vec![BLANK; wide]; high]);
                    self.other = Some((lines, self.at));
                } else if !on && let Some((lines, at)) = self.other.take() {
                    (self.lines, self.at) = (lines, at);
                }
                self.region = [0, self.lines.len()];
            }
            _ => {}
        }
    }

    fn paint(&mut self, numbers: &[usize]) {
        let mut rest = numbers.iter().copied();
        while let Some(number) = rest.next() {
            match number {
                0 => self.pen = BLANK,
                1 => self.pen.style |= BOLD,
                2 => self.pen.style |= FAINT,
                4 => self.pen.style |= UNDER,
                7 => self.pen.style |= TURNED,
                22 => self.pen.style &= !(BOLD | FAINT),
                24 => self.pen.style &= !UNDER,
                27 => self.pen.style &= !TURNED,
                30..=37 => self.pen.ink = Ink::Index(number as u8 - 30),
                39 => self.pen.ink = Ink::Usual,
                40..=47 => self.pen.ground = Ink::Index(number as u8 - 40),
                49 => self.pen.ground = Ink::Usual,
                90..=97 => self.pen.ink = Ink::Index(number as u8 - 82),
                100..=107 => self.pen.ground = Ink::Index(number as u8 - 92),
                38 | 48 => {
                    let mut next = || rest.next().unwrap_or(0) as u8;
                    let ink = match next() {
                        5 => Ink::Index(next()),
                        2 => Ink::Exact([next(), next(), next()]),
                        _ => return,
                    };
                    if number == 38 {
                        self.pen.ink = ink;
                    } else {
                        self.pen.ground = ink;
                    }
                }
                _ => {}
            }
        }
    }

    pub fn is_whole(&self) -> bool {
        self.other.is_some()
    }

    pub fn count(&self) -> usize {
        self.past.len() + self.lines.len()
    }

    pub fn line(&self, index: usize) -> Option<&[Cell]> {
        let line = match index.checked_sub(self.past.len()) {
            Some(own) => self.lines.get(own),
            None => self.past.get(index),
        };
        line.map(Vec::as_slice)
    }

    pub fn words(&self, index: usize, from: usize, to: usize) -> String {
        let line = self.line(index).unwrap_or_default();
        let to = to.min(line.len());
        let cells = line.get(from.min(to)..to).unwrap_or_default();
        let letters = cells.iter().map(|cell| cell.letter);
        let text: String = letters.filter(|letter| *letter != '\0').collect();
        text.trim_end().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(screen: &Screen) -> Vec<String> {
        (0..screen.count())
            .map(|line| screen.words(line, 0, usize::MAX))
            .collect()
    }

    #[test]
    fn text_wraps_scrolls_and_stays_in_the_past() {
        let mut screen = Screen::new([4, 2]);
        screen.feed("abcdef\r\nzя\r\n!".as_bytes());
        assert_eq!(shown(&screen), ["abcd", "ef", "zя", "!"]);
        assert_eq!((screen.past.len(), screen.at), (2, [1, 1]));
        screen.resize([6, 3]);
        assert_eq!((screen.past.len(), screen.at), (1, [1, 2]));
    }

    #[test]
    fn letters_may_come_in_pieces() {
        let mut screen = Screen::new([8, 1]);
        for byte in "é\u{1b}[31mя".bytes() {
            screen.feed(&[byte]);
        }
        assert_eq!(shown(&screen), ["éя"]);
        assert_eq!(screen.lines[0][1].ink, Ink::Index(1));
    }

    #[test]
    fn programs_move_wipe_and_paint() {
        let mut screen = Screen::new([6, 3]);
        screen.feed(b"one\r\ntwo\r\nsix\x1b[1;2HX\x1b[K\x1b[2;1H\x1b[M\x1b[38;2;1;2;3mq\x1b[0m\x1b[6n");
        assert_eq!(shown(&screen), ["oX", "qix", ""]);
        assert_eq!(screen.lines[1][0].ink, Ink::Exact([1, 2, 3]));
        assert_eq!(screen.answers, b"\x1b[2;2R");
        screen.feed(b"\x1b[?1049h\x1b[Hfull\x1b[?1049l");
        assert_eq!(shown(&screen), ["oX", "qix", ""]);
        screen.feed(b"\x1b]0;title\x07\x1b(Bok");
        assert_eq!(shown(&screen)[1], "qok");
    }

    #[test]
    fn nonsense_does_no_harm() {
        let mut screen = Screen::new([5, 3]);
        let mut seed = 7u32;
        for _ in 0..60_000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let pick = (seed >> 16) as usize;
            let signs = b"\x1b[[[;0123459?hlmHJKLMPXSTr@ABCDGd\n\r\x08\tabc7\xd1\x8f\xe4\xbd\xa0";
            screen.feed(&[signs[pick % signs.len()]]);
            if pick.is_multiple_of(97) {
                screen.resize([1 + pick % 9, 1 + pick % 5]);
            }
        }
        assert!(screen.lines.iter().all(|line| line.len() == screen.size()[0]));
    }
}

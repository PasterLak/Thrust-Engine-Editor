use crate::cursor::Cursor;
use crate::icons::Icon;
use crate::rect::Rect;
use crate::theme::{Color, Theme, mix, with_alpha};
use crate::ui::{Held, Typing, Ui, id};
use std::hash::Hash;
use thrust_platform::Typed;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Quiet,
    Plain,
    Main,
    Live,
    Stop,
}

fn slice(text: &str, letters: usize) -> usize {
    text.char_indices()
        .nth(letters)
        .map_or(text.len(), |(index, _)| index)
}

const TIP_WAIT: f64 = 0.35;
const TIP_WIDE: f32 = 300.0;
const TIP_LINE: f32 = 17.0;

impl Ui {
    pub fn tooltip(&mut self, held: Held, rect: Rect, text: &str) {
        if held.over && !held.down && !text.is_empty() {
            self.tip = Some((rect, text.to_owned()));
        }
    }

    pub fn waits(&self) -> bool {
        let resting = self.resting;
        self.glows.is_moving() || resting.is_some_and(|(_, since)| self.now() - since < TIP_WAIT + 0.1)
    }

    fn wrapped(&mut self, text: &str) -> Vec<String> {
        let mut lines = Vec::new();
        for part in text.split('\n').filter(|part| !part.is_empty()) {
            let mut line = String::new();
            for word in part.split(' ') {
                let longer = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if !line.is_empty() && self.draw.width(&longer, Theme::SMALL) > TIP_WIDE {
                    lines.push(std::mem::replace(&mut line, word.to_owned()));
                } else {
                    line = longer;
                }
            }
            lines.push(line);
        }
        lines
    }

    pub fn draw_tip(&mut self) {
        let Some((rect, text)) = self.tip.take() else {
            self.resting = None;
            return;
        };
        let own = id(&text);
        let since = match self.resting {
            Some((known, since)) if known == own => since,
            Some((_, since)) if self.now() - since > TIP_WAIT => since,
            _ => self.now(),
        };
        self.resting = Some((own, since));
        if self.now() - since < TIP_WAIT {
            return;
        }
        let lines = self.wrapped(&text);
        let widths = lines.iter().map(|line| self.draw.width(line, Theme::SMALL));
        let width = widths.fold(0.0, f32::max) + 20.0;
        let high = lines.len() as f32 * TIP_LINE + 8.0;
        let was = self.draw.lift(true);
        self.draw.push_clip(self.screen);
        let below = rect.bottom() + 6.0;
        let top = if below + high > self.screen.h {
            (rect.y - high - 6.0).max(4.0)
        } else {
            below
        };
        let left = (rect.center()[0] - width * 0.5).clamp(4.0, (self.screen.w - width - 4.0).max(4.0));
        let place = Rect::new(left, top, width, high);
        self.draw.shadow(place, 6.0, 8.0);
        self.draw.fill(place, 6.0, Theme::field());
        self.draw.frame(place, 6.0, 1.0, Theme::edge());
        let mut rest = place.inset(10.0, 4.0);
        let titled = text.contains('\n');
        for (index, line) in lines.iter().enumerate() {
            let ink = if titled && index > 0 {
                Theme::soft()
            } else {
                Theme::text()
            };
            self.draw
                .label(rest.take_top(TIP_LINE), line, Theme::SMALL, ink, 0.0);
        }
        self.draw.pop_clip();
        self.draw.lift(was);
    }

    fn face(&mut self, own: u64, held: Held, rect: Rect, tone: Tone) -> Color {
        let (ground, ink) = match tone {
            Tone::Quiet => (with_alpha(Theme::hover(), 0), Theme::soft()),
            Tone::Plain => (Theme::raised(), Theme::text()),
            Tone::Main => (Theme::accent(), Theme::on(Theme::accent())),
            Tone::Live => (Theme::live(), Theme::on(Theme::live())),
            Tone::Stop => (Theme::bad(), Theme::on(Theme::bad())),
        };
        let lit = match tone {
            Tone::Quiet | Tone::Plain => Theme::hover(),
            _ => mix(ground, [255; 4], 0.18),
        };
        let glow = self.glow(own, held.over || held.down);
        let share = if held.down { glow * 0.5 } else { glow };
        let [red, green, blue, _] = mix(ground, lit, share);
        let alpha = f32::from(ground[3]) + (255.0 - f32::from(ground[3])) * share;
        let ground = [red, green, blue, alpha as u8];
        self.draw.fill(rect, Theme::RADIUS, ground);
        if tone == Tone::Quiet {
            mix(ink, Theme::text(), glow)
        } else {
            ink
        }
    }

    pub fn button(&mut self, name: impl Hash, rect: Rect, text: &str, tone: Tone) -> bool {
        let own = id(name);
        let held = self.touch(own, rect);
        let ink = self.face(own, held, rect, tone);
        self.draw.label(rect.inset(8.0, 0.0), text, Theme::SIZE, ink, 0.5);
        held.clicked
    }

    pub fn icon_button(&mut self, name: impl Hash, rect: Rect, icon: Icon, tone: Tone, tip: &str) -> bool {
        let own = id(name);
        let held = self.touch(own, rect);
        let ink = self.face(own, held, rect, tone);
        self.icon(icon, rect.center(), 13.0, ink);
        self.tooltip(held, rect, tip);
        held.clicked
    }

    pub fn sign_width(&mut self, text: &str) -> f32 {
        self.draw.width(text, Theme::SIZE) + 44.0
    }

    pub fn sign_button(&mut self, name: impl Hash, rect: Rect, icon: Icon, text: &str, tone: Tone) -> bool {
        let own = id(name);
        let held = self.touch(own, rect);
        let ink = self.face(own, held, rect, tone);
        let wide = (self.draw.width(text, Theme::SIZE) + 22.0).min(rect.w - 12.0);
        let mut line = rect.middle(wide, rect.h);
        let mark = line.take_left(14.0);
        self.icon(icon, mark.center(), 13.0, ink);
        line.take_left(8.0);
        self.draw.label(line, text, Theme::SIZE, ink, 0.0);
        held.clicked
    }

    pub fn toggle(&mut self, name: impl Hash, rect: Rect, on: bool) -> bool {
        let own = id(name);
        let held = self.touch(own, rect);
        let share = self.slide(own, on);
        let track = Rect::new(rect.x, rect.y + rect.h * 0.5 - 9.0, 32.0, 18.0);
        let ground = mix(Theme::hover(), Theme::accent(), share);
        self.draw.fill(track, 9.0, ground);
        if held.over {
            self.draw.frame(track, 9.0, 1.0, with_alpha(Theme::text(), 90));
        }
        let x = track.x + 9.0 + (track.w - 18.0) * share;
        let knob = mix(Theme::soft(), Theme::on(Theme::accent()), share);
        self.draw.dot([x, track.y + 9.0], 6.5, knob);
        held.clicked
    }

    pub fn splitter(&mut self, name: impl Hash, rect: Rect) -> [f32; 2] {
        let held = self.touch(id(name), rect);
        if held.over || held.down {
            self.cursor = if rect.h > rect.w {
                Cursor::Wide
            } else {
                Cursor::High
            };
            self.draw.fill(rect, 0.0, with_alpha(Theme::accent(), 150));
        }
        if held.down { held.moved } else { [0.0; 2] }
    }

    pub fn focus(&mut self, name: impl Hash, text: &str) {
        self.typing = Some(Typing {
            id: id(name),
            caret: text.chars().count(),
            text: text.to_owned(),
            all: !text.is_empty(),
            past: Vec::new(),
            ahead: Vec::new(),
        });
    }

    pub fn typed_in(&self, name: impl Hash) -> Option<&str> {
        let typing = self.typing.as_ref()?;
        (typing.id == id(name)).then_some(typing.text.as_str())
    }

    fn edit(&mut self) -> bool {
        let Some(typing) = &mut self.typing else {
            return false;
        };
        let mut changed = false;
        let clipboard = &mut self.clipboard;
        self.pointer.typed.retain(|stroke| {
            let clear = |typing: &mut Typing| {
                if std::mem::take(&mut typing.all) {
                    typing.text.clear();
                    typing.caret = 0;
                    return true;
                }
                false
            };
            let letters = typing.text.chars().count();
            let old = (typing.text.clone(), typing.caret);
            match stroke.typed {
                Typed::Text(letter) if !letter.is_control() => {
                    clear(typing);
                    typing.text.insert(slice(&typing.text, typing.caret), letter);
                    typing.caret += 1;
                    changed = true;
                }
                Typed::Backspace => {
                    if !clear(typing) && typing.caret > 0 {
                        typing.caret -= 1;
                        typing.text.remove(slice(&typing.text, typing.caret));
                    }
                    changed = true;
                }
                Typed::Delete => {
                    if !clear(typing) && typing.caret < letters {
                        typing.text.remove(slice(&typing.text, typing.caret));
                    }
                    changed = true;
                }
                Typed::Left => {
                    typing.caret = if typing.all {
                        0
                    } else {
                        typing.caret.saturating_sub(1)
                    };
                    typing.all = false;
                }
                Typed::Right => {
                    typing.caret = if typing.all {
                        letters
                    } else {
                        (typing.caret + 1).min(letters)
                    };
                    typing.all = false;
                }
                Typed::Home | Typed::End => {
                    typing.caret = if stroke.typed == Typed::Home { 0 } else { letters };
                    typing.all = false;
                }
                Typed::Shortcut(letter @ ('z' | 'y')) => {
                    let back = letter == 'z' && !stroke.modifiers.shift;
                    let (from, to) = if back {
                        (&mut typing.past, &mut typing.ahead)
                    } else {
                        (&mut typing.ahead, &mut typing.past)
                    };
                    if let Some(next) = from.pop() {
                        to.push(old);
                        (typing.text, typing.caret) = next;
                        typing.all = false;
                        changed = true;
                    }
                    return false;
                }
                Typed::Shortcut('a') => typing.all = true,
                Typed::Shortcut('c') => clipboard.put(&typing.text),
                Typed::Shortcut('x') => {
                    clipboard.put(&typing.text);
                    typing.text.clear();
                    (typing.caret, typing.all) = (0, false);
                    changed = true;
                }
                Typed::Shortcut('v') => {
                    clear(typing);
                    let text = clipboard.get();
                    let text: String = text.chars().filter(|letter| !letter.is_control()).collect();
                    typing.text.insert_str(slice(&typing.text, typing.caret), &text);
                    typing.caret += text.chars().count();
                    changed = true;
                }
                _ => return true,
            }
            if typing.text != old.0 {
                typing.past.push(old);
                typing.ahead.clear();
            }
            false
        });
        changed
    }

    fn draw_field(&mut self, rect: Rect, hint: &str) {
        if self.over(rect) {
            self.cursor = Cursor::Text;
        }
        self.draw.fill(rect, Theme::RADIUS, Theme::field());
        self.draw.frame(rect, Theme::RADIUS, 1.0, Theme::accent());
        let Some(typing) = &self.typing else { return };
        let (text, caret, all) = (typing.text.clone(), typing.caret, typing.all);
        let inner = rect.inset(8.0, 2.0);
        self.draw.push_clip(inner);
        let before = self.draw.width(&text[..slice(&text, caret)], Theme::SIZE);
        let left = inner.x - (before - inner.w + 2.0).max(0.0);
        let wide = self.draw.width(&text, Theme::SIZE);
        if all {
            let mark = Rect::new(left, inner.y + 3.0, wide, inner.h - 6.0);
            self.draw.fill(mark, 2.0, with_alpha(Theme::accent(), 90));
        }
        let baseline = rect.center()[1] + Theme::SIZE * 0.36;
        if text.is_empty() {
            self.draw
                .text(hint, [left, baseline], Theme::SIZE, Theme::faint());
        }
        self.draw
            .text(&text, [left, baseline], Theme::SIZE, Theme::text());
        if !all {
            self.draw.fill(
                Rect::new(left + before, inner.y + 4.0, 1.5, inner.h - 8.0),
                0.0,
                Theme::accent(),
            );
        }
        self.draw.pop_clip();
    }

    pub fn live_field(&mut self, name: impl Hash + Copy, rect: Rect, hint: &str) -> bool {
        let changed = self.edit();
        if self.typing.as_ref().is_none_or(|typing| typing.id != id(name)) {
            self.focus(name, "");
        }
        self.draw_field(rect, hint);
        changed
    }

    fn finish_field(&mut self, own: u64, rect: Rect) -> Option<String> {
        self.typing.as_ref().filter(|typing| typing.id == own)?;
        self.edit();
        let away = self.pressed() && !rect.contains(self.pointer.at);
        if self.take(Typed::Escape) {
            self.typing = None;
            return None;
        }
        if self.take(Typed::Enter) || self.take(Typed::Tab) || away {
            return self.typing.take().map(|typing| typing.text);
        }
        None
    }

    pub fn text_field(
        &mut self,
        name: impl Hash + Copy,
        rect: Rect,
        text: &str,
        hint: &str,
    ) -> Option<String> {
        let own = id(name);
        if self.typing.as_ref().is_some_and(|typing| typing.id == own) {
            let done = self.finish_field(own, rect);
            if self.typing.is_some() {
                self.draw_field(rect, hint);
                return None;
            }
            if let Some(done) = done {
                self.draw.fill(rect, Theme::RADIUS, Theme::field());
                self.draw
                    .label(rect.inset(8.0, 0.0), &done, Theme::SIZE, Theme::text(), 0.0);
                return (done != text).then_some(done);
            }
        }
        let held = self.touch(own, rect);
        self.draw.fill(rect, Theme::RADIUS, Theme::field());
        if held.over {
            self.cursor = Cursor::Text;
        }
        let glow = self.glow(own, held.over);
        let ink = mix(Theme::edge(), Theme::faint(), glow);
        self.draw.frame(rect, Theme::RADIUS, 1.0, ink);
        let (shown, ink) = if text.is_empty() {
            (hint, Theme::faint())
        } else {
            (text, Theme::text())
        };
        self.draw
            .label(rect.inset(8.0, 0.0), shown, Theme::SIZE, ink, 0.0);
        if held.clicked {
            self.focus(name, text);
        }
        None
    }

    pub fn number(
        &mut self,
        name: impl Hash + Copy,
        rect: Rect,
        value: f64,
        speed: f64,
        mark: Option<Color>,
    ) -> Option<f64> {
        let own = id(name);
        let text = tidy(value);
        if self.typing.as_ref().is_some_and(|typing| typing.id == own) {
            let done = self.finish_field(own, rect);
            if self.typing.is_some() {
                self.draw_field(rect, "");
                return None;
            }
            if let Some(done) = done {
                return calculate(&done).filter(|next| *next != value);
            }
        }
        let held = self.touch(own, rect);
        if held.over || held.down {
            self.cursor = Cursor::Wide;
        }
        let glow = self.glow(own, held.over || held.down);
        self.draw
            .fill(rect, Theme::RADIUS, mix(Theme::field(), Theme::raised(), glow));
        let mut inner = rect.inset(
            if rect.w < 34.0 {
                1.5
            } else if rect.w < 48.0 {
                3.0
            } else {
                7.0
            },
            0.0,
        );
        if let Some(color) = mark {
            let bar = Rect::new(rect.x, rect.y + 6.0, 3.0, rect.h - 12.0);
            self.draw.fill(bar, 1.5, color);
            inner.take_left(2.0);
        }
        let tight = self.draw.width(&text, Theme::SIZE) > inner.w;
        let size = if tight { Theme::SMALL } else { Theme::SIZE };
        let shown = shorter(value, |text| self.draw.width(text, size) <= inner.w);
        self.draw.label(inner, &shown, size, Theme::text(), 0.0);
        if shown != text {
            self.tooltip(held, rect, &text);
        }
        if held.clicked && !self.travelled() {
            self.focus(name, &text);
            return None;
        }
        if held.down && self.travelled() && held.moved[0] != 0.0 {
            let modifiers = self.pointer.modifiers;
            let speed = if modifiers.shift {
                speed * 10.0
            } else if modifiers.alt {
                speed * 0.1
            } else {
                speed
            };
            let next = value + f64::from(held.moved[0]) * speed;
            return Some((next * 1000.0).round() / 1000.0);
        }
        None
    }
}

fn shorter(value: f64, mut fits: impl FnMut(&str) -> bool) -> String {
    let found = (0..=3)
        .rev()
        .map(|digits| rounded(value, digits))
        .find(|text| fits(text));
    found.unwrap_or_else(|| tidy(value))
}

pub fn tidy(value: f64) -> String {
    rounded(value, 3)
}

fn rounded(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    if digits == 0 {
        return if text == "-0" { "0".into() } else { text };
    }
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.into() }
}

pub fn calculate(text: &str) -> Option<f64> {
    let text: String = text.chars().filter(|letter| !letter.is_whitespace()).collect();
    let text = text.replace(',', ".");
    let split = |signs: &[char]| {
        let places = text.char_indices().skip(1).filter(|(index, letter)| {
            signs.contains(letter) && !text[..*index].ends_with(['+', '-', '*', '/', 'e'])
        });
        places.last()
    };
    let Some((index, sign)) = split(&['+', '-']).or_else(|| split(&['*', '/'])) else {
        return text.parse().ok().filter(|value: &f64| value.is_finite());
    };
    let (left, right) = (calculate(&text[..index])?, calculate(&text[index + 1..])?);
    let value = match sign {
        '+' => left + right,
        '-' => left - right,
        '*' => left * right,
        _ => left / right,
    };
    value.is_finite().then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_lose_digits_before_they_are_cut() {
        assert_eq!(shorter(-1.234, |text| text.len() < 9), "-1.234");
        assert_eq!(shorter(-1.234, |text| text.len() < 5), "-1.2");
        assert_eq!(shorter(120.5, |text| text.len() < 4), "120");
        assert_eq!(shorter(-0.2, |text| text.len() < 3), "0");
        assert_eq!(shorter(12345.678, |text| text.len() < 3), "12345.678");
    }

    #[test]
    fn number_fields_calculate() {
        for (text, value) in [
            ("2+3*4", 14.0),
            ("-4,5", -4.5),
            ("10-2-3", 5.0),
            ("3*-2", -6.0),
            ("8/4/2", 1.0),
        ] {
            assert_eq!(calculate(text), Some(value), "{text}");
        }
        for text in ["", "1/0", "a+1", "inf"] {
            assert_eq!(calculate(text), None, "{text}");
        }
        assert_eq!([tidy(1.5), tidy(-0.0), tidy(100.0)], ["1.5", "0", "100"]);
    }
}

use crate::icons::Icon;
use crate::rect::Rect;
use crate::theme::{Color, Theme, mix, with_alpha};
use crate::ui::{Held, Typing, Ui, id};
use engine_ui::{Cursor, Draft, Edit, Line, calculate};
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
        self.moving
            || self.follows_fingers()
            || !self.engine.is_settled()
            || resting.is_some_and(|(_, since)| self.now() - since < TIP_WAIT + 0.1)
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
            draft: Draft::new(text, true),
        });
    }

    pub fn typed_in(&self, name: impl Hash) -> Option<&str> {
        let typing = self.typing.as_ref()?;
        (typing.id == id(name)).then_some(typing.draft.text())
    }

    fn edit(&mut self) -> bool {
        let Some(typing) = &mut self.typing else {
            return false;
        };
        let (draft, clipboard) = (&mut typing.draft, &mut self.clipboard);
        let before = draft.text().to_owned();
        let mut edits = Vec::new();
        self.pointer.typed.retain(|stroke| {
            if let Typed::Up | Typed::Down = stroke.typed {
                return true;
            }
            if stroke.typed == Typed::Shortcut('v') {
                draft.paste(&clipboard.get(), usize::MAX, false);
                return false;
            }
            if !Edit::read(stroke, &mut edits) {
                return true;
            }
            for edit in edits.drain(..) {
                if let Some(copied) = draft.edit(edit, usize::MAX) {
                    clipboard.put(&copied);
                }
            }
            false
        });
        draft.text() != before
    }

    fn point(&mut self, rect: Rect, inner: Rect) {
        let own = self.typing.as_ref().map_or(0, |typing| typing.id);
        let held = self.touch(id((own, "caret")), rect);
        let Some(typing) = self.typing.as_mut().filter(|_| held.started || held.down) else {
            return;
        };
        let place = self.pointer.at[0] - inner.x;
        if held.started && self.engine.pressed_twice() {
            typing.draft.edit(Edit::All, usize::MAX);
        } else if held.started || held.moved != [0.0; 2] {
            typing
                .draft
                .point(&mut self.draw, Theme::SIZE, place, !held.started);
        }
    }

    fn draw_field(&mut self, rect: Rect, hint: &str) {
        if self.over(rect) {
            self.cursor = Cursor::Text;
        }
        self.draw.fill(rect, Theme::RADIUS, Theme::field());
        self.draw.frame(rect, Theme::RADIUS, 1.0, Theme::accent());
        let inner = rect.inset(8.0, 2.0);
        self.point(rect, inner);
        let Some(typing) = &mut self.typing else { return };
        if typing.draft.text().is_empty() {
            self.draw.push_clip(inner);
            let baseline = rect.center()[1] + Theme::SIZE * 0.36;
            self.draw
                .text(hint, [inner.x, baseline], Theme::SIZE, Theme::faint());
            self.draw.pop_clip();
        }
        let line = Line {
            area: inner.into(),
            clip: inner.into(),
            size: Theme::SIZE,
            bar: 1.5,
            text: Theme::text(),
            chosen: with_alpha(Theme::accent(), 90),
            caret: Theme::accent(),
            blink: typing.draft.chosen().is_empty(),
        };
        typing.draft.show(&mut self.draw, &line);
        self.draw.lend_clip(None);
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
            return self.typing.take().map(|typing| typing.draft.into_text());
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
        .map(|digits| engine_ui::tidy(value, digits))
        .find(|text| fits(text));
    found.unwrap_or_else(|| tidy(value))
}

pub fn tidy(value: f64) -> String {
    engine_ui::tidy(value, 3)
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
}

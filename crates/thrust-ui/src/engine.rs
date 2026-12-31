use crate::clipboard::Clipboard;
use crate::draw::Draw;
use crate::rect::Rect;
use crate::theme::{Color, Theme, with_alpha};
use crate::ui::{Ui, id};
use engine_ui::{Cursor, Edit, Look, Memory, Paint, Pen, Picture, Tile, UiInput};
use std::hash::Hash;
use thrust_platform::{Stroke, Typed};

const LONGEST: f64 = 0.034;

fn write_in(input: &mut UiInput, typed: &mut Vec<Stroke>, clipboard: &Clipboard) {
    for stroke in typed.drain(..) {
        match stroke.typed {
            Typed::Enter => input.accept = true,
            Typed::Escape => input.back = true,
            Typed::Tab => input.tab = if stroke.modifiers.shift { -1 } else { 1 },
            Typed::Up => input.step[1] = -1,
            Typed::Down => input.step[1] = 1,
            Typed::Shortcut('v') => input.pasted = clipboard.get(),
            _ => {}
        }
        Edit::read(&stroke, &mut input.edits);
    }
}

pub fn word_of(cursor: Cursor) -> String {
    format!("{cursor:?}").to_lowercase()
}

impl From<[f32; 4]> for Rect {
    fn from([x, y, w, h]: [f32; 4]) -> Self {
        Self::new(x, y, w, h)
    }
}

impl From<Rect> for [f32; 4] {
    fn from(rect: Rect) -> Self {
        [rect.x, rect.y, rect.w, rect.h]
    }
}

impl Pen for Draw {
    fn width(&mut self, text: &str, size: f32) -> f32 {
        Self::width(self, text, size)
    }

    fn tile(&mut self, tile: &Tile) {
        let place = Rect::from(tile.place);
        if tile.color[3] > 0 {
            self.fill(place, tile.radius, tile.color);
        }
        if tile.border > 0.0 {
            self.frame(place, tile.radius, tile.border, tile.edge);
        }
    }

    fn text(&mut self, text: &str, start: [f32; 2], size: f32, color: Color) {
        Self::text(self, text, start, size, color);
    }

    fn clip(&mut self, area: Option<[f32; 4]>) {
        self.lend_clip(area.map(Rect::from));
    }

    fn picture(&mut self, picture: &Picture) {
        let [x, y, w, h] = picture.source;
        self.thumb_part(picture.place.into(), picture.id.0, [x, y, x + w, y + h]);
    }
}

impl Theme {
    pub fn look() -> Look {
        Look {
            scale: 1.0,
            letters: Self::SIZE,
            title: 18.0,
            row: Self::ROW,
            gap: 6.0,
            margin: 12.0,
            radius: Self::RADIUS,
            paint: Paint {
                panel: Self::panel(),
                edge: Self::edge(),
                widget: Self::raised(),
                lit: Self::hover(),
                accent: Self::accent(),
                danger: Self::bad(),
                text: Self::text(),
                faint: Self::soft(),
                shade: with_alpha(Self::ground(), 150),
            },
            ..Look::default()
        }
    }
}

impl Ui {
    pub(crate) fn wake(&mut self, passed: f64) {
        self.look = Theme::look();
        let input = &mut self.input;
        input.edits.clear();
        input.pasted.clear();
        input.shortcuts.clear();
        input.pointer = Some(self.pointer.at);
        input.down = self.pointer.down;
        input.second = self.pointer.right && !self.engine.is_held();
        input.scroll = self.pointer.scroll;
        input.shift = self.pointer.modifiers.shift;
        input.delta = passed.clamp(0.0, LONGEST) as f32;
        (input.tab, input.step, input.accept, input.back) = (0, [0; 2], false, false);
        if self.engine.takes_text() || self.engine.is_covered() {
            write_in(input, &mut self.pointer.typed, &self.clipboard);
        }
        self.engine.open(&self.look, &self.input);
    }

    pub(crate) fn rest(&mut self) {
        let was = self.draw.lift(true);
        self.draw.push_clip(self.screen);
        let size = [self.screen.w, self.screen.h];
        self.engine.close(&mut self.draw, &self.look, &self.input, size);
        self.draw.lend_clip(None);
        self.draw.pop_clip();
        self.draw.lift(was);
        if let Some(copied) = self.engine.copied() {
            self.clipboard.put(&copied);
        }
    }

    pub fn engine(&mut self, name: impl Hash, rect: Rect, fill: impl FnOnce(&mut engine_ui::Ui<'_>)) {
        let away = UiInput {
            down: self.input.down,
            delta: self.input.delta,
            ..UiInput::default()
        };
        let reached = self.over(rect) || self.engine.is_held() || self.engine.takes_text();
        let input = if reached || self.engine.is_covered() {
            &self.input
        } else {
            &away
        };
        let size = [self.screen.w, self.screen.h];
        let mut part = self.engine.part(&mut self.draw, &self.look, input, size);
        part.at(name, rect.into(), fill);
        self.draw.lend_clip(None);
        if reached && self.engine.cursor() != engine_ui::Cursor::Arrow {
            self.cursor = self.engine.cursor();
        }
    }

    pub fn guest(
        &mut self,
        name: impl Hash,
        rect: Rect,
        (memory, look): (&mut Memory, Look),
        fill: impl FnOnce(&mut engine_ui::Ui<'_>),
    ) {
        let held = self.touch(id(name), rect);
        let (right, bottom) = (self.screen.w - rect.right(), self.screen.h - rect.bottom());
        let look = Look {
            inset: [rect.x, rect.y, right, bottom],
            ..look
        };
        let mut input = UiInput {
            pointer: (held.over || held.down).then_some(self.pointer.at),
            down: held.down,
            scroll: if held.over { self.pointer.scroll } else { 0.0 },
            shift: self.pointer.modifiers.shift,
            delta: self.input.delta,
            ..UiInput::default()
        };
        if self.pressed() && !held.started {
            memory.stop_writing();
        }
        if memory.takes_text() {
            write_in(&mut input, &mut self.pointer.typed, &self.clipboard);
        }
        self.draw.push_clip(rect);
        memory.frame(
            &mut self.draw,
            &look,
            &input,
            [self.screen.w, self.screen.h],
            fill,
        );
        self.draw.lend_clip(None);
        self.draw.pop_clip();
        self.hosting |= memory.takes_text();
        self.moving |= !memory.is_settled();
        if let Some(copied) = memory.copied() {
            self.clipboard.put(&copied);
        }
        if held.over || held.down {
            self.cursor = memory.cursor();
        }
    }

    pub fn glow(&mut self, id: u64, lit: bool) -> f32 {
        self.engine.glow(id, lit, self.input.delta)
    }

    pub fn slide(&mut self, id: u64, on: bool) -> f32 {
        let wanted = f32::from(u8::from(on));
        self.engine.ease(id, wanted, self.input.delta)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Pointer, Rect, Ui};
    use engine_ui::Slide;
    use thrust_platform::{Modifiers, Stroke, Typed};

    struct Stage {
        ui: Ui,
        pointer: Pointer,
        now: f64,
    }

    impl Stage {
        fn new() -> Option<Self> {
            let linux = std::fs::read("/usr/share/fonts/liberation-sans-fonts/LiberationSans-Regular.ttf");
            let font = linux.ok().or_else(thrust_platform::system_font)?;
            let mut ui = Ui::new(&font, None).ok()?;
            ui.clipboard = crate::Clipboard::private();
            Some(Self {
                ui,
                pointer: Pointer::default(),
                now: 0.0,
            })
        }

        fn frame<T>(&mut self, show: impl FnOnce(&mut Ui) -> T) -> T {
            self.now += 0.1;
            self.ui.begin([800, 600], 1.0, self.pointer.clone(), self.now);
            let given = show(&mut self.ui);
            self.ui.end();
            self.pointer.typed.clear();
            given
        }

        fn write(&mut self, typed: Typed, control: bool) {
            let modifiers = Modifiers {
                control,
                ..Modifiers::default()
            };
            self.pointer.typed.push(Stroke { typed, modifiers });
        }
    }

    const AREA: Rect = Rect {
        x: 200.0,
        y: 100.0,
        w: 300.0,
        h: 300.0,
    };

    #[test]
    fn widgets_of_the_engine_live_beside_those_of_the_editor() {
        let Some(mut stage) = Stage::new() else { return };
        let (mut volume, mut name, mut pressed) = (0.0_f32, String::new(), [0; 2]);
        let mut show = |ui: &mut Ui| {
            pressed[0] += usize::from(ui.touch(1, Rect::new(0.0, 0.0, 100.0, 100.0)).clicked);
            ui.engine("settings", AREA, |ui| {
                pressed[1] += usize::from(ui.button("press"));
                ui.slider("volume", &mut volume, &Slide::default());
                ui.field("name", &mut name, 20);
            });
        };
        stage.frame(&mut show);
        for at in [[50.0, 50.0], [300.0, 110.0], [450.0, 145.0], [450.0, 180.0]] {
            stage.pointer.at = at;
            stage.frame(&mut show);
            stage.pointer.down = true;
            stage.frame(&mut show);
            assert!(stage.ui.is_dragging());
            stage.pointer.down = false;
            stage.frame(&mut show);
        }
        assert!(stage.ui.is_typing());
        stage.write(Typed::Text('ю'), false);
        stage.frame(&mut show);
        assert!(
            stage.ui.pointer.typed.is_empty(),
            "the editor does not see these letters"
        );
        stage.write(Typed::Enter, false);
        stage.frame(&mut show);
        stage.frame(&mut show);
        assert!(!stage.ui.is_typing());
        assert_eq!((pressed, name.as_str()), ([1, 1], "ю"));
        assert!(volume > 0.5);
    }

    #[test]
    fn a_menu_as_a_guest_takes_only_what_is_meant_for_it() {
        let Some(mut stage) = Stage::new() else { return };
        let mut memory = engine_ui::Memory::default();
        let (mut name, mut outside) = (String::new(), 0);
        let mut show = |ui: &mut Ui| {
            let look = engine_ui::Look::default();
            ui.guest("menu", AREA, (&mut memory, look), |ui| {
                ui.shade();
                ui.panel("p", engine_ui::Place::Middle, 280.0, |ui| {
                    ui.field("", &mut name, 20);
                });
            });
            outside += usize::from(ui.touch(1, Rect::new(0.0, 0.0, 100.0, 100.0)).clicked);
        };
        for at in [[50.0, 50.0], [350.0, 250.0]] {
            stage.pointer.at = at;
            stage.frame(&mut show);
            stage.pointer.down = true;
            stage.frame(&mut show);
            stage.pointer.down = false;
            stage.frame(&mut show);
        }
        assert!(stage.ui.is_typing());
        stage.write(Typed::Text('я'), false);
        stage.frame(&mut show);
        stage.pointer.at = [50.0, 50.0];
        stage.pointer.down = true;
        stage.frame(&mut show);
        stage.pointer.down = false;
        stage.frame(&mut show);
        stage.frame(&mut show);
        assert!(!stage.ui.is_typing() && !stage.ui.blocked());
        assert_eq!((name.as_str(), outside), ("я", 2));
    }

    #[test]
    fn a_cover_keeps_the_pointer_from_widgets_of_the_engine() {
        let Some(mut stage) = Stage::new() else { return };
        let mut pressed = false;
        let mut show = |ui: &mut Ui| {
            ui.covers.push(AREA);
            ui.engine("settings", AREA, |ui| pressed |= ui.button("press"));
        };
        stage.pointer.at = [300.0, 110.0];
        stage.frame(&mut show);
        for down in [true, false, false] {
            stage.pointer.down = down;
            stage.frame(&mut show);
        }
        assert!(!pressed);
    }

    #[test]
    fn a_field_is_edited_by_words_and_by_the_mouse() {
        let Some(mut stage) = Stage::new() else { return };
        let place = Rect::new(10.0, 10.0, 300.0, 28.0);
        let show = |ui: &mut Ui| ui.text_field("name", place, "one two", "");
        stage.frame(|ui| ui.focus("name", "one two"));
        stage.write(Typed::End, false);
        stage.write(Typed::Backspace, true);
        assert_eq!(stage.frame(show), None);
        assert_eq!(stage.ui.typed_in("name"), Some("one "));
        stage.pointer.at = [15.0, 24.0];
        stage.pointer.down = true;
        stage.frame(show);
        stage.pointer.at = [200.0, 24.0];
        stage.frame(show);
        stage.pointer.down = false;
        stage.write(Typed::Text('x'), false);
        stage.frame(show);
        assert_eq!(stage.ui.typed_in("name"), Some("x"));
        stage.write(Typed::Shortcut('z'), true);
        stage.write(Typed::Enter, false);
        assert_eq!(stage.frame(show).as_deref(), Some("one "));
    }
}

use crate::clipboard::Clipboard;
use crate::draw::Draw;
use crate::fingers::{Finger, Fingers, Surface, View};
use crate::rect::Rect;
use crate::theme::{Theme, with_alpha};
use engine_ui::{Cursor, Draft, Look, Memory, UiInput};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use thrust_core::Result;
use thrust_platform::{Modifiers, Stroke, Typed};

const DOUBLE: f64 = 0.35;
const GRIP: f32 = 9.0;
const WHEEL: f32 = 48.0;
const ENGINE_ROWS: f32 = 1.5;
const FINGER: f32 = 2.2;
const CIRCLE: usize = 32;
const BAR: u64 = 0x5bd1_e995_0b4a_7c15;

pub fn id(name: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    name.hash(&mut hasher);
    hasher.finish().max(1)
}

#[derive(Clone, Default, Debug)]
pub struct Pointer {
    pub at: [f32; 2],
    pub down: bool,
    pub right: bool,
    pub middle: bool,
    pub scroll: f32,
    pub modifiers: Modifiers,
    pub typed: Vec<Stroke>,
    pub fingers: Vec<Finger>,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Held {
    pub over: bool,
    pub down: bool,
    pub started: bool,
    pub clicked: bool,
    pub doubled: bool,
    pub moved: [f32; 2],
}

pub(crate) struct Typing {
    pub id: u64,
    pub draft: Draft,
}

pub struct Ui {
    pub draw: Draw,
    pub screen: Rect,
    pub pointer: Pointer,
    pub clipboard: Clipboard,
    pub cursor: Cursor,
    pub(crate) typing: Option<Typing>,
    pub covers: Vec<Rect>,
    pub(crate) sheets: HashMap<u64, Rect>,
    pub(crate) scrolls: HashMap<u64, f32>,
    pub(crate) engine: Memory,
    pub(crate) input: UiInput,
    pub(crate) look: Look,
    pub(crate) hosting: bool,
    pub(crate) hosted: bool,
    pub(crate) moving: bool,
    fingers: Fingers,
    surface: Surface,
    before: Pointer,
    travelled: bool,
    pressed_at: [f32; 2],
    right_at: [f32; 2],
    right_travelled: bool,
    last_click: (u64, f64),
    now: f64,
    modal: Option<Rect>,
    next_modal: Option<Rect>,
    inside_modal: bool,
    pub tip: Option<(Rect, String)>,
    pub(crate) resting: Option<(u64, f64)>,
}

impl Ui {
    pub fn new(font: &[u8], mono: Option<&[u8]>) -> Result<Self> {
        Ok(Self {
            draw: Draw::new(font, mono)?,
            screen: Rect::default(),
            pointer: Pointer::default(),
            clipboard: Clipboard::default(),
            cursor: Cursor::Arrow,
            typing: None,
            covers: Vec::new(),
            sheets: HashMap::new(),
            scrolls: HashMap::new(),
            engine: Memory::default(),
            input: UiInput::default(),
            look: Look::default(),
            hosting: false,
            hosted: false,
            moving: false,
            fingers: Fingers::default(),
            surface: Surface::default(),
            before: Pointer::default(),
            travelled: false,
            pressed_at: [0.0; 2],
            right_at: [0.0; 2],
            right_travelled: false,
            last_click: (0, -1.0),
            now: 0.0,
            modal: None,
            next_modal: None,
            inside_modal: false,
            tip: None,
            resting: None,
        })
    }

    pub fn begin(&mut self, size: [u32; 2], scale: f32, mut pointer: Pointer, now: f64) {
        self.screen = Rect::new(0.0, 0.0, size[0] as f32 / scale, size[1] as f32 / scale);
        self.draw.begin(self.screen, scale);
        if self.engine.is_covered() {
            self.surface.views.push(View {
                place: self.screen,
                step: self.look.row * ENGINE_ROWS,
                long: true,
            });
        }
        let touching = std::mem::take(&mut pointer.fingers);
        self.fingers.read(&touching, &self.surface, &mut pointer, now);
        self.surface.clear();
        self.before = std::mem::replace(&mut self.pointer, pointer);
        self.wake(now - self.now);
        self.hosted = std::mem::take(&mut self.hosting);
        self.moving = false;
        self.now = now;
        self.modal = self.next_modal.take();
        self.inside_modal = false;
        self.tip = None;
        self.cursor = Cursor::Arrow;
        self.covers.clear();
        if self.pressed() {
            self.pressed_at = self.pointer.at;
            self.travelled = false;
        }
        if self.right_pressed() {
            self.right_at = self.pointer.at;
            self.right_travelled = false;
        }
        let [x, y] = self.right_at;
        self.right_travelled |= (self.pointer.at[0] - x).hypot(self.pointer.at[1] - y) > 4.0;
        let [x, y] = self.pressed_at;
        if (self.pointer.at[0] - x).abs() + (self.pointer.at[1] - y).abs() > 4.0 {
            self.travelled = true;
        }
    }

    pub fn uses_fingers(&self) -> bool {
        self.fingers.is_used()
    }

    pub fn follows_fingers(&self) -> bool {
        self.fingers.is_busy()
    }

    pub fn reach(&self) -> f32 {
        if self.uses_fingers() { FINGER } else { 1.0 }
    }

    pub fn offer_scene(&mut self, rect: Rect, empty: bool) {
        if !self.blocked() {
            (self.surface.scene, self.surface.empty) = (Some(rect), empty);
        }
    }

    pub fn offer_game(&mut self, rect: Rect) {
        if !self.blocked() {
            self.surface.direct = Some(rect);
        }
    }

    fn show_hold(&mut self) {
        if let Some((at, part)) = self.fingers.held() {
            let ink = if part < 1.0 {
                Theme::soft()
            } else {
                Theme::accent()
            };
            self.draw.lift(true);
            self.draw.push_clip(self.screen);
            let points: Vec<_> = (0..=CIRCLE)
                .map(|step| (step as f32 / CIRCLE as f32 * std::f32::consts::TAU).sin_cos())
                .map(|(y, x)| [at[0] + x * 30.0 * part, at[1] + y * 30.0 * part])
                .collect();
            self.draw.path(&points, 3.0, ink);
            self.draw.pop_clip();
            self.draw.lift(false);
        }
    }

    pub fn end(&mut self) {
        self.show_hold();
        self.rest();
        self.draw.finish();
    }

    pub fn pressed(&self) -> bool {
        self.pointer.down && !self.before.down
    }

    pub fn right_pressed(&self) -> bool {
        self.pointer.right && !self.before.right
    }

    pub fn middle_pressed(&self) -> bool {
        self.pointer.middle && !self.before.middle
    }

    pub fn released(&self) -> bool {
        !self.pointer.down && self.before.down
    }

    pub fn right_clicked(&self) -> bool {
        !self.pointer.right && self.before.right && !self.right_travelled
    }

    pub fn movement(&self) -> [f32; 2] {
        [
            self.pointer.at[0] - self.before.at[0],
            self.pointer.at[1] - self.before.at[1],
        ]
    }

    pub fn is_typing(&self) -> bool {
        self.typing.is_some() || self.engine.takes_text() || self.hosted || self.hosting
    }

    pub fn is_dragging(&self) -> bool {
        self.engine.is_held()
    }

    pub fn pressed_place(&self) -> [f32; 2] {
        self.pressed_at
    }

    pub fn travelled(&self) -> bool {
        self.travelled
    }

    pub fn now(&self) -> f64 {
        self.now
    }

    pub fn stop_typing(&mut self) {
        self.typing = None;
        self.engine.stop_writing();
    }

    pub fn open_modal(&mut self, rect: Rect) {
        self.tip = None;
        self.next_modal = Some(rect);
        self.inside_modal = true;
        self.draw.lift(true);
        self.draw.push_clip(self.screen);
    }

    pub fn close_modal(&mut self) {
        self.draw.pop_clip();
        self.draw.lift(false);
        self.inside_modal = false;
    }

    pub fn blocked(&self) -> bool {
        self.modal.is_some() && !self.inside_modal || self.engine.is_covered()
    }

    pub fn over(&self, rect: Rect) -> bool {
        let at = self.pointer.at;
        let covered = !self.inside_modal && self.covers.iter().any(|cover| cover.contains(at));
        !self.blocked() && !covered && rect.contains(at) && self.draw.clip().contains(at)
    }

    pub fn touch(&mut self, id: u64, rect: Rect) -> Held {
        let over = self.over(rect);
        let free = !self.engine.is_held();
        if self.uses_fingers() && !self.blocked() {
            let [x, y] = rect.center();
            let covered = !self.inside_modal && self.covers.iter().any(|cover| cover.contains([x, y]));
            if !covered && self.draw.clip().contains([x, y]) {
                self.surface.targets.push(rect);
            }
        }
        let touch = self.engine.feel(id, over, &self.input);
        let mut held = Held {
            over: over && (free || touch.hovered),
            down: touch.held,
            started: touch.pressed,
            clicked: touch.clicked,
            ..Held::default()
        };
        if held.down || held.clicked {
            held.moved = self.movement();
        }
        if held.clicked {
            held.doubled = self.last_click.0 == id && self.now - self.last_click.1 < DOUBLE;
            self.last_click = (id, self.now);
        }
        held
    }

    pub fn take(&mut self, wanted: Typed) -> bool {
        let found = self
            .pointer
            .typed
            .iter()
            .position(|stroke| stroke.typed == wanted);
        found.map(|index| self.pointer.typed.remove(index)).is_some()
    }

    pub fn take_shortcut(&mut self, letter: char, shift: bool) -> bool {
        let found = self.pointer.typed.iter().position(|stroke| {
            let modifiers = stroke.modifiers;
            stroke.typed == Typed::Shortcut(letter) && modifiers.control && modifiers.shift == shift
        });
        found.map(|index| self.pointer.typed.remove(index)).is_some()
    }

    pub fn scroll(&mut self, name: impl Hash, view: Rect, content: f32) -> f32 {
        self.roll(id(name), view, content, false)
    }

    pub fn scrolled(&self, name: impl Hash) -> f32 {
        self.scrolls.get(&id(name)).copied().unwrap_or(0.0)
    }

    pub fn scroll_to(&mut self, name: impl Hash, place: f32) {
        self.scrolls.insert(id(name), place);
    }

    pub fn scroll_from_end(&mut self, name: impl Hash, view: Rect, content: f32) -> f32 {
        self.roll(id(name), view, content, true)
    }

    fn roll(&mut self, id: u64, view: Rect, content: f32, from_end: bool) -> f32 {
        let most = (content - view.h).max(0.0);
        if !self.blocked() {
            self.surface.views.push(View {
                place: view,
                step: WHEEL,
                long: most > 0.0,
            });
        }
        let turned = if self.over(view) {
            self.pointer.scroll * WHEEL
        } else {
            0.0
        };
        let height = (view.h * view.h / content.max(1.0)).max(24.0).min(view.h);
        let free = (view.h - height).max(1.0);
        let mut grip = Held::default();
        if most > 0.0 {
            let own = Rect::new(view.right() - GRIP, view.y, GRIP, view.h);
            grip = self.touch(id ^ BAR, own);
        }
        let at = self.pointer.at[1] - view.y;
        let moved = if grip.started || grip.down {
            grip.moved[1]
        } else {
            0.0
        };
        let place = self.scrolls.entry(id).or_insert(0.0);
        if grip.started {
            let shown = if from_end { most - *place } else { *place };
            let top = free * shown / most;
            if at < top || at > top + height {
                let wanted = ((at - height * 0.5) / free).clamp(0.0, 1.0) * most;
                *place = if from_end { most - wanted } else { wanted };
            }
        } else if grip.down {
            let step = moved * most / free;
            *place += if from_end { -step } else { step };
        }
        let turned = if from_end { -turned } else { turned };
        *place = (*place - turned).clamp(0.0, most);
        let place = if from_end { most - *place } else { *place };
        if most > 0.0 {
            let top = view.y + free * place / most;
            let held = grip.over || grip.down;
            let wide = if held { 6.0 } else { 3.0 };
            let bar = Rect::new(view.right() - 2.0 - wide, top, wide, height);
            let ink = if held { 110 } else { 50 };
            self.draw.fill(bar, wide * 0.5, with_alpha(Theme::text(), ink));
        }
        place
    }
}

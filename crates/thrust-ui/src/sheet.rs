use crate::rect::Rect;
use crate::theme::{Theme, with_alpha};
use crate::ui::{Ui, id};
use std::hash::Hash;

const EDGE: f32 = 6.0;
const CORNER: f32 = 14.0;
const KEPT: f32 = 60.0;

impl Ui {
    pub fn stretch(&mut self, name: impl Hash + Copy, rect: &mut Rect, least: [f32; 2]) {
        let own = *rect;
        let (right, bottom) = (own.right() - EDGE, own.bottom() - EDGE);
        let corner = |x: f32, y: f32| Rect::new(x, y, CORNER, CORNER);
        let (far, low) = (own.right() - CORNER, own.bottom() - CORNER);
        let zones = [
            (corner(own.x, low), [-1, 1]),
            (corner(far, low), [1, 1]),
            (Rect::new(own.x, own.y, EDGE, own.h), [-1, 0]),
            (Rect::new(right, own.y, EDGE, own.h), [1, 0]),
            (Rect::new(own.x, bottom, own.w, EDGE), [0, 1]),
            (Rect::new(own.x, own.y, own.w, 3.0), [0, -1]),
        ];
        for (index, (zone, [across, along])) in zones.into_iter().enumerate() {
            let held = self.touch(id((name, "stretch", index)), zone);
            if held.over || held.down {
                let shown = zone.overlap(&own);
                self.draw.fill(shown, 3.0, with_alpha(Theme::accent(), 130));
            }
            if !held.down {
                continue;
            }
            let [x, y] = held.moved;
            let wide = (own.w + x * across as f32).max(least[0]);
            let high = (own.h + y * along as f32).max(least[1]);
            if across < 0 {
                rect.x += own.w - wide;
            }
            if along < 0 {
                rect.y += own.h - high;
            }
            (rect.w, rect.h) = (wide, high);
        }
    }

    pub fn carry(&mut self, name: impl Hash, head: Rect, rect: &mut Rect) {
        let held = self.touch(id(name), head);
        if held.down {
            rect.x += held.moved[0];
            rect.y += held.moved[1];
        }
        self.keep_near(rect);
    }

    fn keep_near(&self, rect: &mut Rect) {
        let screen = self.screen;
        rect.w = rect.w.min(screen.w.max(KEPT));
        rect.h = rect.h.min(screen.h.max(KEPT));
        rect.x = rect.x.clamp(KEPT - rect.w, (screen.w - KEPT).max(0.0));
        rect.y = rect.y.clamp(0.0, (screen.h - KEPT).max(0.0));
    }

    pub fn sheet(&mut self, name: impl Hash + Copy, usual: Rect, least: [f32; 2]) -> Rect {
        let own = id(name);
        let mut rect = self.sheets.get(&own).copied().unwrap_or(usual);
        let before = rect;
        self.stretch(name, &mut rect, least);
        self.keep_near(&mut rect);
        if rect != before {
            self.sheets.insert(own, rect);
        }
        rect
    }

    pub fn sheet_now(&self, name: impl Hash, usual: Rect) -> Rect {
        self.sheets.get(&id(name)).copied().unwrap_or(usual)
    }

    pub fn grip(&mut self, name: impl Hash + Copy, head: Rect, mut rect: Rect) {
        let before = rect;
        self.carry((name, "grip"), head, &mut rect);
        if rect != before {
            self.sheets.insert(id(name), rect);
        }
    }
}

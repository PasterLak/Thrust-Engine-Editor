use super::canvas::Canvas;
use thrust_play_build::blocks::{Slot, Type};
use thrust_ui::{Color, Rect, mix};

const TOOTH: [f32; 2] = [14.0, 34.0];
const SLOPE: f32 = 4.0;
pub const DEEP: f32 = 4.0;
const CORNER: f32 = 6.0;
const ROUNDEST: f32 = 18.0;
const SHARPEST: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Round,
    Point,
    Soft,
}

pub fn shape_of(kind: Type) -> Shape {
    match kind {
        Type::Number => Shape::Round,
        Type::Flag => Shape::Point,
        Type::Text | Type::List => Shape::Soft,
    }
}

pub fn shape_of_slot(slot: Slot) -> Shape {
    match slot {
        Slot::Number(_) => Shape::Round,
        Slot::Flag => Shape::Point,
        _ => Shape::Soft,
    }
}

pub fn edge_of(ink: Color) -> Color {
    mix(ink, [0, 0, 0, 255], 0.35)
}

impl Canvas<'_> {
    pub fn sharp(&self, rect: Rect) -> f32 {
        (rect.h * 0.5).min(SHARPEST * self.zoom)
    }

    fn round(&self, rect: Rect, shape: Shape) -> f32 {
        match shape {
            Shape::Round => (rect.h * 0.5).min(ROUNDEST * self.zoom),
            Shape::Point => 0.0,
            Shape::Soft => CORNER * self.zoom,
        }
    }

    pub fn fill_shape(&mut self, rect: Rect, shape: Shape, ink: Color) {
        if shape != Shape::Point {
            let radius = self.round(rect, shape);
            self.ui.draw.fill(rect, radius, ink);
            return;
        }
        let side = self.sharp(rect);
        let middle = rect.center()[1];
        let (left, right) = (rect.x + side, rect.right() - side);
        let inner = Rect::new(left, rect.y, (right - left).max(0.0), rect.h);
        self.ui.draw.fill(inner, 0.0, ink);
        for (tip, base) in [(rect.x, left + 0.5), (rect.right(), right - 0.5)] {
            let corners = [[tip, middle], [base, rect.y], [base, rect.bottom()]];
            self.ui.draw.triangle(corners, ink);
        }
    }

    pub fn frame_shape(&mut self, rect: Rect, shape: Shape, width: f32, ink: Color) {
        if shape != Shape::Point {
            let radius = self.round(rect, shape);
            self.ui.draw.frame(rect, radius, width, ink);
            return;
        }
        let side = self.sharp(rect);
        let middle = rect.center()[1];
        let (left, right) = (rect.x + side, rect.right() - side);
        let path = [
            [rect.x, middle],
            [left, rect.y],
            [right, rect.y],
            [rect.right(), middle],
            [right, rect.bottom()],
            [left, rect.bottom()],
            [rect.x, middle],
        ];
        self.ui.draw.path(&path, width, ink);
    }

    pub fn tooth(&mut self, x: f32, y: f32, ink: Color, edge: Option<Color>) {
        let [from, to] = TOOTH.map(|side| x + side);
        let high = y - 1.0;
        let corners = [
            [from, high],
            [from + SLOPE, y + DEEP],
            [to - SLOPE, y + DEEP],
            [to, high],
        ];
        let [a, b, c, d] = corners.map(|corner| self.point(corner));
        let inner = Rect::new(b[0], a[1], c[0] - b[0], b[1] - a[1]);
        self.ui.draw.fill(inner, 0.0, ink);
        self.ui.draw.triangle([a, b, [b[0] + 0.5, a[1]]], ink);
        self.ui.draw.triangle([d, c, [c[0] - 0.5, d[1]]], ink);
        if let Some(edge) = edge {
            let path = [
                [from, y],
                [from + SLOPE, y + DEEP],
                [to - SLOPE, y + DEEP],
                [to, y],
            ];
            let path = path.map(|corner| self.point(corner));
            self.ui.draw.path(&path, 1.0, edge);
        }
    }
}

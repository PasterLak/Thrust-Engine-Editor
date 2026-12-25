#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x,
            y,
            w: w.max(0.0),
            h: h.max(0.0),
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> [f32; 2] {
        [self.x + self.w * 0.5, self.y + self.h * 0.5]
    }

    pub fn contains(&self, [x, y]: [f32; 2]) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn inset(&self, x: f32, y: f32) -> Self {
        Self::new(self.x + x, self.y + y, self.w - x * 2.0, self.h - y * 2.0)
    }

    pub fn overlap(&self, other: &Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        Self::new(
            x,
            y,
            self.right().min(other.right()) - x,
            self.bottom().min(other.bottom()) - y,
        )
    }

    pub fn take_top(&mut self, height: f32) -> Self {
        let height = height.min(self.h);
        let part = Self::new(self.x, self.y, self.w, height);
        *self = Self::new(self.x, self.y + height, self.w, self.h - height);
        part
    }

    pub fn take_bottom(&mut self, height: f32) -> Self {
        let height = height.min(self.h);
        self.h -= height;
        Self::new(self.x, self.bottom(), self.w, height)
    }

    pub fn take_left(&mut self, width: f32) -> Self {
        let width = width.min(self.w);
        let part = Self::new(self.x, self.y, width, self.h);
        *self = Self::new(self.x + width, self.y, self.w - width, self.h);
        part
    }

    pub fn take_right(&mut self, width: f32) -> Self {
        let width = width.min(self.w);
        self.w -= width;
        Self::new(self.right(), self.y, width, self.h)
    }

    pub fn middle(&self, w: f32, h: f32) -> Self {
        let [x, y] = self.center();
        Self::new(x - w * 0.5, y - h * 0.5, w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_never_lose_or_invent_space() {
        let mut rest = Rect::new(10.0, 20.0, 100.0, 50.0);
        let right = rest.take_right(30.0);
        let top = rest.take_top(500.0);
        assert_eq!(right, Rect::new(80.0, 20.0, 30.0, 50.0));
        assert_eq!(top, Rect::new(10.0, 20.0, 70.0, 50.0));
        assert_eq!(rest.h, 0.0);
    }
}

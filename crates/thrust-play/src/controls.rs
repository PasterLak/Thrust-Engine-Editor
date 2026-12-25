use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::Resource;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Button {
    Forward,
    Back,
    Left,
    Right,
    Jump,
    Down,
    Run,
    Use,
    Fire,
    Aim,
    Accept,
    Cancel,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Controls {
    held: u32,
    pressed: u32,
    pub look: Vec2,
    pub point: Vec2,
    pub middle: Vec2,
    pub half: Vec2,
}
impl Resource for Controls {}
thrust_reflect::reflect!(struct Controls { held, pressed, look, point, middle, half });

impl Controls {
    pub fn feed(&mut self, held: u32, look: Vec2) {
        self.pressed |= held & !self.held;
        self.held = held;
        self.look += look;
    }

    pub fn settle(&mut self) {
        self.pressed = 0;
        self.look = Vec2::ZERO;
    }

    pub fn held(&self, button: Button) -> bool {
        self.held & (1 << button as u32) != 0
    }

    pub fn pressed(&self, button: Button) -> bool {
        self.pressed & (1 << button as u32) != 0
    }

    pub fn walk(&self) -> Vec3 {
        let axis = |low, high| f32::from(u8::from(self.held(high))) - f32::from(u8::from(self.held(low)));
        let way = Vec3::new(
            axis(Button::Left, Button::Right),
            0.0,
            axis(Button::Forward, Button::Back),
        );
        way.clamp_length_max(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_lasts_until_a_step_has_seen_it() {
        let mut controls = Controls::default();
        controls.feed(1 << Button::Jump as u32, Vec2::ZERO);
        controls.feed(1 << Button::Jump as u32, Vec2::ZERO);
        assert!(controls.pressed(Button::Jump));
        controls.settle();
        assert!(!controls.pressed(Button::Jump) && controls.held(Button::Jump));
    }
}

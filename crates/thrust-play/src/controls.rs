use crate::binds::{hashed, key_number};
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::{Entity, Resource};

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
    Click = 31,
}

const LOOKING: f32 = 1500.0;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Controls {
    held: u32,
    pressed: u32,
    pub look: Vec2,
    pub wheel: f32,
    pub stick: Vec2,
    pub right_stick: Vec2,
    pub point: Vec2,
    pub middle: Vec2,
    pub half: Vec2,
    pub aimed: Option<Entity>,
    pub fingers: bool,
    names: [u32; 32],
    released: u32,
    keys: [u32; 4],
    keys_pressed: [u32; 4],
    keys_released: [u32; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stroke {
    Held,
    Pressed,
    Released,
}

impl Resource for Controls {}
thrust_reflect::reflect!(struct Controls { held, pressed, look, wheel, stick, right_stick, point, middle, half, aimed, fingers, names, released, keys, keys_pressed, keys_released });

impl Controls {
    pub fn still_held(&self) -> Self {
        Self {
            held: self.held,
            keys: self.keys,
            names: self.names,
            fingers: self.fingers,
            ..Self::default()
        }
    }

    pub fn feed(&mut self, held: u32, look: Vec2) {
        self.pressed |= held & !self.held;
        self.released |= self.held & !held;
        self.held = held;
        self.look += look;
    }

    pub fn look_around(&mut self, delta: f32) {
        let stick = self.right_stick.clamp_length_max(1.0);
        self.look += Vec2::new(stick.x, -stick.y) * stick.length() * LOOKING * delta;
    }

    pub fn feed_keys(&mut self, down: [u32; 4]) {
        for (part, down) in down.into_iter().enumerate() {
            self.keys_pressed[part] |= down & !self.keys[part];
            self.keys_released[part] |= self.keys[part] & !down;
        }
        self.keys = down;
    }

    pub fn button(&self, button: Button, stroke: Stroke) -> bool {
        self.own(stroke) & (1 << button as u32) != 0
    }

    pub fn key(&self, name: &str, stroke: Stroke) -> bool {
        let keys = match stroke {
            Stroke::Held => self.keys,
            Stroke::Pressed => self.keys_pressed,
            Stroke::Released => self.keys_released,
        };
        if name == "any key" {
            return self.own(stroke) != 0 || keys != [0; 4];
        }
        match self.bit(name) {
            0 => key_number(name).is_some_and(|number| keys[number / 32] & (1 << (number % 32)) != 0),
            bit => self.own(stroke) & bit != 0,
        }
    }

    fn own(&self, stroke: Stroke) -> u32 {
        match stroke {
            Stroke::Held => self.held,
            Stroke::Pressed => self.pressed,
            Stroke::Released => self.released,
        }
    }

    pub fn settle(&mut self) {
        self.pressed = 0;
        self.released = 0;
        (self.keys_pressed, self.keys_released) = ([0; 4], [0; 4]);
        self.look = Vec2::ZERO;
        self.wheel = 0.0;
    }

    pub fn held(&self, button: Button) -> bool {
        self.held & (1 << button as u32) != 0
    }

    pub fn pressed(&self, button: Button) -> bool {
        self.pressed & (1 << button as u32) != 0
    }

    pub fn names(&self) -> [u32; 32] {
        self.names
    }

    pub fn name(&mut self, names: [u32; 32]) {
        self.names = names;
    }

    fn bit(&self, action: &str) -> u32 {
        let wanted = hashed(action);
        let place = self.names.iter().position(|name| *name == wanted);
        place.map_or(0, |place| 1 << place)
    }

    pub fn does(&self, action: &str) -> bool {
        self.held & self.bit(action) != 0
    }

    pub fn did(&self, action: &str) -> bool {
        self.pressed & self.bit(action) != 0
    }

    pub fn again(&mut self, button: Button) {
        self.pressed |= 1 << button as u32;
    }

    pub fn walk(&self) -> Vec3 {
        let axis = |low, high| f32::from(u8::from(self.held(high))) - f32::from(u8::from(self.held(low)));
        let way = Vec3::new(
            axis(Button::Left, Button::Right),
            0.0,
            axis(Button::Forward, Button::Back),
        );
        let way = if way == Vec3::ZERO {
            Vec3::new(self.stick.x, 0.0, -self.stick.y)
        } else {
            way
        };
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

    #[test]
    fn a_key_held_through_a_change_of_scene_is_not_pressed_again() {
        let mut controls = Controls::default();
        let keys = crate::Binds::default().down(&["R"]);
        controls.feed(1 << Button::Jump as u32, Vec2::ONE);
        controls.feed_keys(keys);
        let mut next = controls.still_held();
        assert_eq!(next.look, Vec2::ZERO);
        for _ in 0..2 {
            next.feed(1 << Button::Jump as u32, Vec2::ZERO);
            next.feed_keys(keys);
            assert!(!next.pressed(Button::Jump) && next.held(Button::Jump));
            assert!(!next.key("R", Stroke::Pressed) && next.key("R", Stroke::Held));
        }
    }

    #[test]
    fn the_right_stick_looks_around_like_a_mouse_and_gently_near_its_middle() {
        let mut controls = Controls {
            right_stick: Vec2::new(0.0, 1.0),
            ..Controls::default()
        };
        controls.look_around(0.1);
        assert_eq!(controls.look, Vec2::new(0.0, -150.0));
        controls.settle();
        controls.right_stick = Vec2::new(0.5, 0.0);
        controls.look_around(0.1);
        assert_eq!(controls.look, Vec2::new(37.5, 0.0));
    }

    #[test]
    fn a_stick_walks_as_fast_as_it_is_pushed_and_keys_come_first() {
        let mut controls = Controls::default();
        controls.feed(1 << Button::Forward as u32, Vec2::ZERO);
        assert_eq!(controls.walk(), Vec3::NEG_Z);
        controls.stick = Vec2::new(0.0, -0.4);
        assert_eq!(controls.walk(), Vec3::NEG_Z);
        controls.feed(0, Vec2::ZERO);
        assert_eq!(controls.walk(), Vec3::Z * 0.4);
        controls.stick = Vec2::new(3.0, 4.0);
        assert!((controls.walk() - Vec3::new(0.6, 0.0, -0.8)).length() < 1e-5);
    }

    #[test]
    fn every_key_tells_when_it_goes_down_and_up() {
        let mut controls = Controls::default();
        let down = crate::Binds::default().down(&["K", "North"]);
        controls.feed_keys(down);
        let told = |controls: &Controls, name| {
            [Stroke::Held, Stroke::Pressed, Stroke::Released].map(|stroke| controls.key(name, stroke))
        };
        assert_eq!(told(&controls, "K"), [true, true, false]);
        assert_eq!(told(&controls, "north"), [true, true, false]);
        assert_eq!(told(&controls, "J"), [false; 3]);
        controls.settle();
        controls.feed_keys([0; 4]);
        assert_eq!(told(&controls, "K"), [false, false, true]);
        assert_eq!(told(&controls, "any key"), [false, false, true]);
    }
}

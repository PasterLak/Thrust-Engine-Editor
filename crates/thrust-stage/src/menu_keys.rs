use crate::session::{STEP, Session};
use crate::widgets::all;
use thrust_core::Result;
use thrust_core::math::Vec2;
use thrust_play::{Button, Controls, Menu, Stroke};

const WAYS: [Button; 4] = [Button::Forward, Button::Back, Button::Left, Button::Right];
const FIRST: f32 = 0.4;
const NEXT: f32 = 0.09;

#[derive(Default)]
pub struct Repeats([f32; WAYS.len()]);

impl Repeats {
    fn due(&mut self, controls: &Controls) -> Vec<Button> {
        let mut due = Vec::new();
        for (wait, way) in self.0.iter_mut().zip(WAYS) {
            if controls.pressed(way) || !controls.held(way) {
                *wait = FIRST;
                continue;
            }
            *wait -= STEP;
            if *wait <= 0.0 {
                *wait = NEXT;
                due.push(way);
            }
        }
        due
    }
}

impl Session {
    pub fn lean(&mut self, [x, y, right, up]: [f32; 4]) {
        if let Some(mut controls) = self.world.resource_mut::<Controls>() {
            controls.stick = Vec2::new(x, y);
            controls.right_stick = Vec2::new(right, up);
        }
    }

    pub(crate) fn repeat_keys(&mut self) -> Result<()> {
        let menus = all::<Menu>(&mut self.world)?;
        let keyed = |menu: &Menu| menu.open && menu.by_key;
        let open = menus
            .iter()
            .any(|menu| self.world.get::<Menu>(*menu).is_some_and(|menu| menu.open));
        let leaves = menus
            .iter()
            .any(|menu| self.world.get::<Menu>(*menu).is_some_and(keyed));
        let mut repeats = std::mem::take(&mut self.repeats);
        if let Some(mut controls) = self.world.resource_mut::<Controls>().filter(|_| open) {
            for way in repeats.due(&controls) {
                controls.again(way);
            }
            if leaves && controls.key("East", Stroke::Pressed) {
                controls.again(Button::Cancel);
            }
        }
        self.repeats = repeats;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_way_repeats_after_a_while() {
        let mut controls = Controls::default();
        let mut repeats = Repeats::default();
        controls.feed(1 << Button::Back as u32, Vec2::ZERO);
        assert!(repeats.due(&controls).is_empty());
        controls.settle();
        let count = (0..60).map(|_| repeats.due(&controls).len()).sum::<usize>();
        assert!((6..=8).contains(&count), "{count}");
        controls.feed(0, Vec2::ZERO);
        assert!(repeats.due(&controls).is_empty());
    }
}

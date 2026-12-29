use crate::ui::Ui;
use std::collections::HashMap;

const QUICK: f32 = 14.0;
const LONGEST: f64 = 0.034;

#[derive(Default)]
pub(crate) struct Glows {
    known: HashMap<u64, (f32, bool)>,
    step: f32,
    moving: bool,
}

impl Glows {
    pub fn begin(&mut self, passed: f64) {
        self.known.retain(|_, (_, seen)| std::mem::take(seen));
        self.step = 1.0 - (-QUICK * passed.clamp(0.0, LONGEST) as f32).exp();
        self.moving = false;
    }

    pub fn is_moving(&self) -> bool {
        self.moving
    }

    fn toward(&mut self, id: u64, first: f32, wanted: f32) -> f32 {
        let (value, seen) = self.known.entry(id).or_insert((first, false));
        if !*seen {
            *value += (wanted - *value) * self.step;
            if (wanted - *value).abs() < 0.02 {
                *value = wanted;
            }
        }
        *seen = true;
        self.moving |= *value != wanted;
        *value
    }
}

impl Ui {
    pub fn glow(&mut self, id: u64, lit: bool) -> f32 {
        if !lit && !self.glows.known.contains_key(&id) {
            return 0.0;
        }
        let value = self.glows.toward(id, 0.0, f32::from(u8::from(lit)));
        if value == 0.0 {
            self.glows.known.remove(&id);
        }
        value
    }

    pub fn slide(&mut self, id: u64, on: bool) -> f32 {
        let wanted = f32::from(u8::from(on));
        self.glows.toward(id, wanted, wanted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_comes_goes_and_comes_to_rest() {
        let mut glows = Glows::default();
        let mut run = |wanted: f32| {
            let mut values = Vec::new();
            for _ in 0..40 {
                glows.begin(0.016);
                values.push(glows.toward(7, 0.0, wanted));
            }
            assert!(!glows.is_moving());
            values
        };
        let up = run(1.0);
        assert!(up[0] > 0.0 && up[0] < 0.5 && up.is_sorted());
        assert_eq!(up.last(), Some(&1.0));
        assert_eq!(run(0.0).last(), Some(&0.0));
    }

    #[test]
    fn what_is_gone_is_forgotten() {
        let mut glows = Glows::default();
        glows.begin(0.016);
        glows.toward(7, 0.0, 1.0);
        assert!(glows.is_moving());
        glows.begin(0.016);
        glows.begin(0.016);
        assert!(!glows.is_moving() && glows.known.is_empty());
    }
}

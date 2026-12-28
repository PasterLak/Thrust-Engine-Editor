use crate::{part, resource};
use thrust_core::math::{Vec2, Vec3};
use thrust_reflect::reflect;

const MOST: usize = 64;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Print {
    pub place: Vec3,
    pub heading: Vec2,
    pub left: bool,
    pub wet: f32,
}
reflect!(struct Print { place, heading, left, wet });

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Splash {
    pub place: Vec3,
    pub drift: Vec2,
    pub strength: f32,
}
reflect!(struct Splash { place, drift, strength });

pub struct Marks {
    pub prints: Vec<Print>,
    pub splashes: Vec<Splash>,
    pub feet: Vec3,
    pub stands: bool,
}
resource!(Marks {
    prints: Vec::new(),
    splashes: Vec::new(),
    feet: Vec3::ZERO,
    stands: false,
});

fn keep<T>(list: &mut Vec<T>, new: T) {
    if list.len() == MOST {
        list.remove(0);
    }
    list.push(new);
}

impl Marks {
    pub fn tread(&mut self, print: Print) {
        keep(&mut self.prints, print);
    }

    pub fn splash(&mut self, splash: Splash) {
        keep(&mut self.splashes, splash);
    }

    pub fn stand(&mut self, feet: Option<Vec3>) {
        self.stands = feet.is_some();
        self.feet = feet.unwrap_or(self.feet);
    }
}

pub struct Stir {
    pub water: f32,
    pub ground: f32,
}
part!(Stir {
    water: 0.3,
    ground: 0.3,
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_that_nobody_draws_do_not_pile_up() {
        let mut marks = Marks::default();
        for step in 0..100 {
            marks.tread(Print {
                wet: step as f32,
                ..Print::default()
            });
        }
        assert_eq!((marks.prints.len(), marks.prints[0].wet), (MOST, 36.0));
    }
}

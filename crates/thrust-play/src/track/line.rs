use crate::described;
use crate::lua::slots::part_name;
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_reflect::{Registry, Value, reflect};

pub const HAND: [f32; 4] = [0.33, 0.0, 0.67, 1.0];
const HALVES: u32 = 18;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Curve {
    Usual,
    Straight,
    Smooth,
    Start,
    End,
    Jump,
    Spring,
    Bounce,
    Hand,
}
reflect!(
    enum Curve {
        Usual,
        Straight,
        Smooth,
        Start,
        End,
        Jump,
        Spring,
        Bounce,
        Hand,
    }
);

#[derive(Clone, PartialEq, Debug)]
pub struct Mark {
    pub at: f32,
    pub value: Vec<f32>,
    pub curve: Curve,
    pub hand: [f32; 4],
}
described!(Mark {
    at: 0.0,
    value: Vec::new(),
    curve: Curve::Usual,
    hand: HAND
});

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub part: String,
    pub field: String,
    pub marks: Vec<Mark>,
}
described!(Line {
    part: String::new(),
    field: String::new(),
    marks: Vec::new()
});

#[derive(Clone, PartialEq, Debug)]
pub struct Cue {
    pub at: f32,
    pub say: String,
}
described!(Cue {
    at: 0.0,
    say: String::new()
});

fn bounce(part: f32) -> f32 {
    let hop = |shift: f32, floor: f32| 7.5625 * (part - shift).powi(2) + floor;
    match part * 2.75 {
        place if place < 1.0 => hop(0.0, 0.0),
        place if place < 2.0 => hop(1.5 / 2.75, 0.75),
        place if place < 2.5 => hop(2.25 / 2.75, 0.9375),
        _ => hop(2.625 / 2.75, 0.984_375),
    }
}

fn drawn([ax, ay, bx, by]: [f32; 4], part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    let [ax, bx] = [ax.clamp(0.0, 1.0), bx.clamp(0.0, 1.0)];
    let along = |time: f32, a: f32, b: f32| {
        let left = 1.0 - time;
        3.0 * left * left * time * a + 3.0 * left * time * time * b + time * time * time
    };
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    for _ in 0..HALVES {
        let middle = (low + high) * 0.5;
        if along(middle, ax, bx) < part {
            low = middle;
        } else {
            high = middle;
        }
    }
    match part {
        0.0 => 0.0,
        1.0 => 1.0,
        _ => along((low + high) * 0.5, ay, by),
    }
}

impl Curve {
    pub const ALL: [Self; 9] = [
        Self::Usual,
        Self::Straight,
        Self::Smooth,
        Self::Start,
        Self::End,
        Self::Jump,
        Self::Spring,
        Self::Bounce,
        Self::Hand,
    ];

    pub fn bend(self, part: f32, smooth: bool) -> f32 {
        let left = 1.0 - part;
        match self {
            Self::Usual if smooth => Self::Smooth.bend(part, smooth),
            Self::Usual | Self::Straight => part,
            Self::Smooth => part * part * (3.0 - 2.0 * part),
            Self::Start => part * part * part,
            Self::End => 1.0 - left * left * left,
            Self::Jump => 0.0,
            Self::Spring => 1.0 - left * left * (3.5 * left - 2.5),
            Self::Bounce => bounce(part),
            Self::Hand => drawn(HAND, part),
        }
    }

    pub fn along(self, part: f32, smooth: bool, hand: [f32; 4]) -> f32 {
        if self == Self::Hand {
            drawn(hand, part)
        } else {
            self.bend(part, smooth)
        }
    }

    pub fn handles(self, smooth: bool) -> [f32; 4] {
        match self {
            Self::Usual if smooth => Self::Smooth.handles(smooth),
            Self::Usual | Self::Straight => [0.33, 0.33, 0.67, 0.67],
            Self::Smooth => [0.33, 0.0, 0.67, 1.0],
            Self::Start => [0.67, 0.0, 0.99, 0.95],
            Self::End => [0.01, 0.05, 0.33, 1.0],
            Self::Jump => [1.0, 0.0, 1.0, 0.0],
            Self::Spring => [0.2, 1.5, 0.6, 1.0],
            Self::Bounce | Self::Hand => HAND,
        }
    }
}

pub(super) fn around<T>(items: &[T], time: fn(&T) -> f32, at: f32) -> (Option<&T>, Option<&T>) {
    let before = items.iter().filter(|item| time(item) <= at);
    let after = items.iter().filter(|item| time(item) > at);
    (
        before.reduce(|a, b| if time(b) >= time(a) { b } else { a }),
        after.reduce(|a, b| if time(b) < time(a) { b } else { a }),
    )
}

impl Line {
    pub fn value(&self, at: f32, smooth: bool) -> Option<Vec<f32>> {
        let (from, to) = match around(&self.marks, |mark| mark.at, at) {
            (Some(from), Some(to)) => (from, to),
            (before, after) => return before.or(after).map(|mark| mark.value.clone()),
        };
        let part = from
            .curve
            .along((at - from.at) / (to.at - from.at), smooth, from.hand);
        let pairs = from.value.iter().zip(&to.value);
        Some(pairs.map(|(from, to)| from + (to - from) * part).collect())
    }
}

pub fn shaped(values: &[f32], like: &Value) -> Option<Value> {
    let first = values.first().copied()?;
    match like {
        Value::Bool(_) => Some((first >= 0.5).into()),
        Value::Number(own) if own.is_f64() => Some(f64::from(first).into()),
        Value::Number(own) if own.is_u64() => Some((first.round().max(0.0) as u64).into()),
        Value::Number(_) => Some((first.round() as i64).into()),
        Value::Array(own) if own.len() == values.len() => {
            Some(values.iter().map(|value| f64::from(*value)).collect())
        }
        _ => None,
    }
}

pub(super) struct Touch {
    pub entity: Entity,
    pub part: String,
    pub field: String,
    pub values: Vec<f32>,
    pub passed: bool,
}

impl Touch {
    pub fn apply(&self, world: &mut World, registry: &Registry) -> Result<()> {
        let path = [self.field.as_str()];
        let component = registry
            .components()
            .iter()
            .find(|kind| part_name(kind) == self.part);
        let component = component.filter(|kind| (kind.has)(world, self.entity));
        let resource = registry.resources().iter().find(|kind| kind.name == self.part);
        let old = match (component, resource) {
            (Some(kind), _) => (kind.pick)(world, self.entity, &path),
            (None, Some(kind)) => (kind.pick)(world, &path),
            _ => None,
        };
        let Some(old) = old else { return Ok(()) };
        let Some(new) = shaped(&self.values, &old) else {
            return Ok(());
        };
        if new == old || (old.is_boolean() && !self.passed) {
            return Ok(());
        }
        let change: Value = [(self.field.clone(), new)].into_iter().collect();
        match (component, resource) {
            (Some(kind), _) => (kind.patch)(world, self.entity, &change),
            (None, Some(kind)) => (kind.patch)(world, &change),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_curve_starts_and_ends_at_its_keys() {
        for curve in Curve::ALL {
            assert!(curve.bend(0.0, true).abs() < 1e-4, "{curve:?}");
            let end = if curve == Curve::Jump { 0.0 } else { 1.0 };
            assert!((curve.bend(1.0, true) - end).abs() < 1e-4, "{curve:?}");
        }
        assert!(Curve::Spring.bend(0.6, false) > 1.0);
        assert!(Curve::Start.bend(0.5, false) < 0.2 && Curve::End.bend(0.5, false) > 0.8);
    }

    #[test]
    fn a_drawn_curve_follows_its_handles() {
        let bend = |part: f32, hand: [f32; 4]| Curve::Hand.along(part, false, hand);
        for step in 0..=20 {
            let part = step as f32 / 20.0;
            assert!((bend(part, [0.3, 0.3, 0.7, 0.7]) - part).abs() < 1e-3, "{part}");
            assert!((bend(part, HAND) - Curve::Smooth.bend(part, false)).abs() < 0.02);
        }
        assert!(bend(0.5, [0.2, 1.8, 0.6, 1.0]) > 1.0 && bend(0.1, [0.3, -1.0, 0.7, 1.0]) < 0.0);
        assert_eq!([bend(0.0, [1.0; 4]), bend(1.0, [0.0; 4])], [0.0, 1.0]);
    }

    #[test]
    fn a_value_takes_the_shape_of_its_field() {
        let parse = |text: &str| -> Value { thrust_reflect::Value::from(text) };
        assert_eq!(shaped(&[0.7], &Value::Bool(false)), Some(Value::Bool(true)));
        assert_eq!(shaped(&[2.6], &Value::from(1_u32)), Some(Value::from(3_u32)));
        assert_eq!(shaped(&[0.5], &Value::from(1.0)), Some(Value::from(0.5)));
        let color: Value = [1.0, 0.0].into_iter().collect();
        assert_eq!(shaped(&[0.5, 0.25], &color).unwrap()[1], 0.25);
        assert!(shaped(&[0.5], &color).is_none() && shaped(&[1.0], &parse("a")).is_none());
    }
}

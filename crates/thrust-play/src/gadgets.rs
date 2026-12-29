use crate::part;
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::Entity;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tick {
    Switch,
    Check,
    Dot,
    Whole,
}
reflect!(
    enum Tick {
        Switch,
        Check,
        Dot,
        Whole,
    }
);

#[derive(Clone, PartialEq, Debug)]
pub struct Toggle {
    pub on: bool,
    pub tick: Tick,
    pub at_right: bool,
    pub color: Vec3,
    pub group: String,
    pub value: String,
    pub shows: String,
    pub opens: String,
    pub message: String,
    pub flip: bool,
    pub changed: bool,
}
part!(Toggle {
    on: false,
    tick: Tick::Switch,
    at_right: false,
    color: Vec3::new(1.0, 0.55, 0.25),
    group: String::new(),
    value: String::new(),
    shows: String::new(),
    opens: String::new(),
    message: String::new(),
    flip: false,
    changed: false,
});

#[derive(Clone, PartialEq, Debug)]
pub struct Choice {
    pub options: String,
    pub chosen: u32,
    pub word: String,
    pub wraps: bool,
    pub shows: String,
    pub message: String,
    pub changed: bool,
}
part!(Choice {
    options: String::new(),
    chosen: 1,
    word: String::new(),
    wraps: true,
    shows: String::new(),
    message: String::new(),
    changed: false,
});

impl Choice {
    pub fn list(&self) -> impl Iterator<Item = &str> {
        let list = self.options.split([';', '\n']).map(str::trim);
        list.filter(|word| !word.is_empty())
    }

    pub fn own(&self) -> &str {
        let place = self.chosen.max(1) as usize - 1;
        self.list().nth(place).unwrap_or_default()
    }

    pub fn turn(&mut self, by: i32) {
        let count = self.list().count() as i32;
        if count == 0 {
            return;
        }
        let next = self.chosen.max(1) as i32 - 1 + by;
        let next = if self.wraps {
            next.rem_euclid(count)
        } else {
            next.clamp(0, count - 1)
        };
        self.pick(next as u32 + 1);
    }

    pub fn pick(&mut self, place: u32) {
        self.changed |= place != self.chosen;
        self.chosen = place;
    }

    pub fn find(&self, word: &str) -> Option<u32> {
        let named = self.list().position(|own| own.eq_ignore_ascii_case(word.trim()));
        let place = named.map(|place| place as u32 + 1);
        let count = self.list().count() as u32;
        place.or_else(|| {
            word.trim()
                .parse()
                .ok()
                .filter(|place| (1..=count).contains(place))
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Feel {
    pub over_color: Vec3,
    pub down_color: Vec3,
    pub on_color: Vec3,
    pub off_color: Vec3,
    pub over_picture: String,
    pub down_picture: String,
    pub on_picture: String,
    pub off_picture: String,
    pub over_sound: String,
    pub click_sound: String,
    pub was_over: bool,
}
part!(Feel {
    over_color: Vec3::new(1.0, 0.66, 0.4),
    down_color: Vec3::new(0.85, 0.42, 0.16),
    on_color: Vec3::new(0.3, 0.75, 0.45),
    off_color: Vec3::new(0.3, 0.31, 0.35),
    over_picture: String::new(),
    down_picture: String::new(),
    on_picture: String::new(),
    off_picture: String::new(),
    over_sound: String::new(),
    click_sound: String::new(),
    was_over: false,
});

#[derive(Clone, PartialEq, Debug)]
pub struct Tip {
    pub words: String,
    pub wait: f32,
    pub over: bool,
    pub time: f32,
}
part!(Tip {
    words: String::new(),
    wait: 0.4,
    over: false,
    time: 0.0,
});

impl Tip {
    pub fn is_seen(&self) -> bool {
        self.over && self.time >= self.wait && !self.words.is_empty()
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Drag {
    pub kind: String,
    pub returns: bool,
    pub held: bool,
    pub from: Vec2,
    pub shift: Vec2,
    pub dropped: bool,
}
part!(Drag {
    kind: String::new(),
    returns: true,
    held: false,
    from: Vec2::ZERO,
    shift: Vec2::ZERO,
    dropped: false,
});

#[derive(Clone, PartialEq, Debug)]
pub struct Holder {
    pub takes: String,
    pub room: u32,
    pub swaps: bool,
    pub message: String,
    pub over: bool,
    pub got: Option<Entity>,
}
part!(Holder {
    takes: String::new(),
    room: 1,
    swaps: true,
    message: String::new(),
    over: false,
    got: None,
});

impl Holder {
    pub fn fits(&self, kind: &str) -> bool {
        let mut known = self.takes.split([';', ',']).map(str::trim);
        self.takes.trim().is_empty() || known.any(|own| own.eq_ignore_ascii_case(kind.trim()))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Entry {
    Fade,
    Grow,
    FromLeft,
    FromRight,
    FromTop,
    FromBottom,
    Letters,
}
reflect!(
    enum Entry {
        Fade,
        Grow,
        FromLeft,
        FromRight,
        FromTop,
        FromBottom,
        Letters,
    }
);

#[derive(Clone, PartialEq, Debug)]
pub struct Appear {
    pub entry: Entry,
    pub seconds: f32,
    pub wait: f32,
}
part!(Appear {
    entry: Entry::Grow,
    seconds: 0.25,
    wait: 0.0,
});

impl Appear {
    pub fn share(&self, passed: f32) -> f32 {
        let share = ((passed - self.wait) / self.seconds.max(1e-3)).clamp(0.0, 1.0);
        if self.entry == Entry::Letters {
            return share;
        }
        1.0 - (1.0 - share).powi(3)
    }

    pub fn way(&self) -> Vec2 {
        match self.entry {
            Entry::Fade | Entry::Grow | Entry::Letters => Vec2::ZERO,
            Entry::FromLeft => Vec2::NEG_X,
            Entry::FromRight => Vec2::X,
            Entry::FromTop => Vec2::Y,
            Entry::FromBottom => Vec2::NEG_Y,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Each {
    pub of: String,
    pub limit: u32,
    pub known: Vec<String>,
}
part!(Each {
    of: String::new(),
    limit: 50,
    known: Vec::new(),
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_goes_round_or_stops_at_its_ends() {
        let mut choice = Choice {
            options: "Low; Medium\nHigh;".into(),
            ..Choice::default()
        };
        assert_eq!((choice.own(), choice.list().count()), ("Low", 3));
        choice.turn(-1);
        assert_eq!((choice.own(), choice.changed), ("High", true));
        choice.wraps = false;
        choice.turn(1);
        assert_eq!(choice.chosen, 3);
        assert_eq!([choice.find("medium"), choice.find("1")], [Some(2), Some(1)]);
        assert_eq!([choice.find("9"), choice.find("none")], [None, None]);
        let mut empty = Choice::default();
        empty.turn(1);
        assert_eq!((empty.own(), empty.chosen), ("", 1));
    }

    #[test]
    fn a_holder_takes_what_it_names() {
        let any = Holder::default();
        assert!(any.fits("sword") && any.fits(""));
        let some = Holder {
            takes: "sword; Shield".into(),
            ..Holder::default()
        };
        assert!(some.fits("shield") && !some.fits("apple") && !some.fits(""));
    }

    #[test]
    fn what_appears_ends_at_its_place() {
        let appear = Appear {
            wait: 1.0,
            ..Appear::default()
        };
        assert_eq!([appear.share(0.5), appear.share(9.0)], [0.0, 1.0]);
        let half = appear.share(1.125);
        assert!(half > 0.5 && half < 1.0);
    }
}

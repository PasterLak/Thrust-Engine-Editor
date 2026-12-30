use crate::{part, resource};
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::Entity;
use thrust_reflect::reflect;

pub struct Press {
    pub message: String,
    pub grow: f32,
    pub off: bool,
    pub over: bool,
    pub down: bool,
    pub clicked: bool,
    pub choose: bool,
}
part!(Press {
    message: String::new(),
    grow: 0.08,
    off: false,
    over: false,
    down: false,
    clicked: false,
    choose: false,
});

impl Press {
    pub fn feel(&mut self, pressed: bool, held: bool) {
        let down = !self.off && (self.down || (pressed && self.over));
        self.clicked = down && !held && self.over;
        self.down = down && held;
    }

    pub fn size(&self) -> f32 {
        match (self.over && !self.off, self.down) {
            (_, true) => 1.0 - self.grow * 0.5,
            (true, false) => 1.0 + self.grow,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tunes {
    Nothing,
    Volume,
    Music,
    Effects,
}
reflect!(
    enum Tunes {
        Nothing,
        Volume,
        Music,
        Effects,
    }
);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Gauge {
    Line,
    Column,
    Ring,
    Pieces,
}
reflect!(
    enum Gauge {
        Line,
        Column,
        Ring,
        Pieces,
    }
);

pub struct Bar {
    pub gauge: Gauge,
    pub pieces: u32,
    pub picture: String,
    pub value: f32,
    pub least: f32,
    pub most: f32,
    pub step: f32,
    pub color: Vec3,
    pub slides: bool,
    pub handle: bool,
    pub shows: String,
    pub tunes: Tunes,
    pub message: String,
    pub over: bool,
    pub down: bool,
    pub changed: bool,
}
part!(Bar {
    gauge: Gauge::Line,
    pieces: 5,
    picture: String::new(),
    value: 0.7,
    least: 0.0,
    most: 1.0,
    step: 0.0,
    color: Vec3::new(1.0, 0.55, 0.25),
    slides: false,
    handle: true,
    shows: String::new(),
    tunes: Tunes::Nothing,
    message: String::new(),
    over: false,
    down: false,
    changed: false,
});

impl Bar {
    pub fn share(&self) -> f32 {
        let span = self.most - self.least;
        if span.abs() < 1e-9 || !self.value.is_finite() {
            return 0.0;
        }
        ((self.value - self.least) / span).clamp(0.0, 1.0)
    }

    pub fn set_share(&mut self, share: f32) {
        self.set(self.least + share.clamp(0.0, 1.0) * (self.most - self.least));
    }

    pub fn nudge(&mut self, way: f32) {
        let step = if self.step > 0.0 {
            self.step
        } else {
            (self.most - self.least) / 20.0
        };
        self.set(self.value + step * way);
    }

    fn set(&mut self, value: f32) {
        let step = self.step;
        let value = if step > 0.0 {
            self.least + ((value - self.least) / step).round() * step
        } else {
            value
        };
        let value = value.clamp(self.least.min(self.most), self.most.max(self.least));
        self.changed |= value != self.value;
        self.value = value;
    }
}

pub struct Field {
    pub hint: String,
    pub most: u32,
    pub secret: bool,
    pub message: String,
    pub active: bool,
    pub over: bool,
    pub done: bool,
}
part!(Field {
    hint: String::new(),
    most: 20,
    secret: false,
    message: String::new(),
    active: false,
    over: false,
    done: false,
});

impl Field {
    pub fn take(&mut self, words: &mut String, typed: &str) {
        for letter in typed.chars() {
            if !self.active {
                break;
            }
            match letter {
                BACK => {
                    words.pop();
                }
                '\n' => {
                    self.done = true;
                    self.active = false;
                }
                letter if words.chars().count() < self.most as usize => words.push(letter),
                _ => {}
            }
        }
    }

    pub fn shown(&self, words: &str, time: f32) -> String {
        let blink = self.active && ((time * 2.0) as u32).is_multiple_of(2);
        let caret = if blink { "|" } else { "" };
        if words.is_empty() && !self.active {
            self.hint.clone()
        } else if self.secret {
            format!("{}{caret}", "•".repeat(words.chars().count()))
        } else {
            format!("{words}{caret}")
        }
    }
}

pub struct Menu {
    pub open: bool,
    pub by_key: bool,
    pub pauses: bool,
    pub scripts: bool,
    pub wraps: bool,
}
part!(Menu {
    open: false,
    by_key: true,
    pauses: true,
    scripts: false,
    wraps: false,
});

pub const BACK: char = '\u{8}';

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Widget {
    pub entity: Entity,
    pub at: Vec2,
    pub share: f32,
    pub rise: f32,
}

#[derive(Default)]
pub struct Widgets {
    pub list: Vec<Widget>,
    pub typed: String,
    pub cursor: [f32; 2],
    pub by_keys: bool,
    pub chosen: Option<Entity>,
    pub tipped: Option<Entity>,
    pub holder: Option<Entity>,
    pub glass: f32,
    pub on_board: Option<Entity>,
}

impl Widgets {
    pub fn next(&self, way: Vec2) -> Option<Entity> {
        let own = |chosen: Entity| self.list.iter().find(|widget| widget.entity == chosen);
        let Some(from) = self.chosen.and_then(own) else {
            let first = self.list.iter().max_by(|a, b| {
                let height = |widget: &Widget| (widget.at.y, -widget.at.x);
                let (a, b) = (height(a), height(b));
                a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
            });
            return first.map(|widget| widget.entity);
        };
        let far = |widget: &&Widget| {
            let gap = widget.at - from.at;
            let along = gap.dot(way);
            let aside = gap.perp_dot(way).abs();
            (along > 0.05 && aside <= along * 3.0).then_some(along + aside * 2.0)
        };
        let others = self.list.iter().filter(|widget| widget.entity != from.entity);
        let ranked = others.filter_map(|widget| Some((far(&widget)?, widget.entity)));
        ranked
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, entity)| entity)
    }

    pub fn farthest(&self, way: Vec2) -> Option<Entity> {
        let from = self
            .list
            .iter()
            .find(|widget| Some(widget.entity) == self.chosen)?;
        let behind = self.list.iter().filter_map(|widget| {
            let gap = widget.at - from.at;
            let along = -gap.dot(way);
            let aside = gap.perp_dot(way).abs();
            (along > 0.05 && aside <= along * 3.0).then_some((along - aside * 2.0, widget.entity))
        });
        behind
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, entity)| entity)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mix {
    pub volume: f32,
    pub music: f32,
    pub effects: f32,
}
resource!(Mix {
    volume: 1.0,
    music: 1.0,
    effects: 1.0,
});

impl Mix {
    pub fn level(&self, music: bool) -> f32 {
        self.volume * if music { self.music } else { self.effects }
    }

    pub fn of(&mut self, tunes: Tunes) -> Option<&mut f32> {
        match tunes {
            Tunes::Nothing => None,
            Tunes::Volume => Some(&mut self.volume),
            Tunes::Music => Some(&mut self.music),
            Tunes::Effects => Some(&mut self.effects),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Answers {
    pub names: Vec<String>,
    pub words: Vec<String>,
}
resource!(Answers {
    names: Vec::new(),
    words: Vec::new(),
});

pub fn asked(words: &str) -> impl Iterator<Item = &str> {
    let pieces = words.split('{').skip(1);
    pieces.filter_map(|piece| piece.split_once('}').map(|(name, _)| name))
}

impl Answers {
    pub fn of(&self, name: &str) -> Option<&str> {
        let at = self.names.iter().position(|known| known == name)?;
        self.words.get(at).map(String::as_str)
    }

    pub fn fill(&self, words: &str) -> String {
        let mut out = String::with_capacity(words.len());
        let mut rest = words;
        while let Some((before, after)) = rest.split_once('{') {
            out.push_str(before);
            let known = after
                .split_once('}')
                .and_then(|(name, after)| Some((self.of(name)?, after)));
            match known {
                Some((value, after)) => {
                    out.push_str(value);
                    rest = after;
                }
                None => {
                    out.push('{');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entities(count: usize) -> Vec<Entity> {
        let mut world = thrust_ecs::World::new(thrust_ecs::WorldLimits::default());
        (0..count)
            .map(|_| world.spawn((Field::default(),)).unwrap())
            .collect()
    }

    #[test]
    fn past_the_last_row_comes_the_first() {
        let mut world = thrust_ecs::World::default();
        let rows = [0.0, -1.0, -2.0].map(|height| Widget {
            entity: world.spawn((Bar::default(),)).unwrap(),
            at: Vec2::new(0.0, height),
            share: 0.0,
            rise: 0.0,
        });
        let mut widgets = Widgets {
            list: rows.to_vec(),
            chosen: Some(rows[2].entity),
            ..Widgets::default()
        };
        assert_eq!(widgets.next(Vec2::NEG_Y), None);
        assert_eq!(widgets.farthest(Vec2::NEG_Y), Some(rows[0].entity));
        widgets.chosen = Some(rows[0].entity);
        assert_eq!(widgets.farthest(Vec2::Y), Some(rows[2].entity));
        assert_eq!(widgets.next(Vec2::NEG_Y), Some(rows[1].entity));
    }

    #[test]
    fn a_click_needs_a_press_and_a_release_on_the_button() {
        let mut press = Press {
            over: true,
            ..Press::default()
        };
        press.feel(true, true);
        assert!(press.down && !press.clicked);
        press.feel(false, false);
        assert!(press.clicked && !press.down);
        press.feel(false, false);
        assert!(!press.clicked);
        press.feel(true, false);
        assert!(press.clicked);
        press.feel(true, true);
        press.over = false;
        press.feel(false, false);
        assert!(!press.clicked && !press.down);
    }

    #[test]
    fn a_bar_keeps_to_its_range_and_its_steps() {
        let mut bar = Bar {
            value: 0.0,
            least: 0.0,
            most: 10.0,
            step: 2.0,
            ..Bar::default()
        };
        bar.set_share(0.52);
        assert_eq!((bar.value, bar.changed), (6.0, true));
        bar.nudge(9.0);
        assert_eq!((bar.value, bar.share()), (10.0, 1.0));
        bar.most = 0.0;
        assert_eq!(bar.share(), 0.0);
    }

    #[test]
    fn typing_goes_only_into_the_active_field() {
        let mut field = Field {
            most: 4,
            ..Field::default()
        };
        let mut words = String::new();
        field.take(&mut words, "no");
        assert_eq!(words, "");
        field.active = true;
        field.take(&mut words, "Тестик\u{8}!\nx");
        assert_eq!(words, "Тес!");
        assert!(field.done && !field.active);
        field.secret = true;
        assert_eq!(field.shown(&words, 0.0), "••••");
    }

    #[test]
    fn keys_walk_from_widget_to_widget() {
        let own = entities(3);
        let place = |index: usize, x: f32, y: f32| Widget {
            entity: own[index],
            at: Vec2::new(x, y),
            share: 0.0,
            rise: 0.0,
        };
        let mut widgets = Widgets {
            list: vec![place(0, 0.0, 2.0), place(1, 0.0, 0.0), place(2, 4.0, 0.0)],
            ..Widgets::default()
        };
        widgets.chosen = widgets.next(Vec2::NEG_Y);
        assert_eq!(widgets.chosen, Some(own[0]));
        widgets.chosen = widgets.next(Vec2::NEG_Y);
        assert_eq!(widgets.chosen, Some(own[1]));
        assert_eq!(widgets.next(Vec2::X), Some(own[2]));
        assert_eq!(widgets.next(Vec2::NEG_X), None);
    }

    #[test]
    fn names_in_braces_are_replaced_when_they_are_known() {
        let mut answers = Answers::default();
        answers.names.push("coins".into());
        answers.words.push("7".into());
        let words = "{coins} of {all} {coins";
        assert_eq!(asked(words).collect::<Vec<_>>(), ["coins", "all"]);
        assert_eq!(answers.fill(words), "7 of {all} {coins");
    }
}

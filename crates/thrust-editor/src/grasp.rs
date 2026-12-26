use crate::view::{Lens, along, degrees, on_plane, turn_of};
use crate::work::{Work, local_of, triple};
use serde_json::{Value, json};
use std::f32::consts::{PI, TAU};
use thrust_core::math::{Affine3A, Quat, Vec3};
use thrust_ui::{Rect, Theme, Typed, Ui, with_alpha};

const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];
const NAMES: [&str; 3] = ["X", "Y", "Z"];
const FINE: f32 = 0.1;
const LONGEST: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Move,
    Turn,
    Scale,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Lock {
    Free,
    Axis(usize, bool),
    Plane(usize),
}

struct Item {
    id: u32,
    local: [Vec3; 3],
    center: Vec3,
    above: Affine3A,
}

pub struct Grasp {
    pub kind: Kind,
    lock: Lock,
    typed: String,
    from: [f32; 2],
    at: [f32; 2],
    angle: f32,
    items: Vec<Item>,
    middle: Vec3,
    own: [Vec3; 3],
    merge: String,
    drawn: bool,
}

struct Goal {
    shift: Vec3,
    turn: Quat,
    scale: Vec3,
    amount: Vec3,
}

fn amount(typed: &str) -> Option<f32> {
    typed.replace(',', ".").parse().ok()
}

fn snap(value: f32, step: f32, wanted: bool) -> f32 {
    if wanted {
        (value / step).round() * step
    } else {
        value
    }
}

fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

pub fn latin(letter: char) -> char {
    const FROM: &str = "фисвуапршолдьтщзйкыегмцчня";
    let small = letter.to_lowercase().next().unwrap_or(letter);
    let found = FROM.chars().position(|known| known == small);
    let plain = found.map_or(small, |index| char::from(b'a' + index as u8));
    if letter.is_uppercase() {
        plain.to_ascii_uppercase()
    } else {
        plain
    }
}

impl Grasp {
    pub fn new(work: &Work, kind: Kind, at: [f32; 2]) -> Option<Self> {
        let items = work.tops().into_iter().filter_map(|id| {
            let parent = work.document.state.find(id)?.parent;
            Some(Item {
                id,
                local: local_of(&work.part(id, "Place")?),
                center: work.global(id).translation.into(),
                above: work.global(parent),
            })
        });
        let items: Vec<_> = items.collect();
        let first = work.global(items.first()?.id);
        let sum: Vec3 = items.iter().map(|item| item.center).sum();
        Some(Self {
            kind,
            lock: Lock::Free,
            typed: String::new(),
            from: at,
            at,
            angle: 0.0,
            middle: sum / items.len() as f32,
            items,
            own: std::array::from_fn(|axis| Vec3::from(first.matrix3.col(axis)).normalize_or(AXES[axis])),
            merge: format!("grasp {}", work.document.changes),
            drawn: true,
        })
    }

    fn axis(&self) -> Option<Vec3> {
        match self.lock {
            Lock::Axis(axis, own) => Some(if own { self.own[axis] } else { AXES[axis] }),
            _ => None,
        }
    }

    fn press(&mut self, letter: char, flat: bool) -> bool {
        let letter = latin(letter);
        match letter {
            '0'..='9' | '.' | ',' if self.typed.len() < LONGEST => self.typed.push(letter),
            '-' if self.typed.starts_with('-') => {
                self.typed.remove(0);
            }
            '-' => self.typed.insert(0, '-'),
            'x' | 'y' | 'z' | 'X' | 'Y' | 'Z' => {
                let axis = letter.to_ascii_lowercase() as usize - 'x' as usize;
                if flat && (axis == 2) != (self.kind == Kind::Turn) {
                    return false;
                }
                self.lock = match self.lock {
                    _ if letter.is_ascii_uppercase() && self.kind != Kind::Turn => {
                        if self.lock == Lock::Plane(axis) {
                            Lock::Free
                        } else {
                            Lock::Plane(axis)
                        }
                    }
                    Lock::Axis(known, false) if known == axis => Lock::Axis(axis, true),
                    Lock::Axis(known, true) if known == axis => Lock::Free,
                    _ => Lock::Axis(axis, false),
                };
            }
            'g' | 'r' | 's' => {
                let kind = match letter {
                    'g' => Kind::Move,
                    'r' => Kind::Turn,
                    _ => Kind::Scale,
                };
                if kind == self.kind {
                    return false;
                }
                (self.kind, self.lock, self.angle) = (kind, Lock::Free, 0.0);
                self.typed.clear();
                self.from = self.at;
            }
            _ => return false,
        }
        true
    }

    fn follow(&mut self, movement: [f32; 2], fine: bool, middle: [f32; 2]) {
        let part = if fine { FINE } else { 1.0 };
        let angle = |at: [f32; 2]| (middle[1] - at[1]).atan2(at[0] - middle[0]);
        let before = angle(self.at);
        self.at = [self.at[0] + movement[0] * part, self.at[1] + movement[1] * part];
        self.angle += wrapped(angle(self.at) - before);
    }

    fn moved(&self, lens: &Lens, flat: bool) -> Vec3 {
        let [from, at] = [self.from, self.at].map(|at| lens.ray(at));
        if let Some(axis) = self.axis() {
            return axis * (along(axis, self.middle, at) - along(axis, self.middle, from));
        }
        let normal = match self.lock {
            Lock::Plane(axis) => AXES[axis],
            _ if flat => Vec3::Z,
            _ => lens.forward(),
        };
        let ends = [at, from].map(|ray| on_plane(normal, self.middle, ray));
        match ends {
            [Some(at), Some(from)] => at - from,
            _ => Vec3::ZERO,
        }
    }

    fn goal(&self, lens: &Lens, flat: bool, exact: bool, steps: [f32; 3], middle: [f32; 2]) -> Goal {
        let typed = amount(&self.typed);
        let mut goal = Goal {
            shift: Vec3::ZERO,
            turn: Quat::IDENTITY,
            scale: Vec3::ONE,
            amount: Vec3::ZERO,
        };
        match self.kind {
            Kind::Move => {
                let rounded = |value: f32| snap(value, steps[0], exact);
                goal.shift = match (typed, self.axis()) {
                    (Some(typed), axis) => axis.unwrap_or(Vec3::X) * typed,
                    (None, Some(axis)) => axis * rounded(self.moved(lens, flat).dot(axis)),
                    (None, None) => self.moved(lens, flat).map(rounded),
                };
                goal.amount = goal.shift;
            }
            Kind::Turn => {
                let near = if flat { Vec3::Z } else { -lens.forward() };
                let axis = self.axis().unwrap_or(near);
                let side = if axis.dot(near) < 0.0 { -1.0 } else { 1.0 };
                let turned = snap(self.angle.to_degrees() * side, steps[1], exact);
                let angle = typed.unwrap_or(turned);
                goal.turn = Quat::from_axis_angle(axis, angle.to_radians());
                goal.amount = Vec3::splat(angle);
            }
            Kind::Scale => {
                let away = |at: [f32; 2]| (at[0] - middle[0]).hypot(at[1] - middle[1]).max(4.0);
                let grown = snap(away(self.at) / away(self.from), steps[2], exact).max(0.01);
                let factor = typed.filter(|typed| typed.abs() > 1e-3).unwrap_or(grown);
                goal.scale = match self.lock {
                    Lock::Free if flat => Vec3::new(factor, factor, 1.0),
                    Lock::Free => Vec3::splat(factor),
                    Lock::Axis(axis, _) => Vec3::ONE + AXES[axis] * (factor - 1.0),
                    Lock::Plane(axis) => (Vec3::ONE - AXES[axis]) * (factor - 1.0) + Vec3::ONE,
                };
                goal.amount = goal.scale;
            }
        }
        goal
    }

    fn places(&self, goal: &Goal) -> Vec<(u32, Value)> {
        let places = self.items.iter().map(|item| {
            let [position, rotation, scale] = item.local;
            let away = item.center - self.middle;
            let shift = match self.kind {
                Kind::Move => goal.shift,
                Kind::Turn => goal.turn * away - away,
                Kind::Scale => away * goal.scale - away,
            };
            let rotation = if self.kind == Kind::Turn {
                let (_, above, _) = item.above.to_scale_rotation_translation();
                degrees(above.inverse() * goal.turn * above * turn_of(rotation))
            } else {
                rotation
            };
            let position = if self.items.len() == 1 && self.kind != Kind::Move {
                position
            } else {
                position + item.above.inverse().transform_vector3(shift)
            };
            let place = json!({
                "position": triple(position), "rotation": triple(rotation), "scale": triple(scale * goal.scale),
            });
            (item.id, place)
        });
        places.collect()
    }

    fn words(&self, work: &Work, goal: &Goal) -> String {
        let name = work.t(match self.kind {
            Kind::Move => "grasp.move",
            Kind::Turn => "grasp.turn",
            Kind::Scale => "grasp.scale",
        });
        let lock = match self.lock {
            Lock::Free => String::new(),
            Lock::Axis(axis, own) => {
                let own = if own { work.t("grasp.own") } else { "" };
                format!("  {} {own}", NAMES[axis])
            }
            Lock::Plane(axis) => {
                let names = NAMES.iter().filter(|name| **name != NAMES[axis]);
                format!("  {}", names.copied().collect::<String>())
            }
        };
        let [x, y, z] = goal.amount.to_array();
        let value = match (self.typed.is_empty(), self.kind, self.lock) {
            (false, ..) => format!("{}_", self.typed),
            (_, Kind::Turn, _) => format!("{x:.1}°"),
            (_, Kind::Move, Lock::Axis(..)) => {
                let axis = self.axis().unwrap_or(Vec3::X);
                format!("{:.2}", goal.shift.dot(axis))
            }
            (_, Kind::Scale, Lock::Free) => format!("{x:.2}"),
            _ => format!("{x:.2}  {y:.2}  {z:.2}"),
        };
        format!("{name}{lock}   {value}")
    }

    fn lines(&self, ui: &mut Ui, lens: &Lens) {
        let axes: Vec<_> = match self.lock {
            Lock::Free => Vec::new(),
            Lock::Axis(axis, _) => vec![axis],
            Lock::Plane(axis) => (0..3).filter(|other| *other != axis).collect(),
        };
        for axis in axes {
            let way = self.axis().unwrap_or(AXES[axis]) * lens.eye().distance(self.middle).max(1.0) * 20.0;
            for end in [way, -way] {
                if let Some([a, b]) = lens.segment(self.middle, self.middle + end) {
                    ui.draw.line(a, b, 1.5, with_alpha(Theme::AXES[axis], 190));
                }
            }
        }
    }
}

impl Work {
    pub fn grasp(&mut self, kind: Kind, at: [f32; 2]) {
        if self.through_game || self.selected().is_none() {
            return;
        }
        self.grab = None;
        self.grasp = Grasp::new(self, kind, at);
    }

    pub fn let_go(&mut self) {
        if let Some(grasp) = self.grasp.take() {
            let messages = self.document.cancel(&grasp.merge);
            self.commit(messages);
        }
    }

    pub fn is_grasp_lost(&mut self) -> bool {
        let drawn = |grasp: &mut Grasp| !std::mem::take(&mut grasp.drawn);
        self.grasp.as_mut().is_some_and(drawn)
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, lens: &Lens, rect: Rect) -> bool {
    let Some(mut grasp) = work.grasp.take() else {
        return false;
    };
    ui.open_modal(ui.screen);
    ui.close_modal();
    grasp.drawn = true;
    let middle = lens.show(grasp.middle).unwrap_or(rect.center());
    let mut news = ui.movement() != [0.0; 2];
    grasp.follow(ui.movement(), ui.pointer.modifiers.shift, middle);
    let (mut done, mut dropped) = (ui.pressed(), ui.right_pressed());
    for stroke in std::mem::take(&mut ui.pointer.typed) {
        match stroke.typed {
            Typed::Enter | Typed::Text(' ') => done = true,
            Typed::Escape => dropped = true,
            Typed::Backspace => news |= grasp.typed.pop().is_some(),
            Typed::Text(letter) => news |= grasp.press(letter, work.flat),
            _ => {}
        }
    }
    if dropped {
        work.hushed = ui.pointer.right;
        work.grasp = Some(grasp);
        work.let_go();
        return true;
    }
    let exact = ui.pointer.modifiers.control != work.prefs.snap;
    let goal = grasp.goal(lens, work.flat, exact, work.prefs.steps, middle);
    work.document.keep(&grasp.merge, work.now);
    if news {
        work.set_places(grasp.places(&goal), &grasp.merge);
    }
    grasp.lines(ui, lens);
    if grasp.kind != Kind::Move {
        ui.draw
            .line(middle, grasp.at, 1.0, with_alpha(Theme::text(), 120));
    }
    let text = grasp.words(work, &goal);
    let hint = work.t("grasp.hint");
    let wide = ui.draw.width(&text, Theme::SIZE) + ui.draw.width(hint, Theme::SMALL) + 60.0;
    let wide = wide.min(rect.w - 20.0);
    let card = Rect::new(rect.center()[0] - wide * 0.5, rect.bottom() - 48.0, wide, 34.0);
    ui.draw.fill(card, 17.0, with_alpha(Theme::panel(), 235));
    let mut inner = card.inset(18.0, 0.0);
    let own = inner.take_left(ui.draw.width(&text, Theme::SIZE) + 24.0);
    ui.draw.label(own, &text, Theme::SIZE, Theme::accent(), 0.0);
    ui.draw.label(inner, hint, Theme::SMALL, Theme::soft(), 0.0);
    if !done {
        work.grasp = Some(grasp);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grasp(kind: Kind) -> Grasp {
        let item = |id, x| Item {
            id,
            local: [Vec3::new(x, 0.0, 0.0), Vec3::ZERO, Vec3::ONE],
            center: Vec3::new(x, 0.0, 0.0),
            above: Affine3A::IDENTITY,
        };
        Grasp {
            kind,
            lock: Lock::Free,
            typed: String::new(),
            from: [0.0; 2],
            at: [0.0; 2],
            angle: 0.0,
            items: vec![item(1, -1.0), item(2, 1.0)],
            middle: Vec3::ZERO,
            own: AXES,
            merge: String::new(),
            drawn: true,
        }
    }

    fn places(grasp: &Grasp) -> Vec<Value> {
        let lens = Lens::new(
            &crate::view::Flight::default().view(),
            Rect::new(0.0, 0.0, 800.0, 450.0),
        );
        let goal = grasp.goal(&lens, false, false, [0.5, 15.0, 0.25], [400.0, 225.0]);
        grasp.places(&goal).into_iter().map(|(_, place)| place).collect()
    }

    fn near(place: &Value, field: &str, wanted: [f64; 3]) {
        for (axis, wanted) in wanted.into_iter().enumerate() {
            let found = place[field][axis].as_f64().unwrap();
            assert!((found - wanted).abs() < 0.01, "{field} {place}");
        }
    }

    #[test]
    fn typed_numbers_move_turn_and_scale_exactly() {
        let mut moving = grasp(Kind::Move);
        "нy-2.5".chars().for_each(|letter| {
            moving.press(letter, false);
        });
        assert_eq!(moving.lock, Lock::Axis(1, true));
        near(&places(&moving)[1], "position", [1.0, -2.5, 0.0]);
        let mut turning = grasp(Kind::Turn);
        "y90".chars().for_each(|letter| {
            turning.press(letter, false);
        });
        near(&places(&turning)[1], "position", [0.0, 0.0, -1.0]);
        near(&places(&turning)[1], "rotation", [0.0, 90.0, 0.0]);
        let mut scaling = grasp(Kind::Scale);
        "X2".chars().for_each(|letter| {
            scaling.press(letter, false);
        });
        near(&places(&scaling)[0], "scale", [1.0, 2.0, 2.0]);
        near(&places(&scaling)[0], "position", [-1.0, 0.0, 0.0]);
    }

    #[test]
    fn keys_mean_the_same_in_both_layouts() {
        let pairs = "пg кr ыs чx нy яz фa рh ВD";
        for pair in pairs.split(' ') {
            let mut letters = pair.chars();
            assert_eq!(letters.next().map(latin), letters.next(), "{pair}");
        }
    }
}

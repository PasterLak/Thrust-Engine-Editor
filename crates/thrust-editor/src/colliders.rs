use crate::view::{Lens, along, on_plane};

use crate::work::{Work, triple, vector};
use serde_json::Value;
use std::f32::consts::TAU;
use thrust_core::math::{EulerRot, Quat, Vec3};
use thrust_ui::{Theme, Ui, with_alpha};
use thrust_wire::text;

const PART: &str = "Collider";
const REACH: f32 = 10.0;
const SMALLEST: f32 = 0.01;
const THIN: f32 = 0.02;
const ROUND: usize = 32;
const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hold {
    Middle,
    Side(usize, f32),
}

#[derive(Clone, Copy)]
struct Form {
    place: Vec3,
    turn: Quat,
    scale: Vec3,
    offset: Vec3,
    own: Quat,
    size: Vec3,
}

pub struct Mould {
    hold: Hold,
    form: Form,
    start: f32,
    number: u64,
}

impl Form {
    fn read(work: &Work, id: u32, value: &Value) -> Self {
        let (scale, turn, place) = work.global(id).to_scale_rotation_translation();
        let [mut x, mut y, z] = vector(value, "rotation", Vec3::ZERO)
            .to_array()
            .map(f32::to_radians);
        let mut offset = vector(value, "offset", Vec3::ZERO);
        if work.flat {
            (x, y, offset.z) = (0.0, 0.0, 0.0);
        }
        Self {
            place,
            turn,
            scale,
            offset,
            own: Quat::from_euler(EulerRot::YXZ, y, x, z),
            size: vector(value, "size", Vec3::ONE),
        }
    }

    fn middle(&self) -> Vec3 {
        self.place + self.turn * (self.offset * self.scale)
    }

    fn whole(&self) -> Vec3 {
        (self.size * self.scale).abs()
    }

    fn way(&self, axis: usize) -> Vec3 {
        self.turn * (self.own * AXES[axis])
    }

    fn point(&self, own: Vec3) -> Vec3 {
        self.middle() + self.turn * (self.own * own)
    }

    fn side(&self, axis: usize, side: f32) -> Vec3 {
        self.middle() + self.way(axis) * (self.whole()[axis] * 0.5 * side)
    }

    fn shares(&self, whole: Vec3) -> Vec3 {
        let safe = self.scale.abs().max(Vec3::splat(1e-4));
        whole / safe
    }

    fn moved(&self, by: Vec3) -> Self {
        let safe = Vec3::select(self.scale.abs().cmplt(Vec3::splat(1e-4)), Vec3::ONE, self.scale);
        Self {
            offset: self.offset + self.turn.inverse() * by / safe,
            ..*self
        }
    }

    fn stretched(&self, axis: usize, side: f32, by: f32, step: Option<f32>, even: bool) -> Self {
        let mut whole = self.whole();
        let old = whole[axis];
        let mut long = old + by * side;
        if let Some(step) = step {
            long = (long / step).round() * step;
        }
        let long = long.max(SMALLEST);
        whole[axis] = long;
        if even {
            whole = Vec3::splat(long);
        }
        Self {
            size: self.shares(whole),
            ..self.moved(self.way(axis) * (side * (long - old) * 0.5))
        }
    }
}

fn around([low, high]: [Vec3; 2]) -> Option<(Vec3, Vec3)> {
    let size = high - low;
    (size.max_element() > THIN).then(|| ((low + high) * 0.5, size.max(Vec3::splat(THIN))))
}

pub fn fitted(work: &Work, blank: &Value) -> Value {
    let mut value = blank.clone();
    if let Some((offset, size)) = around(work.bounds()) {
        value["offset"] = triple(offset);
        value["size"] = triple(size);
    }
    value
}

fn ring(form: &Form, middle: Vec3, first: Vec3, second: Vec3) -> Vec<Vec3> {
    let point = |step: usize| {
        let (sin, cos) = (step as f32 / ROUND as f32 * TAU).sin_cos();
        form.point(middle + first * cos + second * sin)
    };
    (0..=ROUND).map(point).collect()
}

fn lines(form: &Form, shape: &str, flat: bool) -> Vec<Vec<Vec3>> {
    let half = form.whole() * 0.5;
    let wide = half.x.max(half.z);
    let [x, y, z] = AXES;
    let corners = |level: f32, half: Vec3| {
        let all = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)];
        let own = move |(a, b): (f32, f32)| Vec3::new(a * half.x, level, b * half.z);
        all.map(|corner| form.point(own(corner))).to_vec()
    };
    let around = [x, z, -x, -z].map(|way| way * wide);
    if flat {
        let point = |a: f32, b: f32| form.point(Vec3::new(a * half.x, b * half.y, 0.0));
        return vec![match shape {
            "Ball" => ring(form, Vec3::ZERO, x * half.x.max(half.y), y * half.x.max(half.y)),
            "Cone" => vec![
                point(-1.0, -1.0),
                point(1.0, -1.0),
                point(0.0, 1.0),
                point(-1.0, -1.0),
            ],
            _ => [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]
                .map(|(a, b)| point(a, b))
                .to_vec(),
        }];
    }
    match shape {
        "Ball" => {
            let round = half.max_element();
            let pairs = [(x, y), (y, z), (z, x)];
            pairs
                .map(|(one, two)| ring(form, Vec3::ZERO, one * round, two * round))
                .to_vec()
        }
        "Cylinder" => {
            let mut all: Vec<_> = [-half.y, half.y]
                .map(|level| ring(form, y * level, x * wide, z * wide))
                .to_vec();
            all.extend(around.map(|way| vec![form.point(way - y * half.y), form.point(way + y * half.y)]));
            all
        }
        "Cone" => {
            let mut all = vec![ring(form, -y * half.y, x * wide, z * wide)];
            all.extend(around.map(|way| vec![form.point(way - y * half.y), form.point(y * half.y)]));
            all
        }
        "Plane" => vec![corners(0.0, half)],
        _ => {
            let mut all = vec![corners(-half.y, half), corners(half.y, half)];
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let foot = Vec3::new(a * half.x, 0.0, b * half.z);
                all.push(vec![form.point(foot - y * half.y), form.point(foot + y * half.y)]);
            }
            all
        }
    }
}

fn found(ui: &Ui, lens: &Lens, form: &Form, flat: bool) -> Option<Hold> {
    let [x, y] = ui.pointer.at;
    let sides = (0..if flat { 2 } else { 3 }).flat_map(|axis| [-1.0, 1.0].map(|side| Hold::Side(axis, side)));
    let all = sides.chain([Hold::Middle]).filter_map(|hold| {
        let place = lens.show(at(form, hold))?;
        Some(((x - place[0]).hypot(y - place[1]), hold))
    });
    let near = all.filter(|(away, _)| *away < REACH * ui.reach());
    near.min_by(|(one, _), (other, _)| one.total_cmp(other))
        .map(|(_, hold)| hold)
}

fn at(form: &Form, hold: Hold) -> Vec3 {
    match hold {
        Hold::Middle => form.middle(),
        Hold::Side(axis, side) => form.side(axis, side),
    }
}

fn pull(ui: &Ui, work: &mut Work, lens: &Lens, mould: &Mould, shape: &str) {
    let ray = lens.ray(ui.pointer.at);
    let form = &mould.form;
    let exact = ui.pointer.modifiers.control != work.prefs.snap;
    let step = exact.then_some(work.prefs.steps[0]);
    let made = match mould.hold {
        Hold::Side(axis, side) => {
            let by = along(form.way(axis), form.middle(), ray) - mould.start;
            form.stretched(axis, side, by, step, shape == "Ball")
        }
        Hold::Middle => {
            let normal = if work.flat { Vec3::Z } else { work.flight.forward() };
            let Some(point) = on_plane(normal, form.middle(), ray) else {
                return;
            };
            let mut by = point - form.middle();
            if let Some(step) = step {
                by = (by / step).round() * step;
            }
            form.moved(by)
        }
    };
    if !made.offset.is_finite() || !made.size.is_finite() {
        return;
    }
    let id = work.selection;
    let Some(mut value) = work.part(id, PART) else {
        return;
    };
    value["offset"] = triple(made.offset);
    value["size"] = triple(made.size);
    work.set_field(id, PART, "", value, &format!("mould {}", mould.number));
}

pub fn show(ui: &mut Ui, work: &mut Work, lens: &Lens, usable: bool) -> bool {
    let id = work.selection;
    let value = work.part(id, PART).filter(|_| !work.through_game);
    let Some(value) = value else {
        (work.shaping, work.mould) = (None, None);
        return false;
    };
    let shape = text(&value, "shape").to_owned();
    let form = Form::read(work, id, &value);
    if shape != "Model" {
        for line in lines(&form, &shape, work.flat) {
            for pair in line.windows(2) {
                if let Some([from, to]) = lens.segment(pair[0], pair[1]) {
                    ui.draw.line(from, to, 1.5, with_alpha(Theme::live(), 220));
                }
            }
        }
    }
    if work.shaping != Some(id) || work.running {
        (work.shaping, work.mould) = (None, None);
        return false;
    }
    if !ui.pointer.down {
        work.mould = None;
    }
    let held = match &work.mould {
        Some(mould) => Some(mould.hold),
        None if usable => found(ui, lens, &form, work.flat),
        None => None,
    };
    if let Some(mould) = work.mould.take() {
        if ui.movement() != [0.0; 2] {
            pull(ui, work, lens, &mould, &shape);
        }
        work.mould = Some(mould);
    } else if let Some(hold) = held
        && ui.pressed()
    {
        let start = match hold {
            Hold::Side(axis, _) => along(form.way(axis), form.middle(), lens.ray(ui.pointer.at)),
            Hold::Middle => 0.0,
        };
        work.mould = Some(Mould {
            hold,
            form,
            start,
            number: work.document.changes,
        });
    }
    let axes = if work.flat { 2 } else { 3 };
    let sides = (0..axes).flat_map(|axis| [-1.0, 1.0].map(|side| Hold::Side(axis, side)));
    for hold in sides.chain([Hold::Middle]) {
        if let Some(place) = lens.show(at(&form, hold)) {
            let big = if held == Some(hold) { 7.0 } else { 5.0 };
            ui.draw.dot(place, big + 1.5, [18, 19, 23, 230]);
            ui.draw.dot(place, big, Theme::live());
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> Form {
        Form {
            place: Vec3::X * 5.0,
            turn: Quat::from_rotation_y(1.0),
            scale: Vec3::new(2.0, 1.0, 4.0),
            offset: Vec3::ZERO,
            own: Quat::IDENTITY,
            size: Vec3::ONE,
        }
    }

    #[test]
    fn a_pulled_side_leaves_the_opposite_one_in_place() {
        let old = form();
        for axis in 0..3 {
            let new = old.stretched(axis, 1.0, 1.0, None, false);
            assert!(new.side(axis, -1.0).distance(old.side(axis, -1.0)) < 1e-4);
            assert!((new.whole()[axis] - old.whole()[axis] - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn a_new_shape_encloses_the_look() {
        let (low, high) = (Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 3.0, 1.0));
        let (middle, size) = around([low, high]).unwrap();
        assert_eq!((middle - size * 0.5, middle + size * 0.5), (low, high));
        assert!(around([Vec3::ZERO; 2]).is_none());
        assert_eq!(around([-Vec3::X, Vec3::X]).unwrap().1.y, THIN);
    }

    #[test]
    fn moving_goes_in_the_world_whatever_the_turn_and_scale() {
        let new = form().moved(Vec3::new(1.0, 2.0, 3.0));
        assert!((new.middle() - form().middle() - Vec3::new(1.0, 2.0, 3.0)).length() < 1e-4);
    }
}

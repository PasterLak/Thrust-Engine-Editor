use crate::edits::{box_of, place_in};
use crate::view::{Lens, along, degrees, matrix as matrix_from, on_plane};
use crate::work::{Work, local_of, triple};
use std::f32::consts::FRAC_PI_2;
use thrust_core::math::{Affine3A, Mat3, Quat, Vec3};
use thrust_ui::{Theme, Ui, with_alpha};

const ARROW: f32 = 92.0;
const ARC: f32 = 62.0;
const REACH: f32 = 9.0;
const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Handle {
    Move(usize),
    Slide,
    Turn(usize),
    Stretch(usize, f32),
}

pub struct Grab {
    handle: Handle,
    local: [Vec3; 3],
    global: Affine3A,
    above: Affine3A,
    bounds: [Vec3; 2],
    start: f32,
    point: Vec3,
    number: u64,
    flat: bool,
    others: Vec<(u32, Affine3A, Affine3A)>,
}

fn distance([x, y]: [f32; 2], [a, b]: [[f32; 2]; 2]) -> f32 {
    let way = [b[0] - a[0], b[1] - a[1]];
    let length = way[0] * way[0] + way[1] * way[1];
    let part = (((x - a[0]) * way[0] + (y - a[1]) * way[1]) / length.max(1e-6)).clamp(0.0, 1.0);
    (x - a[0] - way[0] * part).hypot(y - a[1] - way[1] * part)
}

fn others(axis: usize) -> [Vec3; 2] {
    [AXES[(axis + 1) % 3], AXES[(axis + 2) % 3]]
}

fn towards(axis: Vec3, center: Vec3, lens: &Lens) -> Vec3 {
    if axis.dot(lens.eye() - center) < 0.0 {
        -axis
    } else {
        axis
    }
}

fn arc(axis: usize, center: Vec3, radius: f32, lens: &Lens) -> Vec<[f32; 2]> {
    let [first, second] = others(axis).map(|side| towards(side, center, lens));
    let points = (0..=16).filter_map(|step| {
        let (sin, cos) = (step as f32 / 16.0 * FRAC_PI_2).sin_cos();
        lens.show(center + (first * cos + second * sin) * radius)
    });
    points.collect()
}

fn faces(matrix: &Affine3A, [low, high]: [Vec3; 2]) -> Vec<(usize, f32, Vec3)> {
    let middle = (low + high) * 0.5;
    let mut found = Vec::new();
    for axis in 0..3 {
        if high[axis] - low[axis] < 1e-4 {
            continue;
        }
        for (side, value) in [(-1.0, low[axis]), (1.0, high[axis])] {
            let mut point = middle;
            point[axis] = value;
            found.push((axis, side, matrix.transform_point3(point)));
        }
    }
    found
}

fn turned(ray: (Vec3, Vec3), axis: usize, center: Vec3) -> Option<f32> {
    let point = on_plane(AXES[axis], center, ray)? - center;
    let [first, second] = others(axis);
    Some(point.dot(second).atan2(point.dot(first)))
}

fn outline(ui: &mut Ui, lens: &Lens, matrix: &Affine3A, [low, high]: [Vec3; 2]) {
    let corner = |index: usize| {
        let pick = |axis: usize| {
            if index >> axis & 1 == 1 {
                high[axis]
            } else {
                low[axis]
            }
        };
        matrix.transform_point3(Vec3::new(pick(0), pick(1), pick(2)))
    };
    for from in 0..8usize {
        for axis in 0..3 {
            let to = from | 1 << axis;
            if to != from
                && let Some([a, b]) = lens.segment(corner(from), corner(to))
            {
                ui.draw.line(a, b, 1.5, with_alpha(Theme::accent(), 210));
            }
        }
    }
}

fn allowed(handle: Handle, flat: bool) -> bool {
    !flat
        || match handle {
            Handle::Move(axis) | Handle::Stretch(axis, _) => axis < 2,
            Handle::Turn(axis) => axis == 2,
            Handle::Slide => true,
        }
}

fn floor(flat: bool) -> Vec3 {
    if flat { Vec3::Z } else { Vec3::Y }
}

fn nearest(offers: &[(f32, Handle)], flat: bool) -> Option<Handle> {
    let near = offers
        .iter()
        .filter(|(away, handle)| *away < REACH && allowed(*handle, flat));
    near.min_by(|(one, _), (other, _)| one.total_cmp(other))
        .map(|(_, handle)| *handle)
}

fn find(
    at: [f32; 2],
    flat: bool,
    lens: &Lens,
    center: Vec3,
    unit: f32,
    faces: &[(usize, f32, Vec3)],
) -> Option<Handle> {
    let (mut points, mut lines) = (Vec::new(), Vec::new());
    if let Some(middle) = lens.show(center) {
        points.push((distance(at, [middle, middle]) - 3.0, Handle::Slide));
    }
    for (axis, side, point) in faces {
        if let Some(place) = lens.show(*point) {
            points.push((distance(at, [place, place]), Handle::Stretch(*axis, *side)));
        }
    }
    for (index, axis) in AXES.into_iter().enumerate() {
        if let Some(line) = lens.segment(center + axis * unit * 14.0, center + axis * unit * ARROW) {
            lines.push((distance(at, line), Handle::Move(index)));
        }
        for pair in arc(index, center, unit * ARC, lens).windows(2) {
            lines.push((distance(at, [pair[0], pair[1]]) + 1.0, Handle::Turn(index)));
        }
    }
    nearest(&points, flat).or_else(|| nearest(&lines, flat))
}

fn snap(value: f32, step: f32, wanted: bool) -> f32 {
    if wanted {
        (value / step).round() * step
    } else {
        value
    }
}

fn others_of(work: &Work, handle: Handle) -> Vec<(u32, Affine3A, Affine3A)> {
    let tops = work.tops();
    if matches!(handle, Handle::Stretch(..)) || !tops.contains(&work.selection) {
        return Vec::new();
    }
    let others = tops.into_iter().filter(|id| *id != work.selection);
    others
        .filter(|id| work.has_part(*id, "Place"))
        .map(|id| {
            let parent = work.document.state.find(id).map_or(0, |thing| thing.parent);
            (id, work.global(id), work.global(parent))
        })
        .collect()
}

fn boxes(ui: &mut Ui, work: &Work, lens: &Lens) {
    let others = work.live.get("others").and_then(serde_json::Value::as_array);
    for (matrix, corners) in others.into_iter().flatten().filter_map(box_of) {
        outline(ui, lens, &matrix, corners);
    }
}

impl Grab {
    fn new(work: &Work, handle: Handle, lens: &Lens, at: [f32; 2]) -> Option<Self> {
        let id = work.selection;
        let global = work.global(id);
        let parent = work.selected()?.parent;
        let above = if parent == 0 {
            Affine3A::IDENTITY
        } else {
            work.global(parent)
        };
        let center = Vec3::from(global.translation);
        let ray = lens.ray(at);
        let (start, point) = match handle {
            Handle::Move(axis) => (along(AXES[axis], center, ray), center),
            Handle::Slide => (0.0, on_plane(floor(work.flat), center, ray)?),
            Handle::Turn(axis) => (turned(ray, axis, center)?, center),
            Handle::Stretch(axis, _) => {
                let way = Vec3::from(global.matrix3.col(axis)).normalize_or(AXES[axis]);
                (along(way, center, ray), center)
            }
        };
        Some(Self {
            handle,
            local: local_of(&work.part(id, "Place")?),
            global,
            above,
            bounds: work.bounds(),
            start,
            point,
            number: work.document.changes,
            flat: work.flat,
            others: others_of(work, handle),
        })
    }

    fn drag(
        &self,
        lens: &Lens,
        at: [f32; 2],
        exact: bool,
        steps: [f32; 3],
    ) -> Option<(&'static str, Vec3, Option<Vec3>)> {
        let ray = lens.ray(at);
        let center = Vec3::from(self.global.translation);
        let [position, _, scale] = self.local;
        let shifted = |way: Vec3| position + self.above.inverse().transform_vector3(way);
        match self.handle {
            Handle::Move(axis) => {
                let moved = snap(along(AXES[axis], center, ray) - self.start, steps[0], exact);
                Some(("position", shifted(AXES[axis] * moved), None))
            }
            Handle::Slide => {
                let moved = on_plane(floor(self.flat), center, ray)? - self.point;
                let moved = moved.map(|value| snap(value, steps[0], exact));
                Some(("position", shifted(moved), None))
            }
            Handle::Turn(axis) => {
                let angle = turned(ray, axis, center)? - self.start;
                let angle = snap(angle, steps[1].to_radians(), exact);
                let own = Quat::from_mat3(&Mat3::from_cols(
                    Vec3::from(self.global.matrix3.x_axis).normalize_or(Vec3::X),
                    Vec3::from(self.global.matrix3.y_axis).normalize_or(Vec3::Y),
                    Vec3::from(self.global.matrix3.z_axis).normalize_or(Vec3::Z),
                ));
                let (_, above, _) = self.above.to_scale_rotation_translation();
                let turn = above.inverse() * Quat::from_axis_angle(AXES[axis], angle) * own;
                Some(("rotation", degrees(turn), None))
            }
            Handle::Stretch(axis, side) => {
                let column = Vec3::from(self.global.matrix3.col(axis));
                let way = column.normalize_or(AXES[axis]);
                let moved = (along(way, center, ray) - self.start) * side;
                let [low, high] = self.bounds;
                let size = (high[axis] - low[axis]) * column.length();
                let grown = snap(size + moved, steps[2], exact).max(0.01);
                let factor = grown / size.max(1e-4);
                let mut next = scale;
                next[axis] = scale[axis] * factor;
                let fixed = if side > 0.0 { low[axis] } else { high[axis] };
                let kept = column * fixed * (1.0 - factor);
                Some(("scale", next, Some(shifted(kept))))
            }
        }
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, lens: &Lens, usable: bool) -> bool {
    let id = work.selection;
    if work.part(id, "Place").is_none() || work.through_game || (!work.flat && work.is_piece(id)) {
        work.grab = None;
        return false;
    }
    boxes(ui, work, lens);
    let matrix = work.global(id);
    let bounds = work.bounds();
    if bounds[0] != bounds[1] {
        outline(ui, lens, &matrix, bounds);
    }
    let center = Vec3::from(matrix.translation);
    let unit = lens.size_of_pixel(center);
    let faces = faces(&matrix, bounds);
    let found = match &work.grab {
        Some(grab) => Some(grab.handle),
        None if usable => find(ui.pointer.at, work.flat, lens, center, unit, &faces),
        None => None,
    };
    for (axis, way) in AXES.into_iter().enumerate() {
        let lit = |handle| found == Some(handle);
        let color = |handle| {
            if lit(handle) {
                [255, 226, 150, 255]
            } else {
                Theme::AXES[axis]
            }
        };
        let curve = if allowed(Handle::Turn(axis), work.flat) {
            arc(axis, center, unit * ARC, lens)
        } else {
            Vec::new()
        };
        ui.draw.path(
            &curve,
            if lit(Handle::Turn(axis)) { 3.5 } else { 2.0 },
            with_alpha(color(Handle::Turn(axis)), 200),
        );
        if allowed(Handle::Move(axis), work.flat)
            && let Some([from, to]) = lens.segment(center, center + way * unit * ARROW)
        {
            let ink = color(Handle::Move(axis));
            ui.draw
                .line(from, to, if lit(Handle::Move(axis)) { 4.0 } else { 2.5 }, ink);
            let (x, y) = (to[0] - from[0], to[1] - from[1]);
            let length = x.hypot(y).max(1.0);
            if length > 12.0 {
                let (x, y) = (x / length, y / length);
                let tip = [to[0] + x * 9.0, to[1] + y * 9.0];
                let side = |sign: f32| [to[0] - y * 5.0 * sign, to[1] + x * 5.0 * sign];
                ui.draw.triangle([tip, side(1.0), side(-1.0)], ink);
            }
        }
    }
    for (axis, side, point) in &faces {
        if let Some(place) = lens.show(*point) {
            let lit = found == Some(Handle::Stretch(*axis, *side));
            ui.draw.dot(place, if lit { 6.5 } else { 4.5 }, [18, 19, 23, 255]);
            ui.draw.dot(place, if lit { 5.0 } else { 3.0 }, Theme::accent());
        }
    }
    if let Some(place) = lens.show(center) {
        let lit = found == Some(Handle::Slide);
        ui.draw.dot(place, if lit { 8.0 } else { 6.0 }, [18, 19, 23, 220]);
        ui.draw.dot(place, if lit { 6.0 } else { 4.0 }, Theme::text());
    }
    if work.grab.is_none()
        && ui.pressed()
        && let Some(handle) = found
    {
        work.grab = Grab::new(work, handle, lens, ui.pointer.at);
    }
    if !ui.pointer.down {
        work.grab = None;
    }
    if let Some(grab) = &work.grab {
        work.document.keep(&format!("gizmo {}", grab.number), work.now);
    }
    let exact = ui.pointer.modifiers.control != work.prefs.snap;
    let Some(grab) = &work.grab else {
        return found.is_some();
    };
    if ui.movement() != [0.0; 2]
        && let Some((field, value, position)) = grab.drag(lens, ui.pointer.at, exact, work.prefs.steps)
        && value.is_finite()
    {
        let merge = format!("gizmo {}", grab.number);
        let [mut place, mut turn, size] = grab.local;
        match field {
            "position" => place = value,
            "rotation" => turn = value,
            _ => {}
        }
        let step = grab.above * matrix_from(place, turn, size) * grab.global.inverse();
        let others: Vec<_> = grab
            .others
            .iter()
            .map(|(id, global, above)| (*id, place_in(above, &(step * *global))))
            .collect();
        work.set_field(id, "Place", field, triple(value), &merge);
        if let Some(position) = position {
            work.set_field(id, "Place", "position", triple(position), &merge);
        }
        for (id, place) in others {
            work.set_field(id, "Place", "", place, &merge);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_ui::Rect;

    #[test]
    fn a_size_point_on_an_arrow_can_be_taken() {
        let lens = Lens::new(
            &[0.0, 3.0, 8.0, 0.0, -0.35, -0.93, 1.0],
            Rect::new(0.0, 0.0, 800.0, 600.0),
        );
        let center = Vec3::ZERO;
        let unit = lens.size_of_pixel(center);
        let point = Vec3::X * unit * 50.0;
        let faces = [(0, 1.0, point)];
        let place = lens.show(point).unwrap();
        let near = [place[0] + 2.0, place[1] + 3.0];
        assert_eq!(
            find(near, false, &lens, center, unit, &faces),
            Some(Handle::Stretch(0, 1.0))
        );
        let far = lens.show(Vec3::X * unit * 80.0).unwrap();
        assert_eq!(
            find(far, false, &lens, center, unit, &faces),
            Some(Handle::Move(0))
        );
    }
}

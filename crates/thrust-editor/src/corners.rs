use crate::view::{Lens, on_plane};
use crate::work::Work;
use serde_json::{Value, json};
use thrust_core::math::{Vec2, Vec3};
use thrust_play::MOST_CORNERS;
use thrust_ui::{Theme, Ui, with_alpha};

const NEAR: f32 = 9.0;
const FEWEST: usize = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Corner(usize),
    Side(usize),
}

pub struct Pull {
    spot: Spot,
    number: u64,
}

fn read(part: &Value) -> Vec<Vec2> {
    let list = part.get("points").and_then(Value::as_array);
    let points = list.into_iter().flatten().filter_map(|point| {
        let side = |index: usize| point.get(index)?.as_f64().map(|value| value as f32);
        Some(Vec2::new(side(0)?, side(1)?))
    });
    points.collect()
}

fn write(points: &[Vec2]) -> Value {
    let tidy = |value: f32| (f64::from(value) * 10_000.0).round() / 10_000.0;
    points
        .iter()
        .map(|point| json!([tidy(point.x), tidy(point.y)]))
        .collect()
}

fn middle(points: &[Vec2], side: usize) -> Vec2 {
    points[side].midpoint(points[(side + 1) % points.len()])
}

fn nearest(points: &[Vec2], away: impl Fn(Vec2) -> Option<f32>) -> Option<Spot> {
    let best = |spots: Vec<(Spot, Vec2)>| {
        let near = spots
            .into_iter()
            .filter_map(|(spot, point)| Some((spot, away(point)?)))
            .filter(|(_, away)| *away < NEAR);
        near.min_by(|one, two| one.1.total_cmp(&two.1))
            .map(|(spot, _)| spot)
    };
    let corners = points.iter().enumerate();
    let corners = corners.map(|(index, point)| (Spot::Corner(index), *point));
    best(corners.collect()).or_else(|| {
        if points.len() < FEWEST || points.len() >= MOST_CORNERS {
            return None;
        }
        let sides = 0..points.len();
        best(
            sides
                .map(|side| (Spot::Side(side), middle(points, side)))
                .collect(),
        )
    })
}

fn put(points: &mut Vec<Vec2>, spot: Spot, to: Vec2) -> Spot {
    match spot {
        Spot::Corner(index) => {
            if let Some(point) = points.get_mut(index) {
                *point = to;
            }
            spot
        }
        Spot::Side(side) => {
            let index = (side + 1).min(points.len());
            points.insert(index, to);
            Spot::Corner(index)
        }
    }
}

fn pull(ui: &Ui, work: &mut Work, lens: &Lens, points: &mut Vec<Vec2>, usable: bool) -> Option<Spot> {
    let id = work.selection;
    let place = work.global(id);
    let at = ui.pointer.at;
    let away = |point: Vec3| {
        let shown = lens.show(point)?;
        Some((at[0] - shown[0]).hypot(at[1] - shown[1]) / ui.reach())
    };
    if !ui.pointer.down {
        work.pull = None;
    }
    let Some(held) = &work.pull else {
        let free = away(place.translation.into()).is_none_or(|away| away > NEAR);
        let found = nearest(points, |point| away(place.transform_point3(point.extend(0.0))));
        let found = found.filter(|_| usable && free)?;
        if !ui.pressed() {
            return Some(found);
        }
        let number = work.document.changes;
        if let (true, Spot::Corner(index)) = (ui.pointer.modifiers.alt, found) {
            if points.len() > FEWEST {
                points.remove(index);
                work.set_field(id, "Polygon", "points", write(points), "");
            }
            return Some(found);
        }
        work.pull = Some(Pull { spot: found, number });
        return Some(found);
    };
    let (spot, number) = (held.spot, held.number);
    if !ui.travelled() || ui.movement() == [0.0; 2] {
        return Some(spot);
    }
    let mut to = on_plane(Vec3::Z, place.translation.into(), lens.ray(at))?;
    if ui.pointer.modifiers.control != work.prefs.snap {
        let step = work.prefs.steps[0].max(1e-3);
        to = ((to / step).round() * step).with_z(to.z);
    }
    let own = place.inverse().transform_point3(to).truncate();
    if !own.is_finite() {
        return Some(spot);
    }
    let spot = put(points, spot, own);
    work.pull = Some(Pull { spot, number });
    let merge = format!("corner {number}");
    work.set_field(id, "Polygon", "points", write(points), &merge);
    Some(spot)
}

pub fn show(ui: &mut Ui, work: &mut Work, lens: &Lens, usable: bool) -> bool {
    let id = work.selection;
    let single = work.chosen().len() == 1 && work.has_part(id, "Polygon");
    if !single || !work.flat || work.through_game || work.running {
        work.pull = None;
        return false;
    }
    let Some(part) = work.part(id, "Polygon") else {
        return false;
    };
    let mut points = read(&part);
    let held = pull(ui, work, lens, &mut points, usable);
    let place = work.global(id);
    let shown = |point: Vec2| lens.show(place.transform_point3(point.extend(0.0)));
    let ink = Theme::live();
    let count = points.len();
    for side in 0..count {
        if let (Some(from), Some(to)) = (shown(points[side]), shown(points[(side + 1) % count])) {
            ui.draw.line(from, to, 1.5, with_alpha(ink, 170));
        }
        if (FEWEST..MOST_CORNERS).contains(&count)
            && let Some(spot) = shown(middle(&points, side))
        {
            let size = if held == Some(Spot::Side(side)) { 6.0 } else { 3.0 };
            ui.draw.dot(spot, size, with_alpha(ink, 170));
        }
    }
    for (index, point) in points.iter().enumerate() {
        if let Some(spot) = shown(*point) {
            let own = held == Some(Spot::Corner(index));
            let ink = if own && ui.pointer.modifiers.alt && count > FEWEST {
                Theme::warn()
            } else {
                ink
            };
            ui.draw.dot(spot, 7.0, [18, 19, 23, 230]);
            ui.draw.dot(spot, if own { 7.0 } else { 5.0 }, ink);
        }
    }
    held.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Vec<Vec2> {
        [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]
            .map(Vec2::from)
            .into()
    }

    #[test]
    fn corners_come_before_the_middles_of_sides() {
        let points = square();
        let from = |at: Vec2| nearest(&points, |point| Some(point.distance(at)));
        assert_eq!(from(Vec2::new(98.0, 3.0)), Some(Spot::Corner(1)));
        assert_eq!(from(Vec2::new(2.0, 51.0)), Some(Spot::Side(3)));
        assert_eq!(from(Vec2::new(50.0, 50.0)), None);
    }

    #[test]
    fn a_pulled_side_gets_one_new_corner_in_its_place() {
        let mut points = square();
        let spot = put(&mut points, Spot::Side(3), Vec2::new(-20.0, 50.0));
        assert_eq!((spot, points.len()), (Spot::Corner(4), 5));
        let spot = put(&mut points, spot, Vec2::new(-30.0, 50.0));
        assert_eq!((spot, points.len()), (Spot::Corner(4), 5));
        assert_eq!(points[4], Vec2::new(-30.0, 50.0));
        assert_eq!(read(&json!({ "points": write(&points) })), points);
    }
}

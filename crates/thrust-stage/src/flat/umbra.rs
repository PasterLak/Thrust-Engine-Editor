use crate::solids::holds;
use std::f32::consts::TAU;
use thrust_core::math::Vec2;

pub const ANGLES: usize = 1024;

fn cast(lamp: Vec2, shape: &[Vec2], own: &mut [f32], line: &mut [f32]) {
    let mut touched = Vec::new();
    let next = shape.iter().cycle().skip(1);
    for (from, to) in shape.iter().zip(next) {
        let (from, way) = (*from - lamp, *to - *from);
        let first = from.to_angle();
        let mut span = (from + way).to_angle() - first;
        span -= (span / TAU).round() * TAU;
        let (low, high) = (first.min(first + span), first.max(first + span));
        let bin = |angle: f32| (angle / TAU * ANGLES as f32 - 0.5).ceil() as i32;
        for index in bin(low)..bin(high) {
            let toward = Vec2::from_angle((index as f32 + 0.5) / ANGLES as f32 * TAU);
            let across = toward.perp_dot(way);
            if across.abs() < 1e-9 {
                continue;
            }
            let index = index.rem_euclid(ANGLES as i32) as usize;
            let far = from.perp_dot(way) / across;
            if own[index] == 0.0 {
                touched.push(index);
            }
            own[index] = own[index].max(far);
        }
    }
    for index in touched {
        line[index] = line[index].min(std::mem::take(&mut own[index]));
    }
}

pub fn lines(lamps: &[[f32; 4]], shapes: &[Vec<Vec2>]) -> Vec<f32> {
    let mut all = Vec::with_capacity(lamps.len() * ANGLES);
    let mut own = vec![0.0; ANGLES];
    for [x, y, reach, _] in lamps {
        let lamp = Vec2::new(*x, *y);
        let mut line = vec![reach * 2.0; ANGLES];
        for shape in shapes {
            let low = shape.iter().copied().fold(Vec2::INFINITY, Vec2::min);
            let high = shape.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max);
            let near = lamp.clamp(low, high).distance(lamp) < *reach;
            if near && !holds(shape, lamp) {
                cast(lamp, shape, &mut own, &mut line);
            }
        }
        all.append(&mut line);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_is_lit_itself_and_dark_behind() {
        let shape = [[2.0, -1.0], [3.0, -1.0], [3.0, 1.0], [2.0, 1.0]].map(Vec2::from);
        let line = lines(&[[0.0, 0.0, 10.0, 0.0]], &[shape.to_vec()]);
        assert!((line[0] - 3.0).abs() < 0.01 && (line[ANGLES - 1] - 3.0).abs() < 0.01);
        assert!((line[ANGLES / 2] - 20.0).abs() < 1e-3);
        let edge = (1.0_f32 / 2.0).atan() / TAU * ANGLES as f32;
        assert!(line[edge as usize - 1] < 3.0 && line[edge as usize + 1] > 19.0);
        let inside = lines(&[[2.5, 0.0, 10.0, 0.0]], &[shape.to_vec()]);
        assert!(inside.iter().all(|far| *far == 20.0));
    }

    #[test]
    fn nothing_shines_through_a_shape_in_any_direction() {
        for turn in 0..40 {
            let way = Vec2::from_angle(turn as f32 * 0.157);
            let middle = way * 4.0;
            let side = way.perp();
            let shape = vec![
                middle - way - side,
                middle + way - side,
                middle + way + side,
                middle - way + side,
            ];
            let line = lines(&[[0.0, 0.0, 30.0, 0.0]], &[shape]);
            let index = (way.to_angle().rem_euclid(TAU) / TAU * ANGLES as f32) as usize % ANGLES;
            for near in [index + ANGLES - 20, index, index + 20] {
                assert!(line[near % ANGLES] < 5.3, "{turn}");
            }
        }
    }
}

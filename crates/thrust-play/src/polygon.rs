use crate::part;
use thrust_core::math::{Vec2, Vec3};

pub const MOST_CORNERS: usize = 256;
const THIN: f32 = 1e-7;

pub struct Polygon {
    pub points: Vec<Vec2>,
    pub filled: bool,
    pub color: Vec3,
    pub opacity: f32,
    pub layer: i32,
}
part!(Polygon {
    points: vec![
        Vec2::new(-0.5, -0.5),
        Vec2::new(0.5, -0.5),
        Vec2::new(0.5, 0.1),
        Vec2::new(0.0, 0.5),
        Vec2::new(-0.5, 0.1)
    ],
    filled: true,
    color: Vec3::new(0.45, 0.62, 0.38),
    opacity: 1.0,
    layer: 0,
});

fn area(points: &[Vec2]) -> f32 {
    let next = points.iter().cycle().skip(1);
    let pairs = points.iter().zip(next);
    pairs.map(|(from, to)| from.perp_dot(*to)).sum::<f32>() * 0.5
}

fn turn(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).perp_dot(c - b)
}

fn within(point: Vec2, corners: [Vec2; 3]) -> bool {
    let [a, b, c] = corners;
    turn(a, b, point) >= -THIN && turn(b, c, point) >= -THIN && turn(c, a, point) >= -THIN
}

pub fn triangles(points: &[Vec2]) -> Vec<[Vec2; 3]> {
    let mut left: Vec<Vec2> = Vec::new();
    for point in points.iter().take(MOST_CORNERS).filter(|point| point.is_finite()) {
        if left
            .last()
            .is_none_or(|last| last.distance_squared(*point) > THIN)
        {
            left.push(*point);
        }
    }
    if area(&left) < 0.0 {
        left.reverse();
    }
    let mut found = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let corners = |index: usize| {
            let before = left[(index + count - 1) % count];
            [before, left[index], left[(index + 1) % count]]
        };
        let ear = |index: &usize| {
            let own = corners(*index);
            let others = left.iter().filter(|point| !own.contains(point));
            turn(own[0], own[1], own[2]) > THIN && !others.into_iter().any(|point| within(*point, own))
        };
        let flat = |index: &usize| {
            let [a, b, c] = corners(*index);
            turn(a, b, c).abs() <= THIN
        };
        if let Some(index) = (0..count).find(flat) {
            left.remove(index);
            continue;
        }
        let Some(index) = (0..count).find(ear) else {
            return found;
        };
        found.push(corners(index));
        left.remove(index);
    }
    if let [a, b, c] = left[..]
        && turn(a, b, c) > THIN
    {
        found.push([a, b, c]);
    }
    found
}

pub fn holds(points: &[Vec2], point: Vec2) -> bool {
    let next = points.iter().cycle().skip(1);
    let crossed = points.iter().zip(next).filter(|(from, to)| {
        let passes = (from.y > point.y) != (to.y > point.y);
        passes && point.x < (to.x - from.x) * (point.y - from.y) / (to.y - from.y) + from.x
    });
    crossed.count() % 2 == 1
}

impl Polygon {
    pub fn triangles(&self) -> Vec<[Vec2; 3]> {
        triangles(&self.points)
    }

    pub fn bounds(&self) -> [Vec2; 2] {
        let points = self.points.iter().copied();
        let low = points.clone().reduce(Vec2::min).unwrap_or(Vec2::splat(-0.5));
        [low, points.reduce(Vec2::max).unwrap_or(Vec2::splat(0.5))]
    }

    pub fn holds(&self, point: Vec2) -> bool {
        holds(&self.points, point)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(found: &[[Vec2; 3]]) -> f32 {
        found.iter().map(|corners| area(corners)).sum()
    }

    #[test]
    fn a_hollow_shape_is_cut_without_filling_the_hollow() {
        let shape = [
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 3.0],
            [3.0, 3.0],
            [3.0, 1.0],
            [1.0, 1.0],
            [1.0, 3.0],
            [0.0, 3.0],
        ];
        let mut points = shape.map(Vec2::from).to_vec();
        for _ in 0..2 {
            let found = triangles(&points);
            assert_eq!(found.len(), 6);
            assert!((size(&found) - 8.0).abs() < 1e-4);
            points.reverse();
        }
        let polygon = Polygon {
            points,
            ..Polygon::default()
        };
        assert!(polygon.holds(Vec2::new(0.5, 2.0)) && !polygon.holds(Vec2::new(2.0, 2.0)));
        assert_eq!(polygon.bounds(), [Vec2::ZERO, Vec2::new(4.0, 3.0)]);
    }

    #[test]
    fn broken_shapes_end_quietly() {
        assert!(triangles(&[]).is_empty() && triangles(&[Vec2::ZERO; 9]).is_empty());
        let line: Vec<_> = (0..5).map(|x| Vec2::new(x as f32, 0.0)).collect();
        assert!(triangles(&line).is_empty());
        let crossed = [[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]].map(Vec2::from);
        assert!(triangles(&crossed).len() <= 2);
    }
}

use super::gpu::Quad;
use super::{Flat, Piece};
use thrust_core::math::{Affine3A, Vec2};
use thrust_play::Polygon;

const TRIANGLE: f32 = 2.0;

fn inner(points: &[Vec2], from: Vec2, to: Vec2) -> bool {
    let next = points.iter().cycle().skip(1);
    let mut sides = points.iter().zip(next);
    !sides.any(|(a, b)| (*a == from && *b == to) || (*a == to && *b == from))
}

impl Flat {
    pub(super) fn polygon(&mut self, matrix: &Affine3A, polygon: &Polygon) {
        if !polygon.filled {
            return;
        }
        let [red, green, blue] = polygon.color.to_array();
        let color = [red, green, blue, polygon.opacity.clamp(0.0, 1.0)];
        for [a, b, c] in polygon.triangles() {
            let sides = [(a, b), (b, c), (c, a)].into_iter().enumerate();
            let inside = sides.filter(|(_, (from, to))| inner(&polygon.points, *from, *to));
            let mask: u32 = inside.map(|(side, _)| 1 << side).sum();
            let [a, b, c] = [a, b, c].map(|point| matrix.transform_point3(point.extend(0.0)).truncate());
            let across = (b - a) * 0.5;
            let up = (c - (a + b) * 0.5) * 0.5;
            let middle = (a + b) * 0.5 + up;
            self.pieces.push(Piece {
                layer: polygon.layer,
                page: 0,
                foot: 0.0,
                quad: Quad {
                    axes: [across.x, across.y, up.x, up.y],
                    place: [middle.x, middle.y, TRIANGLE, mask as f32],
                    source: [0.0; 4],
                    color,
                },
            });
        }
    }
}

use super::{Flat, PLAIN, Piece, quad};
use thrust_core::math::{Affine3A, Vec2};
use thrust_play::{Figure, Sparks};

impl Flat {
    pub(super) fn sparks(&mut self, matrix: &Affine3A, sparks: &Sparks, time: f32) {
        let kind = match sparks.figure {
            Figure::Rounded => PLAIN,
            figure => figure as u32 as f32,
        };
        let pieces = sparks.alive(time).map(|spark| {
            let between = |from: f32, to: f32| from + (to - from) * spark.age;
            let half = Vec2::splat(between(sparks.size, sparks.last_size).max(0.0) * 0.5);
            let [red, green, blue] = sparks.color.lerp(sparks.last_color, spark.age).to_array();
            let opacity = between(sparks.opacity, sparks.last_opacity).clamp(0.0, 1.0);
            let color = [red, green, blue, opacity];
            Piece {
                layer: sparks.layer,
                page: 0,
                foot: 0.0,
                quad: quad(matrix, spark.at, half, [kind, 0.0], [0.0; 4], color),
            }
        });
        self.pieces.extend(pieces);
    }
}

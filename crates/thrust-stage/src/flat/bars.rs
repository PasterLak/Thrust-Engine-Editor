use super::{Flat, Piece, ROUND, quad};
use thrust_core::math::{Affine3A, Vec2, Vec2Swizzles, Vec3};
use thrust_play::{Bar, Figure, Gauge, Sprite};

const GAP: f32 = 0.12;
const CIRCLE: f32 = 1.0;

impl Flat {
    pub(super) fn bar(&mut self, matrix: &Affine3A, sprite: &Sprite, bar: &Bar, color: Vec3) {
        let across = matrix.transform_vector3(Vec3::X);
        let up = matrix.transform_vector3(Vec3::Y);
        let size = Vec2::new(across.length(), up.length());
        if size.min_element() <= 0.0 {
            return;
        }
        let mut own = *matrix;
        own.matrix3.x_axis = (across / size.x).into();
        own.matrix3.y_axis = (up / size.y).into();
        let upright = bar.gauge == Gauge::Column;
        let size = if upright { size.yx() } else { size };
        if upright {
            own *= Affine3A::from_rotation_z(std::f32::consts::FRAC_PI_2);
        }
        let gap = size.min_element() * GAP;
        let room = size - gap * 2.0;
        let wide = room.x * bar.share();
        let from = room.x * -0.5;
        let round = sprite.figure != Figure::Square || !sprite.picture.is_empty();
        let corner = if round { wide.min(room.y) * 0.3 } else { 0.0 };
        let [red, green, blue] = color.to_array();
        let color = [red, green, blue, sprite.opacity.clamp(0.0, 1.0)];
        if wide > 1e-4 {
            let half = Vec2::new(wide, room.y) * 0.5;
            self.pieces.push(Piece {
                layer: sprite.layer,
                page: 0,
                foot: 0.0,
                quad: quad(
                    &own,
                    Vec2::new(from + wide * 0.5, 0.0),
                    half,
                    [ROUND, corner],
                    [0.0; 4],
                    color,
                ),
            });
        }
        if bar.slides && bar.handle {
            let grown = if bar.over || bar.down { 1.4 } else { 1.2 };
            let half = Vec2::splat(size.y * grown * 0.5);
            self.pieces.push(Piece {
                layer: sprite.layer,
                page: 0,
                foot: 0.0,
                quad: quad(
                    &own,
                    Vec2::new(from + wide, 0.0),
                    half,
                    [CIRCLE, 0.0],
                    [0.0; 4],
                    [1.0; 4],
                ),
            });
        }
    }
}

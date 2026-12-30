use super::gpu::{LAMPS, Mood};
use super::pictures::Shown;
use super::{BRIGHT, Flat, Frame, PICTURE, PLAIN, Piece, quad};
use crate::eye::matrix_of;
use thrust_core::Result;
use thrust_core::math::{Affine3A, Vec2, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::{Backdrop, Lamp, Space};

const MOST: i32 = 64;
const JOINT: f32 = 1e-3;
const GLOW: f32 = 0.1;

fn along(from: f32, side: f32, middle: f32, half: f32) -> std::ops::RangeInclusive<i32> {
    let side = side.max(1e-3);
    let first = ((middle - half - from) / side - 0.5).ceil();
    let last = ((middle + half - from) / side + 0.5).floor();
    let first = first.clamp(-1e6, 1e6) as i32;
    first..=(last.clamp(-1e6, 1e6) as i32).min(first + MOST)
}

pub fn spread(matrix: &Affine3A, backdrop: &Backdrop, frame: &Frame, time: f32) -> Vec<Affine3A> {
    let side = Vec2::new(
        matrix.transform_vector3(Vec3::X).length(),
        matrix.transform_vector3(Vec3::Y).length(),
    );
    let follow = if frame.game { backdrop.depth } else { 0.0 };
    let mut shift = frame.middle * follow + backdrop.drift * time;
    let endless = [backdrop.across, backdrop.upward];
    for (axis, _) in endless.iter().enumerate().filter(|(_, endless)| **endless) {
        shift[axis] =
            (shift[axis] - frame.middle[axis]).rem_euclid(side[axis].max(1e-3)) + frame.middle[axis];
    }
    let mut first = *matrix;
    first.translation += thrust_core::math::Vec3A::from(shift.extend(0.0));
    let own = |axis: usize| {
        if endless[axis] {
            along(
                first.translation[axis],
                side[axis],
                frame.middle[axis],
                frame.half[axis],
            )
        } else {
            0..=0
        }
    };
    let (columns, rows) = (own(0), own(1));
    let mut copies = Vec::new();
    for row in rows {
        for column in columns.clone() {
            let mut copy = first;
            copy.translation.x += column as f32 * side.x;
            copy.translation.y += row as f32 * side.y;
            if endless[0] {
                copy.matrix3.x_axis *= 1.0 + JOINT;
            }
            copies.push(copy);
        }
    }
    copies
}

pub fn framed(matrix: &Affine3A, border: f32, shown: &Shown, color: [f32; 4]) -> Vec<super::Quad> {
    let size = Vec2::new(shown.size[0] as f32, shown.size[1] as f32).max(Vec2::ONE);
    let side = Vec2::new(
        matrix.transform_vector3(Vec3::X).length(),
        matrix.transform_vector3(Vec3::Y).length(),
    )
    .max(Vec2::splat(1e-4));
    let inside = (border / size).min(Vec2::splat(0.5));
    let own = (border / size.min_element() * side.min_element() / side).min(Vec2::splat(0.5));
    let cuts = |edge: f32| [0.0, edge, 1.0 - edge, 1.0];
    let (left, top, right, bottom) = (shown.source[0], shown.source[1], shown.source[2], shown.source[3]);
    let (across, down) = (cuts(own.x), cuts(own.y));
    let (over, under) = (cuts(inside.x), cuts(inside.y));
    let mut quads = Vec::new();
    for row in 0..3 {
        for column in 0..3 {
            let low = Vec2::new(across[column], down[row]);
            let high = Vec2::new(across[column + 1], down[row + 1]);
            if (high - low).min_element() <= 0.0 {
                continue;
            }
            let middle = (low + high) * 0.5 - 0.5;
            let source = [
                left + (right - left) * over[column],
                top + (bottom - top) * under[row],
                left + (right - left) * over[column + 1],
                top + (bottom - top) * under[row + 1],
            ];
            let middle = Vec2::new(middle.x, -middle.y);
            quads.push(quad(
                matrix,
                middle,
                (high - low) * 0.5,
                [PICTURE, 0.0],
                source,
                color,
            ));
        }
    }
    quads
}

impl Flat {
    pub(super) fn settle(&mut self, from: usize, foot: f32, bright: bool) {
        for piece in &mut self.pieces[from..] {
            piece.foot = foot;
            if bright {
                piece.quad.place[2] += BRIGHT;
            }
        }
    }

    pub(super) fn sort(&mut self, by_height: bool) {
        if by_height {
            self.pieces
                .sort_by(|one, two| one.layer.cmp(&two.layer).then(two.foot.total_cmp(&one.foot)));
        } else {
            self.pieces.sort_by_key(|piece| piece.layer);
        }
    }

    pub(super) fn shine(
        &mut self,
        world: &mut World,
        places: &crate::eye::Known,
        frame: &Frame,
    ) -> Result<Mood> {
        let mut mood = Mood {
            light: 1.0,
            places: Vec::new(),
            colors: Vec::new(),
            shade: Vec::new(),
        };
        let space = world
            .resource::<Space>()
            .map(|space| (space.light, space.back, space.shadows));
        let Some((light, back, shadows)) = space.filter(|(light, ..)| *light < 1.0 && !frame.only_screen)
        else {
            return Ok(mood);
        };
        mood.light = light.max(0.0);
        let mut query = world.query::<(Entity, &Lamp), ()>()?;
        let lamps = query.on(world)?;
        let lamps: Vec<_> = lamps
            .iter()
            .map(|(entity, lamp)| (entity, lamp.color * lamp.power.max(0.0) * GLOW, lamp.reach))
            .collect();
        for (entity, color, reach) in lamps {
            let place = matrix_of(world, places, entity).translation;
            let away = (Vec2::new(place.x, place.y) - frame.middle).abs() - frame.half;
            if reach > 0.0 && away.max_element() < reach && mood.places.len() < LAMPS {
                mood.places.push([place.x, place.y, reach, f32::from(shadows)]);
                mood.colors.push([color.x, color.y, color.z, 0.0]);
            }
        }
        if shadows && !mood.places.is_empty() {
            let shapes = self.solids.shapes(world, places, false)?;
            mood.shade = super::umbra::lines(&mood.places, &shapes);
        }
        let matrix = Affine3A::from_translation(frame.middle.extend(0.0));
        let color = [back.x, back.y, back.z, 1.0];
        self.pieces.push(Piece {
            layer: i32::MIN,
            page: 0,
            foot: 0.0,
            quad: quad(&matrix, Vec2::ZERO, frame.half, [PLAIN, 0.0], [0.0; 4], color),
        });
        Ok(mood)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(x: f32) -> Frame {
        Frame {
            middle: Vec2::new(x, 0.0),
            half: Vec2::new(8.0, 5.0),
            game: true,
            only_screen: false,
            anchors: true,
            glass: (Vec2::new(x, 0.0), 1.0),
        }
    }

    #[test]
    fn an_endless_backdrop_always_covers_the_view() {
        let matrix = Affine3A::from_scale(Vec3::new(6.0, 3.0, 1.0));
        let backdrop = Backdrop {
            depth: 0.4,
            drift: Vec2::new(-1.3, 0.0),
            ..Backdrop::default()
        };
        for step in 0..200 {
            let (at, time) = (step as f32 * 7.3 - 500.0, step as f32 * 0.77);
            let copies = spread(&matrix, &backdrop, &frame(at), time);
            let edges = copies.iter().map(|copy| copy.translation.x);
            let low = edges.clone().fold(f32::MAX, f32::min) - 3.0;
            let high = edges.fold(f32::MIN, f32::max) + 3.0;
            assert!(
                low <= at - 8.0 + 0.01 && high >= at + 8.0 - 0.01,
                "{low} {high} {at}"
            );
            assert!(copies.len() <= 5);
        }
    }

    #[test]
    fn a_frame_keeps_its_corners_when_it_grows() {
        let shown = Shown {
            page: 1,
            source: [0.0, 0.0, 1.0, 1.0],
            size: [32, 32],
        };
        let wide = |width: f32| {
            let matrix = Affine3A::from_scale(Vec3::new(width, 1.0, 1.0));
            framed(&matrix, 8.0, &shown, [1.0; 4])
        };
        let (short, long) = (wide(2.0), wide(6.0));
        assert_eq!((short.len(), long.len()), (9, 9));
        assert!((short[0].axes[0] - long[0].axes[0]).abs() < 1e-5);
        assert!((short[0].axes[0] - 0.125).abs() < 1e-5);
        assert_eq!(long[4].source, [0.25, 0.25, 0.75, 0.75]);
    }
}

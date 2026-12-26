use super::{Flat, PLAIN, Piece, quad};
use crate::strands::strands;
use std::collections::HashMap;
use thrust_core::Result;
use thrust_core::math::{Affine3A, Quat, Vec2};
use thrust_ecs::{Entity, World};
use thrust_play::Sprite;

impl Flat {
    pub(super) fn strands(&mut self, world: &mut World, places: &HashMap<u32, Entity>) -> Result<()> {
        for strand in strands(world, places, true)? {
            let layer = world
                .get::<Sprite>(strand.entity)
                .map_or(0, |sprite| sprite.layer);
            let [red, green, blue] = strand.color.to_array();
            let pairs = strand.points.iter().zip(strand.points.iter().skip(1));
            let pieces = pairs.map(|(from, to)| {
                let way = (*to - *from).truncate();
                let turn = Quat::from_rotation_z(way.y.atan2(way.x));
                let matrix = Affine3A::from_rotation_translation(turn, (*from + *to) * 0.5);
                let half = Vec2::new(way.length() + strand.width * 0.5, strand.width) * 0.5;
                Piece {
                    layer,
                    page: 0,
                    foot: from.y.min(to.y),
                    quad: quad(
                        &matrix,
                        Vec2::ZERO,
                        half,
                        [PLAIN, 0.0],
                        [0.0; 4],
                        [red, green, blue, 1.0],
                    ),
                }
            });
            self.pieces.extend(pieces);
        }
        Ok(())
    }
}

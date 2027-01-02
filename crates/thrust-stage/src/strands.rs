use crate::eye::matrix_of;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::Arc;
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
use thrust_play::{Bond, Gravity, Joint, Name, RopeLine, RopeLines, split_reference};

const PIECES: usize = 14;
const COILS: usize = 8;
const STEPS: usize = 8;

pub struct Strand {
    pub entity: Entity,
    pub coil: bool,
    pub points: Vec<Vec3>,
    pub joined: Option<Arc<RopeLine>>,
    pub width: f32,
    pub color: Vec3,
}

impl Strand {
    pub fn pairs(&self) -> impl Iterator<Item = (&Vec3, &Vec3)> {
        let joined = |piece: usize| {
            let line = self.joined.as_ref();
            line.is_none_or(|line| line.joined.get(piece) == Some(&true))
        };
        let pairs = self.points.iter().zip(self.points.iter().skip(1));
        pairs
            .enumerate()
            .filter(move |(piece, _)| joined(*piece))
            .map(|(_, pair)| pair)
    }
}

fn hang(from: Vec3, to: Vec3, length: f32, down: Vec3) -> Vec<Vec3> {
    let points = |sag: f32| {
        (0..=PIECES).map(move |index| {
            let share = index as f32 / PIECES as f32;
            from.lerp(to, share) + down * (4.0 * sag * share * (1.0 - share))
        })
    };
    let long = |sag: f32| {
        let pairs = points(sag).zip(points(sag).skip(1));
        pairs.map(|(one, two)| one.distance(two)).sum::<f32>()
    };
    let (mut low, mut high) = (0.0, length);
    for _ in 0..14 {
        let middle = (low + high) * 0.5;
        if long(middle) < length {
            low = middle;
        } else {
            high = middle;
        }
    }
    points(low).collect()
}

fn coil(from: Vec3, to: Vec3, width: f32, flat: bool) -> Vec<Vec3> {
    let way = (to - from).normalize_or(Vec3::Y);
    let side = if flat {
        Vec3::new(-way.y, way.x, 0.0)
    } else {
        way.any_orthonormal_vector()
    };
    let up = if flat { Vec3::ZERO } else { way.cross(side) };
    let steps = if flat { 4 } else { STEPS };
    let count = COILS * steps;
    let ring = (0..=count).map(|index| {
        let share = index as f32 / count as f32;
        let (sin, cos) = (index as f32 / steps as f32 * TAU).sin_cos();
        from.lerp(to, 0.08 + share * 0.84) + (side * sin + up * cos) * width * 3.0
    });
    std::iter::once(from).chain(ring).chain([to]).collect()
}

pub fn strands(world: &mut World, places: &crate::eye::Known, flat: bool) -> Result<Vec<Strand>> {
    let lines: HashMap<_, _> = match world.resource::<RopeLines>() {
        Some(lines) if !flat => lines.0.clone(),
        _ => HashMap::new(),
    };
    let mut query = world.query::<(Entity, &Joint), ()>()?;
    let shown = query.on(world)?;
    let laid = |entity: &Entity| lines.get(entity);
    let shown = shown.iter().filter(|(entity, joint)| {
        joint.kind.is_strand() && joint.width > 0.0 && (!joint.broken || laid(entity).is_some())
    });
    let shown: Vec<_> = shown.map(|(entity, _)| entity).collect();
    if shown.is_empty() {
        return Ok(Vec::new());
    }
    let mut query = world.query::<(Entity, &Name), ()>()?;
    let names = query.on(world)?;
    let mut named: HashMap<String, Vec<Entity>> = HashMap::new();
    for (entity, name) in names.iter() {
        named.entry(name.text.clone()).or_default().push(entity);
    }
    let down = world
        .resource::<Gravity>()
        .map_or(Vec3::NEG_Y, |gravity| gravity.pull.normalize_or_zero());
    let strand = |entity: Entity| {
        let joint = world.get::<Joint>(entity)?;
        if let Some(line) = laid(&entity) {
            return Some(Strand {
                entity,
                coil: false,
                points: line.points.clone(),
                joined: Some(line.clone()),
                width: joint.width,
                color: joint.color,
            });
        }
        let own = matrix_of(world, places, entity);
        let middle = Vec3::from(own.translation);
        let number = split_reference(&joint.to).1.unwrap_or(joint.partner);
        let known = places.get(&number).filter(|_| number != 0);
        let far = if joint.to.is_empty() {
            if joint.made {
                joint.rest
            } else {
                middle + joint.there
            }
        } else {
            let others = named.get(&joint.to).into_iter().flatten().copied();
            let others = others.filter(|other| *other != entity);
            let matrix = match known {
                Some(known) => matrix_of(world, places, *known),
                None => {
                    let matrices = others.map(|other| matrix_of(world, places, other));
                    let away = |matrix: &thrust_core::math::Affine3A| {
                        Vec3::from(matrix.translation).distance_squared(middle)
                    };
                    matrices.min_by(|one, two| away(one).total_cmp(&away(two)))?
                }
            };
            matrix.transform_point3(joint.there)
        };
        let level = |point: Vec3| if flat { point.with_z(0.0) } else { point };
        let (from, to) = (level(own.transform_point3(joint.here)), level(far));
        let straight = from.distance(to);
        let length = match joint.length {
            length if length > 0.0 => length,
            _ if joint.made => joint.reach,
            _ => straight,
        };
        let points = if joint.kind == Bond::Spring {
            coil(from, to, joint.width, flat)
        } else {
            hang(from, to, length.max(straight), down)
        };
        Some(Strand {
            entity,
            coil: joint.kind == Bond::Spring,
            points,
            joined: None,
            width: joint.width,
            color: joint.color,
        })
    };
    Ok(shown.into_iter().filter_map(strand).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loose_rope_hangs_as_long_as_it_is() {
        let points = hang(Vec3::ZERO, Vec3::X * 2.0, 3.0, Vec3::NEG_Y);
        let pairs = points.iter().zip(points.iter().skip(1));
        let long: f32 = pairs.map(|(one, two)| one.distance(*two)).sum();
        assert!((long - 3.0).abs() < 0.01, "{long}");
        assert!(points[PIECES / 2].y < -0.8);
        let tight = hang(Vec3::ZERO, Vec3::X * 2.0, 2.0, Vec3::NEG_Y);
        assert!(tight.iter().all(|point| point.y.abs() < 0.03));
    }
}

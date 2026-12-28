use crate::eye::matrix_of;
use crate::physics::{Form, colliders};
use std::collections::HashMap;
use thrust_core::Result;
use thrust_core::math::{Affine3A, Vec2};
use thrust_ecs::{Entity, World};
use thrust_play::{Body, Collider, Figure, Look, Motion, Polygon, Sprite, Text, TileKind, Tiles, triangles};

const ROUND: usize = 14;

struct Map {
    map: String,
    kinds: String,
    shapes: Vec<Vec<Vec2>>,
    seen: bool,
}

#[derive(Default)]
pub struct Solids {
    maps: HashMap<Entity, Map>,
}

fn square(low: Vec2, high: Vec2) -> Vec<Vec2> {
    vec![low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)]
}

fn figure(figure: Figure) -> Vec<Vec2> {
    let half = Vec2::splat(0.5);
    match figure {
        Figure::Square | Figure::Rounded => square(-half, half),
        Figure::Triangle => vec![-half, Vec2::new(0.5, -0.5), Vec2::new(0.0, 0.5)],
        Figure::Circle => {
            let spot = |index: usize| Vec2::from_angle(index as f32 / ROUND as f32 * std::f32::consts::TAU);
            (0..ROUND).map(|index| spot(index) * 0.5).collect()
        }
    }
}

fn cells(tiles: &Tiles) -> Vec<Vec<Vec2>> {
    let solid = |cell| TileKind::of(&tiles.kinds, cell) == TileKind::Solid;
    let blocks = Tiles::blocks_of(&tiles.map, solid).into_iter();
    let blocks = blocks.map(|[low, high]| square(low, high));
    let slopes = Tiles::slopes(&tiles.map, &tiles.kinds).into_iter();
    blocks.chain(slopes.map(|corners| corners.to_vec())).collect()
}

fn placed(matrix: &Affine3A, points: &[Vec2]) -> Vec<Vec2> {
    let spot = |point: &Vec2| matrix.transform_point3(point.extend(0.0)).truncate();
    let mut points: Vec<_> = points.iter().map(spot).collect();
    let next = points.iter().cycle().skip(1);
    let area: f32 = points.iter().zip(next).map(|(from, to)| from.perp_dot(*to)).sum();
    if area < 0.0 {
        points.reverse();
    }
    points
}

impl Solids {
    pub fn shapes(
        &mut self,
        world: &mut World,
        places: &HashMap<u32, Entity>,
        only_fixed: bool,
    ) -> Result<Vec<Vec<Vec2>>> {
        let mut query = world.query::<(
            Entity,
            &Body,
            Option<&Look>,
            Option<&Sprite>,
            Option<&Tiles>,
            Option<&Polygon>,
            Option<&Text>,
            Option<&Collider>,
        ), ()>()?;
        let bodies = query.on(world)?;
        let mut known = Vec::new();
        self.maps.values_mut().for_each(|map| map.seen = false);
        for (entity, body, look, sprite, tiles, polygon, text, collider) in bodies.iter() {
            let open = body.trigger || body.one_way || only_fixed && body.motion != Motion::Fixed;
            if open || look.is_some() {
                continue;
            }
            if let Some(own) = collider.filter(|_| tiles.is_none()) {
                let Form::Flat(form) = colliders::form(own, true, None, sprite) else {
                    continue;
                };
                let matrix = colliders::place(own, true).matrix();
                known.push((entity, vec![placed(&matrix, &figure(form))]));
            } else if let Some(polygon) = polygon {
                let pieces = triangles(&polygon.points).into_iter();
                known.push((entity, pieces.map(|corners| corners.to_vec()).collect()));
            } else if let Some(tiles) = tiles {
                let map = self.maps.entry(entity).or_insert_with(|| Map {
                    map: String::new(),
                    kinds: String::new(),
                    shapes: Vec::new(),
                    seen: true,
                });
                map.seen = true;
                if map.map != tiles.map || map.kinds != tiles.kinds {
                    (map.map, map.kinds) = (tiles.map.clone(), tiles.kinds.clone());
                    map.shapes = cells(tiles);
                }
                known.push((entity, Vec::new()));
            } else if let Some(sprite) = sprite {
                known.push((entity, vec![figure(sprite.figure)]));
            } else if text.is_some() {
                known.push((entity, vec![figure(Figure::Square)]));
            }
        }
        self.maps.retain(|_, map| map.seen);
        let mut shapes = Vec::new();
        for (entity, own) in known {
            let matrix = matrix_of(world, places, entity);
            let own = self.maps.get(&entity).map_or(&own, |map| &map.shapes);
            shapes.extend(own.iter().map(|points| placed(&matrix, points)));
        }
        Ok(shapes)
    }
}

pub fn holds(shape: &[Vec2], point: Vec2) -> bool {
    let next = shape.iter().cycle().skip(1);
    let mut sides = shape.iter().zip(next);
    sides.all(|(from, to)| (*to - *from).perp_dot(point - *from) >= 0.0)
}

pub fn away(shape: &[Vec2], point: Vec2) -> f32 {
    if holds(shape, point) {
        return 0.0;
    }
    let next = shape.iter().cycle().skip(1);
    let sides = shape.iter().zip(next).map(|(from, to)| {
        let way = *to - *from;
        let part = (point - *from).dot(way) / way.length_squared().max(1e-9);
        point.distance(*from + way * part.clamp(0.0, 1.0))
    });
    sides.fold(f32::MAX, f32::min)
}

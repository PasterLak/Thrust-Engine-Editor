use super::{Physics, plain, vector};
use rapier3d::prelude::{Collider, SharedShape, TypedShape};
use std::f32::consts::TAU;
use thrust_core::math::{Quat, Vec3};
use thrust_ecs::Entity;
use thrust_physics::Shape;
use thrust_play::Motion;

const SIDES: usize = 16;
const ASLEEP: f32 = 0.3;
const LEAP: f32 = 12.0;

pub struct Near {
    pub entity: Entity,
    pub place: (Vec3, Quat),
    pub velocity: Vec3,
    pub spin: Vec3,
    pub mass: f32,
    pub free: bool,
    pub size: Vec3,
}

fn rim(height: f32, radius: f32) -> impl Iterator<Item = Vec3> + Clone {
    (0..SIDES).map(move |side| {
        let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
        Vec3::new(cos * radius, height, sin * radius)
    })
}

fn hull(shape: &SharedShape) -> Option<Shape> {
    let points: Vec<Vec3> = match shape.as_typed_shape() {
        TypedShape::Ball(ball) => return Some(Shape::ball(Vec3::ZERO, ball.radius)),
        TypedShape::Cuboid(cuboid) => {
            let half = plain(cuboid.half_extents);
            let sides = [-1.0, 1.0];
            let corners = sides.into_iter().flat_map(|x| {
                sides
                    .into_iter()
                    .flat_map(move |y| sides.into_iter().map(move |z| Vec3::new(x, y, z)))
            });
            corners.map(|corner| corner * half).collect()
        }
        TypedShape::Cylinder(own) => rim(own.half_height, own.radius)
            .chain(rim(-own.half_height, own.radius))
            .collect(),
        TypedShape::Cone(own) => rim(-own.half_height, own.radius)
            .chain([Vec3::Y * own.half_height])
            .collect(),
        TypedShape::Capsule(own) => {
            let round = |middle: Vec3| {
                [-0.7, 0.0, 0.7].into_iter().flat_map(move |rise: f32| {
                    rim(rise * own.radius, own.radius * (1.0 - rise * rise).sqrt())
                        .map(move |point| point + middle)
                })
            };
            let ends = [own.segment.a, own.segment.b].map(plain);
            let caps = ends.map(|end| end + Vec3::Y * own.radius * end.y.signum());
            round(ends[0]).chain(round(ends[1])).chain(caps).collect()
        }
        TypedShape::ConvexPolyhedron(own) => own.points().iter().map(|point| plain(*point)).collect(),
        _ => return None,
    };
    Shape::hull(points.iter().copied())
}

fn whole(collider: &Collider) -> Option<Shape> {
    hull(collider.shared_shape())
}

impl Physics {
    pub fn near_cloth(&self, [low, high]: [Vec3; 2], found: &mut Vec<Near>) {
        found.clear();
        for (entity, kept) in &self.kept {
            let Some(body) = self.world.bodies.get(kept.handle) else {
                continue;
            };
            if kept.key.trigger || body.colliders().len() != 1 {
                continue;
            }
            let collider = body
                .colliders()
                .first()
                .and_then(|own| self.world.colliders.get(*own));
            let Some(collider) = collider else { continue };
            let bounds = collider.compute_aabb();
            let (least, most) = (plain(bounds.mins), plain(bounds.maxs));
            if least.cmpgt(high).any() || most.cmplt(low).any() {
                continue;
            }
            let place = collider.position();
            let leaps = kept.key.motion != Motion::Free && body.linvel().length() > LEAP;
            let still = |speed: Vec3| if leaps { Vec3::ZERO } else { speed };
            found.push(Near {
                entity: *entity,
                place: (
                    plain(place.translation),
                    Quat::from_array(place.rotation.to_array()).normalize(),
                ),
                velocity: still(plain(body.linvel())),
                spin: still(plain(body.angvel())),
                mass: body.mass(),
                free: kept.key.motion == Motion::Free && !kept.key.upright,
                size: kept.key.size,
            });
        }
    }

    pub fn cloth_shape(&self, entity: Entity) -> Option<Shape> {
        let kept = self.kept.get(&entity)?;
        let body = self.world.bodies.get(kept.handle)?;
        whole(self.world.colliders.get(*body.colliders().first()?)?)
    }

    pub fn nudge(&mut self, entity: Entity, change: Vec3) {
        let kept = self.kept.get(&entity);
        let Some(body) = kept.and_then(|kept| self.world.bodies.get_mut(kept.handle)) else {
            return;
        };
        if change.is_finite() && !(body.is_sleeping() && change.length() < ASLEEP) {
            body.set_linvel(body.linvel() + vector(change), true);
        }
    }
}

use super::{Physics, plain, vector};
use rapier3d::prelude::{ColliderHandle, Ray, RigidBodyHandle};
use std::collections::HashMap;
use std::f32::consts::TAU;
use thrust_core::Result;
use thrust_core::math::{Quat, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::{Button, Car, Controls, Motion, Place, Wheel};

const ROUND: [f32; 5] = [-0.8, -0.4, 0.0, 0.4, 0.8];
const SWERVE: f32 = 150.0;
const CALM_SPEED: f32 = 18.0;
const REVERSE: f32 = 0.35;
const COAST: f32 = 0.6;
const PARKED: f32 = 0.6;
const RAISED: f32 = 0.55;
const STOPS: f32 = 6.0;
const PASSES: usize = 8;

pub(super) type Axles = HashMap<Entity, Vec<Entity>>;

#[derive(Clone, Copy, Default)]
struct Wish {
    power: f32,
    brake: f32,
    block: f32,
    swerve: f32,
}

struct Hub {
    entity: Entity,
    ground: Option<RigidBodyHandle>,
    at: Vec3,
    arm: Vec3,
    normal: Vec3,
    side: Vec3,
    way: Vec3,
    moving: Vec3,
    press: f32,
    room: f32,
    brake: f32,
    push: [f32; 2],
    lift: f32,
}

#[derive(Clone, Copy)]
struct Moves {
    line: Vec3,
    spin: Vec3,
}

pub(super) fn axles(world: &mut World) -> Result<Axles> {
    let mut query = world.query::<(Entity, &Wheel), ()>()?;
    let wheels: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
    let mut found = Axles::new();
    if wheels.is_empty() {
        return Ok(found);
    }
    let known = crate::eye::places(world)?;
    for wheel in wheels {
        let above = world
            .get::<thrust_play::Thing>(wheel)
            .and_then(|thing| known.get(&thing.parent));
        if let Some(car) = above.filter(|car| !thrust_play::is_away(world, **car)) {
            found.entry(*car).or_default().push(wheel);
        }
    }
    Ok(found)
}

fn wish(world: &mut World, car: Entity, speed: f32, flat: bool, delta: f32) -> Wish {
    let keys = world.resource::<Controls>().map(|controls| {
        let walk = controls.walk();
        let ways = if flat { [walk.x, 0.0] } else { [-walk.z, walk.x] };
        (ways, controls.held(Button::Jump))
    });
    let Some(mut own) = world.get_mut::<Car>(car) else {
        return Wish::default();
    };
    if let Some(([drive, turn], stop)) = keys.filter(|_| own.keys) {
        (own.drive, own.turn, own.stop) = (drive, turn, stop);
    }
    let calmer = 1.0 + (speed / CALM_SPEED).powi(2);
    let target = -own.turn.clamp(-1.0, 1.0) * own.steer / calmer;
    let most = SWERVE * delta;
    own.swerve += (target - own.swerve).clamp(-most, most);
    own.speed = speed;
    let drive = own.drive.clamp(-1.0, 1.0);
    let mut wish = Wish {
        brake: COAST,
        swerve: own.swerve,
        ..Wish::default()
    };
    if drive * speed < -PARKED {
        wish.brake = own.brake * drive.abs();
    } else if drive != 0.0 {
        let top = own.fastest.max(0.1) * if drive < 0.0 { REVERSE } else { 1.0 };
        wish.power = own.power * drive * (1.0 - speed.abs() / top).max(0.0);
        wish.brake = 0.0;
    } else if speed.abs() < PARKED {
        wish.brake = own.brake;
    }
    wish.block = if own.stop { own.brake * 1.5 } else { 0.0 };
    wish
}

impl Physics {
    fn below(
        &self,
        own: RigidBodyHandle,
        from: Vec3,
        down: Vec3,
        deep: f32,
    ) -> Option<(f32, Vec3, ColliderHandle)> {
        let filter = self.met_by(Some(own)).exclude_rigid_body(own);
        let ray = Ray::new(vector(from), vector(down));
        let (collider, hit) = self.world.cast_ray_and_get_normal(&ray, deep, true, filter)?;
        let normal = plain(hit.normal);
        let fits = hit.time_of_impact > 0.0 && normal.dot(-down) > 0.2;
        fits.then_some((hit.time_of_impact, normal, collider))
    }

    fn hub(
        &self,
        world: &World,
        entity: Entity,
        car: Entity,
        wish: Wish,
        count: f32,
        delta: f32,
    ) -> Option<Hub> {
        let kept = self.kept.get(&car)?;
        let body = self.world.bodies.get(kept.handle)?;
        let flat = kept.key.form.is_flat();
        let wheel = world.get::<Wheel>(entity)?;
        let (from, turn) = kept.state.place;
        let up = turn * Vec3::Y;
        let point = from + turn * (wheel.rest * kept.key.size);
        let yaw = if wheel.steers {
            wish.swerve.to_radians()
        } else {
            0.0
        };
        let ahead = if flat { Vec3::X } else { Vec3::NEG_Z };
        let ahead = turn * (Quat::from_rotation_y(yaw) * ahead);
        let quick = TAU * wheel.springs.clamp(0.5, 6.0);
        let pull = self.world.gravity.length();
        let (sag, radius, travel) = (
            pull / (quick * quick),
            wheel.radius.max(0.01),
            wheel.travel.max(0.0),
        );
        let hits = ROUND.iter().filter_map(|share| {
            let round = radius * (1.0 - share * share).sqrt();
            let start = point + ahead * (radius * share) + up * travel;
            let (deep, normal, collider) = self.below(kept.handle, start, -up, travel + sag + round)?;
            Some((travel + sag + round - deep, start - up * deep, normal, collider))
        });
        let best = hits.max_by(|one, two| one.0.total_cmp(&two.0));
        let droop = -sag.min(travel);
        let mut hub = Hub {
            entity,
            ground: None,
            at: point,
            arm: Vec3::ZERO,
            normal: up,
            side: Vec3::ZERO,
            way: ahead,
            moving: Vec3::ZERO,
            press: 0.0,
            room: 0.0,
            brake: 0.0,
            push: [0.0; 2],
            lift: droop,
        };
        let Some((deep, at, normal, collider)) = best else {
            return Some(hub);
        };
        let ground = self
            .world
            .colliders
            .get(collider)
            .and_then(|collider| collider.parent());
        let ground = ground.and_then(|handle| Some((handle, self.world.bodies.get(handle)?)));
        let moving = ground.map_or(Vec3::ZERO, |(_, ground)| {
            plain(ground.velocity_at_point(vector(at)))
        });
        let share = body.mass() / count;
        let closing = -(plain(body.velocity_at_point(vector(at))) - moving).dot(normal);
        let over = (deep - sag - travel).max(0.0);
        let force = quick * quick * (deep + over * 4.0) + 2.0 * wheel.calm.max(0.0) * quick * closing;
        let press = share * (force * delta).clamp(0.0, STOPS);
        let way = (ahead - normal * ahead.dot(normal)).normalize_or(ahead);
        let arm = at - plain(body.center_of_mass());
        hub.ground = ground
            .filter(|(_, ground)| ground.is_dynamic())
            .map(|(handle, _)| handle);
        (hub.at, hub.normal, hub.moving, hub.press, hub.way) = (at, normal, moving, press, way);
        hub.arm = arm - up * (arm.dot(up) * RAISED);
        hub.side = if flat { Vec3::ZERO } else { way.cross(normal) };
        hub.room = wheel.grip.max(0.0) * press;
        hub.lift = (deep - sag).clamp(droop, travel);
        let block = if wheel.steers { 0.0 } else { wish.block };
        hub.brake = wish.brake.max(block) * share * delta;
        Some(hub)
    }

    pub(super) fn drive(&mut self, world: &mut World, axles: &Axles, delta: f32) {
        for (car, wheels) in axles {
            let Some(kept) = self.kept.get(car).filter(|kept| kept.key.motion == Motion::Free) else {
                continue;
            };
            let (handle, flat, turn) = (kept.handle, kept.key.form.is_flat(), kept.state.place.1);
            for wheel in wheels {
                let place = world
                    .get::<Place>(*wheel)
                    .map(|place| (place.position, place.rotation));
                if let Some(mut own) = world.get_mut::<Wheel>(*wheel).filter(|own| !own.made)
                    && let Some(place) = place
                {
                    (own.made, (own.rest, own.rest_turn)) = (true, place);
                }
            }
            let Some(body) = self.world.bodies.get_mut(handle) else {
                continue;
            };
            body.wake_up(false);
            let ahead = turn * if flat { Vec3::X } else { Vec3::NEG_Z };
            let speed = plain(body.linvel()).dot(ahead);
            let mass = body.mass();
            let inertia = body.mass_properties().effective_world_inv_inertia;
            let old = Moves {
                line: plain(body.linvel()) + plain(self.world.gravity) * delta,
                spin: plain(body.angvel()),
            };
            if mass <= 0.0 {
                continue;
            }
            let wish = wish(world, *car, speed, flat, delta);
            let count = wheels.len() as f32;
            let hubs = wheels
                .iter()
                .filter_map(|wheel| self.hub(world, *wheel, *car, wish, count, delta));
            let mut hubs: Vec<_> = hubs.collect();
            let turned = |arm: Vec3, push: Vec3| plain(inertia * vector(arm.cross(push)));
            let mut now = old;
            let add = |now: &mut Moves, arm: Vec3, push: Vec3| {
                now.line += push / mass;
                now.spin += turned(arm, push);
            };
            for hub in &hubs {
                add(&mut now, hub.arm, hub.normal * hub.press);
            }
            let drives = |hub: &Hub| world.get::<Wheel>(hub.entity).is_some_and(|wheel| wheel.drives);
            let driven = hubs.iter().filter(|hub| drives(hub)).count().max(1) as f32;
            for hub in &mut hubs {
                if drives(hub) && hub.brake <= COAST * mass / count * delta {
                    let push = wish.power * mass / driven * delta;
                    hub.push[1] = push.clamp(-hub.room, hub.room);
                    add(&mut now, hub.arm, hub.way * hub.push[1]);
                }
            }
            for _ in 0..PASSES {
                for hub in &mut hubs {
                    let motion = |now: &Moves| now.line + now.spin.cross(hub.arm) - hub.moving;
                    let weight = |axis: Vec3| 1.0 / mass + turned(hub.arm, axis).cross(hub.arm).dot(axis);
                    let mut push = hub.push;
                    push[0] -= motion(&now).dot(hub.side) / weight(hub.side);
                    if hub.brake > 0.0 {
                        let next = push[1] - motion(&now).dot(hub.way) / weight(hub.way);
                        push[1] = next.clamp(-hub.brake, hub.brake);
                    }
                    let long = push[0].hypot(push[1]);
                    if long > hub.room {
                        push = push.map(|part| part * hub.room / long.max(1e-9));
                    }
                    let change = hub.side * (push[0] - hub.push[0]) + hub.way * (push[1] - hub.push[1]);
                    hub.push = push;
                    add(&mut now, hub.arm, change);
                }
            }
            if let Some(body) = self.world.bodies.get_mut(handle) {
                body.set_gravity_scale(0.0, true);
                body.set_linvel(vector(now.line), true);
                body.set_angvel(vector(now.spin), true);
            }
            for hub in &hubs {
                let push = hub.normal * hub.press + hub.side * hub.push[0] + hub.way * hub.push[1];
                if let Some(ground) = hub.ground.and_then(|handle| self.world.bodies.get_mut(handle)) {
                    ground.apply_impulse_at_point(vector(-push), vector(hub.at), true);
                }
                let Some(mut wheel) = world.get_mut::<Wheel>(hub.entity) else {
                    continue;
                };
                let motion = now.line + now.spin.cross(hub.arm) - hub.moving;
                let blocked = wish.block > 0.0 && !wheel.steers;
                if !blocked {
                    let turn = motion.dot(hub.way) / wheel.radius.max(0.01) * delta;
                    wheel.angle = (wheel.angle - turn.to_degrees()) % 360.0;
                }
                wheel.on_ground = hub.press > 0.0;
                let ahead = if blocked { motion.dot(hub.way) } else { 0.0 };
                wheel.slip = if wheel.on_ground {
                    motion.dot(hub.side).hypot(ahead)
                } else {
                    0.0
                };
                wheel.lift = hub.lift;
            }
        }
    }

    pub(super) fn roll(&mut self, world: &mut World, axles: &Axles) {
        for (car, wheels) in axles {
            let Some(kept) = self.kept.get(car) else { continue };
            if let Some(body) = self.world.bodies.get_mut(kept.handle) {
                body.set_gravity_scale(1.0, false);
            }
            let (flat, high) = (kept.key.form.is_flat(), kept.key.size.y);
            let swerve = world.get::<Car>(*car).map_or(0.0, |car| car.swerve);
            for entity in wheels {
                let Some(wheel) = world.get::<Wheel>(*entity).filter(|wheel| wheel.made) else {
                    continue;
                };
                let yaw = if wheel.steers && !flat {
                    swerve.to_radians()
                } else {
                    0.0
                };
                let angle = wheel.angle.to_radians();
                let spin = if flat {
                    Quat::from_rotation_z(angle)
                } else {
                    Quat::from_rotation_x(angle)
                };
                let position = wheel.rest + Vec3::Y * wheel.lift / high.abs().max(1e-3);
                let rest = Place {
                    rotation: wheel.rest_turn,
                    ..Place::default()
                };
                let turn = Quat::from_rotation_y(yaw) * spin * rest.turn();
                if let Some(mut place) = world.get_mut::<Place>(*entity) {
                    place.position = position;
                    place.set_turn(turn);
                }
            }
        }
    }
}

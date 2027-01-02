use super::{Form, Physics, pose, vector};
use rapier3d::prelude::{
    GenericJoint, GenericJointBuilder, ImpulseJointHandle, JointAxesMask, JointAxis, MotorModel,
    RigidBodyBuilder, RigidBodyHandle, RopeJointBuilder, SpringJointBuilder,
};
use std::collections::HashMap;
use thrust_core::Result;
use thrust_core::math::{Quat, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::{Bond, Joint, Name, Place, Thing, split_reference};

const SHORTEST: f32 = 0.01;
const GRIP: f32 = 1e3;
const FEELS: f32 = 1e-3;

#[derive(Clone, PartialEq)]
pub(super) struct Shape {
    kind: Bond,
    to: String,
    at: Vec3,
    far: Vec3,
    axis: Vec3,
}

#[derive(Clone, Copy, PartialEq)]
struct Dials {
    limits: Option<[f32; 2]>,
    motor: Option<[f32; 2]>,
    length: f32,
    spring: [f32; 2],
}

pub(super) struct Tying {
    pub shape: Shape,
    pub frames: [(Vec3, Quat); 2],
    pub points: [Vec3; 2],
    pub partner: Option<RigidBodyHandle>,
    pub own: RigidBodyHandle,
    pub reach: f32,
}

pub(super) struct Tied {
    handle: ImpulseJointHandle,
    shape: Shape,
    dials: Dials,
    frames: [(Vec3, Quat); 2],
    reach: f32,
    strength: f32,
    round: u32,
}

#[derive(Default)]
pub(super) struct Ties {
    tied: HashMap<Entity, Tied>,
    anchor: Option<RigidBodyHandle>,
}

pub(super) struct Names(Vec<(Entity, u32, String)>);

impl Names {
    pub fn of(world: &mut World) -> Result<Self> {
        let mut query = world.query::<(Entity, &Name, Option<&Thing>), ()>()?;
        let found = query.on(world)?;
        let found = found.iter().map(|(entity, name, thing)| {
            let id = thing.map_or(0, |thing| thing.id);
            (entity, id, name.text.clone())
        });
        Ok(Self(found.collect()))
    }
}

pub(super) fn shape_of(joint: &Joint, flat: bool) -> Shape {
    let level = |value: Vec3| if flat { value.with_z(0.0) } else { value };
    let axis = match joint.kind {
        Bond::Hinge if flat => Vec3::Z,
        _ => level(joint.axis).normalize_or(if flat { Vec3::X } else { Vec3::Y }),
    };
    Shape {
        kind: joint.kind,
        to: joint.to.clone(),
        at: level(joint.here),
        far: level(joint.there),
        axis,
    }
}

fn dials_of(joint: &Joint) -> Dials {
    let angle = |value: f32| match joint.kind {
        Bond::Hinge => value.to_radians(),
        _ => value,
    };
    let way = joint.kind.has_way();
    Dials {
        limits: (way && joint.limited).then(|| {
            let (low, high) = (angle(joint.low), angle(joint.high));
            [low.min(high), high.max(low)]
        }),
        motor: (way && joint.motor).then(|| {
            let force = if joint.force > 0.0 { joint.force } else { f32::MAX };
            [angle(joint.speed), force]
        }),
        length: joint.length.max(0.0),
        spring: [joint.stiffness, joint.damping].map(|value| value.max(0.0)),
    }
}

fn data(shape: &Shape, dials: &Dials, frames: [(Vec3, Quat); 2], reach: f32) -> GenericJoint {
    let [other, own] = frames;
    let (locked, free) = match shape.kind {
        Bond::Rope => {
            let rope = RopeJointBuilder::new(reach)
                .local_anchor1(vector(other.0))
                .local_anchor2(vector(own.0));
            return rope.build().into();
        }
        Bond::Spring => {
            let [stiffness, damping] = dials.spring;
            let spring = SpringJointBuilder::new(reach, stiffness, damping)
                .spring_model(MotorModel::AccelerationBased)
                .local_anchor1(vector(other.0))
                .local_anchor2(vector(own.0));
            return spring.build().into();
        }
        Bond::Hinge => (JointAxesMask::LOCKED_REVOLUTE_AXES, JointAxis::AngX),
        Bond::Slider => (JointAxesMask::LOCKED_PRISMATIC_AXES, JointAxis::LinX),
        Bond::Pivot => (JointAxesMask::LOCKED_SPHERICAL_AXES, JointAxis::AngX),
        Bond::Weld => (JointAxesMask::LOCKED_FIXED_AXES, JointAxis::AngX),
    };
    let mut joint = GenericJointBuilder::new(locked)
        .local_frame1(pose(other))
        .local_frame2(pose(own))
        .contacts_enabled(false);
    if let Some(limits) = dials.limits {
        joint = joint.limits(free, limits);
    }
    if let Some([speed, force]) = dials.motor {
        joint = joint
            .motor_velocity(free, speed, GRIP)
            .motor_max_force(free, force);
    }
    joint.build()
}

pub(super) fn moved(joint: &mut Joint, load: f32, turned: f32) -> bool {
    (joint.load - load).abs() > FEELS * joint.load.abs().max(1.0) || (joint.turned - turned).abs() > FEELS
}

impl Physics {
    fn anchor(&mut self) -> RigidBodyHandle {
        let known = self.ties.anchor;
        match known.filter(|handle| self.world.bodies.contains(*handle)) {
            Some(handle) => handle,
            None => {
                let handle = self.world.bodies.insert(RigidBodyBuilder::fixed());
                self.ties.anchor = Some(handle);
                handle
            }
        }
    }

    fn untie(&mut self, entity: Entity) -> Option<Tied> {
        let old = self.ties.tied.remove(&entity)?;
        self.world.impulse_joints.remove(old.handle, true);
        Some(old)
    }

    fn partner(&self, names: &Names, joint: &Joint, own: Entity, made: bool) -> Option<(Entity, u32)> {
        let named = names.0.iter().filter(|(entity, ..)| *entity != own);
        let mut named = named.filter(|(entity, ..)| self.kept.contains_key(entity));
        if made && joint.partner != 0 {
            let (entity, id, _) = named.find(|(_, id, _)| *id == joint.partner)?;
            return Some((*entity, *id));
        }
        let from = self.kept.get(&own)?.state.place.0;
        let away = |entity: &Entity| self.kept[entity].state.place.0.distance_squared(from);
        let (to, number) = split_reference(&joint.to);
        let named = named.filter(|(_, id, name)| match number {
            Some(number) => *id == number,
            None => name == to,
        });
        let nearest = named.min_by(|one, two| away(&one.0).total_cmp(&away(&two.0)));
        nearest.map(|(entity, id, _)| (*entity, *id))
    }

    pub(super) fn ready(
        &self,
        world: &mut World,
        names: &Names,
        entity: Entity,
        renewed: bool,
    ) -> Option<Tying> {
        let id = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
        let joint = world.get::<Joint>(entity)?;
        let kept = self.kept.get(&entity)?;
        let (flat, size, (from, turn)) = (kept.key.form.is_flat(), kept.key.size, kept.state.place);
        let (shape, length) = (shape_of(joint, flat), joint.length);
        let made = joint.made && !renewed && id != 0 && joint.owner == id;
        let partner = if joint.to.is_empty() {
            None
        } else {
            Some(self.partner(names, joint, entity, made)?)
        };
        let (other_size, (other_from, other_turn)) =
            partner.map_or((Vec3::ONE, (Vec3::ZERO, Quat::IDENTITY)), |(other, _)| {
                let kept = &self.kept[&other];
                (kept.key.size, kept.state.place)
            });
        let strand = shape.kind.is_strand();
        let lean = if strand {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_arc(Vec3::X, shape.axis)
        };
        let own = (shape.at * size, lean);
        let point = from + turn * own.0;
        let back = other_turn.inverse();
        let other = if made {
            let mut rest = Place::at(joint.rest);
            rest.rotation = joint.rest_turn;
            (joint.rest, rest.turn())
        } else if !strand {
            (back * (point - other_from), (back * turn * lean).normalize())
        } else if partner.is_some() {
            (shape.far * other_size, Quat::IDENTITY)
        } else {
            (from + shape.far, Quat::IDENTITY)
        };
        let far = other_from + other_turn * other.0;
        let reach = match length {
            length if length > 0.0 => length,
            _ if made => joint.reach,
            _ => far.distance(point),
        };
        let reach = reach.max(SHORTEST);
        let partner_body = partner.map(|(other, _)| self.kept[&other].handle);
        let own_body = kept.handle;
        let mut joint = world.get_mut::<Joint>(entity)?;
        let mut rest = Place::default();
        rest.set_turn(other.1);
        (joint.made, joint.owner, joint.reach) = (true, id, reach);
        (joint.rest, joint.rest_turn) = (other.0, rest.rotation);
        joint.partner = partner.map_or(0, |(_, id)| id);
        Some(Tying {
            shape,
            frames: [other, own],
            points: [far, point],
            partner: partner_body,
            own: own_body,
            reach,
        })
    }

    fn fasten(&mut self, world: &mut World, names: &Names, entity: Entity, renewed: bool) -> Option<Tied> {
        let Tying {
            shape,
            frames,
            partner,
            own,
            reach,
            ..
        } = self.ready(world, names, entity, renewed)?;
        let joint = world.get::<Joint>(entity)?;
        let (dials, strength) = (dials_of(joint), joint.strength);
        let first = match partner {
            Some(partner) => partner,
            None => self.anchor(),
        };
        let data = data(&shape, &dials, frames, reach);
        let handle = self.world.impulse_joints.insert(first, own, data, true);
        Some(Tied {
            handle,
            shape,
            dials,
            frames,
            reach,
            strength,
            round: self.round,
        })
    }

    pub(super) fn tie(&mut self, world: &mut World) -> Result<()> {
        let mut query = world.query::<(Entity, &Joint), ()>()?;
        let whole: Vec<_> = query
            .on(world)?
            .iter()
            .filter(|(_, joint)| !joint.broken && (self.flat || !super::cords::lies(joint)))
            .map(|(entity, _)| entity)
            .collect();
        if whole.is_empty() && self.ties.tied.is_empty() {
            return Ok(());
        }
        let round = self.round;
        let mut names = None;
        for entity in whole {
            let Some(kept) = self.kept.get(&entity) else {
                continue;
            };
            if matches!(kept.key.form, Form::Character { .. }) {
                continue;
            }
            let flat = kept.key.form.is_flat();
            let Some(joint) = world.get::<Joint>(entity) else {
                continue;
            };
            let known = self.ties.tied.get_mut(&entity);
            let shape = shape_of(joint, flat);
            let renewed = known.as_ref().is_some_and(|tied| tied.shape != shape);
            if let Some(tied) = known.filter(|_| !renewed)
                && self.world.impulse_joints.contains(tied.handle)
            {
                (tied.round, tied.strength) = (round, joint.strength);
                let dials = dials_of(joint);
                if tied.dials != dials {
                    if dials.length > 0.0 {
                        tied.reach = dials.length.max(SHORTEST);
                    }
                    tied.dials = dials;
                    let next = data(&tied.shape, &tied.dials, tied.frames, tied.reach);
                    if let Some(own) = self.world.impulse_joints.get_mut(tied.handle, true) {
                        own.data = next;
                    }
                    let reach = tied.reach;
                    if let Some(mut joint) = world.get_mut::<Joint>(entity) {
                        joint.reach = reach;
                    }
                }
                continue;
            }
            self.untie(entity);
            if names.is_none() {
                names = Some(Names::of(world)?);
            }
            if let Some(names) = &names
                && let Some(tied) = self.fasten(world, names, entity, renewed)
            {
                self.ties.tied.insert(entity, tied);
            }
        }
        let gone = self.ties.tied.iter().filter(|(_, tied)| tied.round != round);
        let gone: Vec<_> = gone.map(|(entity, _)| *entity).collect();
        for entity in gone {
            self.untie(entity);
        }
        Ok(())
    }

    pub(super) fn feel(&mut self, world: &mut World, delta: f32) {
        let mut torn = Vec::new();
        let substeps = self.world.integration_parameters.num_solver_iterations as f32;
        for (entity, tied) in &self.ties.tied {
            let Some(own) = self.world.impulse_joints.get(tied.handle) else {
                continue;
            };
            let bodies = [own.body1(), own.body2()].map(|handle| self.world.bodies.get(handle));
            let [Some(first), Some(second)] = bodies else {
                continue;
            };
            if !first.is_dynamic() && !second.is_dynamic() || second.is_sleeping() {
                continue;
            }
            let place = |body: &rapier3d::prelude::RigidBody, frame: (Vec3, Quat)| {
                let own = body.position();
                let turn = Quat::from_array(own.rotation.to_array());
                (super::plain(own.translation) + turn * frame.0, turn * frame.1)
            };
            let [other, own_frame] = [place(first, tied.frames[0]), place(second, tied.frames[1])];
            let way = other.1.inverse() * (own_frame.0 - other.0);
            let turned = match tied.shape.kind {
                Bond::Hinge => {
                    let turn = other.1.inverse() * own_frame.1;
                    let angle = 2.0 * turn.x.atan2(turn.w);
                    let angle = (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
                    (angle - std::f32::consts::PI).to_degrees()
                }
                Bond::Slider => way.x,
                Bond::Spring | Bond::Rope => way.length(),
                Bond::Pivot | Bond::Weld => 0.0,
            };
            let push = own.impulses;
            let first = JointAxis::LinX as usize;
            let along = own.data.limits[first].impulse.abs() + own.data.motors[first].impulse.abs();
            let push = Vec3::new(push[0], push[1], push[2]).length().hypot(along);
            let load = push * substeps / delta.max(1e-6);
            let Some(mut joint) = world.get_mut::<Joint>(*entity) else {
                continue;
            };
            let breaks = tied.strength > 0.0 && load > tied.strength;
            if breaks {
                torn.push(*entity);
            }
            if breaks || moved(&mut joint, load, turned) {
                (joint.load, joint.turned, joint.broken) = (load, turned, breaks);
            }
        }
        for entity in torn {
            self.untie(entity);
        }
    }
}

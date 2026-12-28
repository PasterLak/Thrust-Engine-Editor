use rapier3d::prelude::{
    ActiveHooks, Collider, ColliderBuilder, ColliderSet, ContactModificationContext, ContactPair,
    PhysicsHooks, RigidBody, Vector,
};

const OPEN: u128 = 1;
const THROUGH: u128 = 1;
const FORBIDDEN: u32 = 2;
const LEAN: f32 = 0.9;

pub struct Hooks;

pub fn mark(collider: ColliderBuilder, open: bool) -> ColliderBuilder {
    if open {
        collider
            .user_data(OPEN)
            .active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS)
    } else {
        collider
    }
}

pub fn let_through(body: &mut RigidBody, through: bool) {
    let wanted = if through { THROUGH } else { 0 };
    if body.user_data != wanted {
        body.user_data = wanted;
        body.wake_up(true);
    }
}

pub fn is_let_through(body: &RigidBody) -> bool {
    body.user_data == THROUGH
}

pub fn is_open(collider: &Collider) -> bool {
    collider.user_data == OPEN
}

pub fn is_passed(colliders: &ColliderSet, pair: &ContactPair) -> bool {
    let open = |handle| colliders.get(handle).is_some_and(is_open);
    (open(pair.collider1) || open(pair.collider2))
        && pair
            .manifolds()
            .iter()
            .all(|manifold| manifold.data.solver_contacts.is_empty())
}

impl PhysicsHooks for Hooks {
    fn modify_solver_contacts(&self, context: &mut ContactModificationContext) {
        let [first, second] = [context.collider1, context.collider2].map(|handle| {
            let collider = context.colliders.get(handle);
            collider.map(|collider| (collider.user_data == OPEN, *collider.position()))
        });
        let (Some((open, turn)), Some((_, other))) = (first, second) else {
            return;
        };
        let mover = if open {
            context.rigid_body2
        } else {
            context.rigid_body1
        };
        let mover = mover.and_then(|handle| context.bodies.get(handle));
        if mover.is_some_and(|body| body.user_data == THROUGH) {
            if let Some(rigid) = context.rigid_mut() {
                rigid.solver_contacts.clear();
                *rigid.user_data = FORBIDDEN;
            }
            return;
        }
        let up = if open {
            Vector::Y
        } else {
            turn.rotation.inverse() * (other.rotation * -Vector::Y)
        };
        context.update_as_oneway_platform(up, LEAN);
    }
}

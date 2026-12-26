use super::Physics;
use rapier3d::prelude::{Group, InteractionGroups, InteractionTestMode, QueryFilter, RigidBodyHandle};
use thrust_play::Body;

const MOST: usize = 31;

#[derive(Default)]
pub struct Layers {
    names: Vec<String>,
}

impl Layers {
    fn bit(&mut self, name: &str) -> u32 {
        let name = name.trim().to_lowercase();
        if name.is_empty() {
            return 1;
        }
        let known = self.names.iter().position(|own| *own == name);
        let place = known.unwrap_or_else(|| {
            if self.names.len() < MOST {
                self.names.push(name);
                self.names.len() - 1
            } else {
                MOST
            }
        });
        if place < MOST { 2 << place } else { 1 }
    }

    pub fn of(&mut self, body: &Body) -> InteractionGroups {
        let own = self.bit(&body.group);
        let named = body.passes.iter().filter(|name| !name.trim().is_empty());
        let passed = named.fold(0, |passed, name| passed | self.bit(name));
        InteractionGroups::new(
            Group::from_bits_retain(own),
            Group::from_bits_retain(!passed),
            InteractionTestMode::And,
        )
    }
}

impl Physics {
    pub(super) fn met_by(&self, own: Option<RigidBodyHandle>) -> QueryFilter<'_> {
        let body = own.and_then(|own| self.world.bodies.get(own));
        let collider = body.and_then(|body| self.world.colliders.get(*body.colliders().first()?));
        let layers = collider.map_or(InteractionGroups::all(), |own| own.collision_groups());
        QueryFilter::default().exclude_sensors().groups(layers)
    }
}

use thrust_core::Result;
use thrust_core::math::{Quat, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::{Place, Tracked};

const JUMP: f32 = 3.0;

#[derive(Clone, Copy, PartialEq)]
struct Spot {
    position: Vec3,
    rotation: Vec3,
    scale: Vec3,
}

impl Spot {
    fn of(place: &Place) -> Self {
        Self {
            position: place.position,
            rotation: place.rotation,
            scale: place.scale,
        }
    }

    fn put(self, place: &mut Place) {
        place.position = self.position;
        place.rotation = self.rotation;
        place.scale = self.scale;
    }
}

fn turn(rotation: Vec3) -> Quat {
    let place = Place {
        rotation,
        ..Place::default()
    };
    place.turn()
}

#[derive(Default)]
pub(super) struct Between {
    before: Vec<(Entity, Spot)>,
    real: Vec<(Entity, Spot)>,
}

fn spots(world: &mut World) -> Result<Vec<(Entity, Spot)>> {
    let mut query = world.query::<(Entity, &Place), thrust_ecs::Without<Tracked>>()?;
    let found = query.on(world)?;
    Ok(found
        .iter()
        .map(|(entity, place)| (entity, Spot::of(place)))
        .collect())
}

impl Between {
    pub fn remember(&mut self, world: &mut World) -> Result<()> {
        self.before = spots(world)?;
        Ok(())
    }

    pub fn blend(&mut self, world: &mut World, share: f32) {
        self.real.clear();
        for &(entity, before) in &self.before {
            let Some(mut place) = world.get_mut::<Place>(entity) else {
                continue;
            };
            let now = Spot::of(&place);
            let far = now.position.distance(before.position) > JUMP;
            if now == before || far || now.scale != before.scale {
                continue;
            }
            self.real.push((entity, now));
            place.position = before.position.lerp(now.position, share);
            if now.rotation != before.rotation {
                place.set_turn(turn(before.rotation).slerp(turn(now.rotation), share));
            }
        }
    }

    pub fn restore(&mut self, world: &mut World) {
        for (entity, spot) in self.real.drain(..) {
            if let Some(mut place) = world.get_mut::<Place>(entity) {
                spot.put(&mut place);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_are_shown_between_two_steps_and_go_back_after_it() {
        let mut world = World::default();
        let cart = world.spawn(Place::at(Vec3::ZERO)).unwrap();
        let jumper = world.spawn(Place::at(Vec3::ZERO)).unwrap();
        let mut between = Between::default();
        between.remember(&mut world).unwrap();
        world.get_mut::<Place>(cart).unwrap().position = Vec3::X;
        world.get_mut::<Place>(jumper).unwrap().position = Vec3::X * 50.0;
        between.blend(&mut world, 0.25);
        assert_eq!(world.get::<Place>(cart).unwrap().position, Vec3::X * 0.25);
        assert_eq!(world.get::<Place>(jumper).unwrap().position, Vec3::X * 50.0);
        between.restore(&mut world);
        assert_eq!(world.get::<Place>(cart).unwrap().position, Vec3::X);
    }
}

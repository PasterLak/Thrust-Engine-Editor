use super::names::NameIndex;
use crate::Thing;
use thrust_ecs::{Entity, World};

pub const FIRST_COPY: u32 = 1 << 23;
pub const FIRST_GUEST: u32 = 15 << 20;

pub fn is_numbered_copy(id: u32) -> bool {
    (FIRST_COPY..FIRST_GUEST).contains(&id)
}

fn free(world: &World) -> u32 {
    let ids = world.entities();
    let ids = ids.filter_map(|entity| Some(world.get::<Thing>(entity)?.id));
    let last = ids.filter(|id| is_numbered_copy(*id)).max();
    last.map_or(FIRST_COPY, |last| last + 1)
}

pub(super) fn promised(world: &World, entity: Entity) -> u32 {
    let Some(index) = world.resource::<NameIndex>() else {
        return 0;
    };
    let mut promises = index.promises();
    if let Some((id, _)) = promises.iter().find(|(_, own)| *own == entity) {
        return *id;
    }
    let id = promises.last().map_or_else(|| free(world), |(id, _)| id + 1);
    if !is_numbered_copy(id) {
        return 0;
    }
    promises.push((id, entity));
    id
}

pub(super) fn of_promise(world: &World, id: u32) -> Option<Entity> {
    let promises = world.resource::<NameIndex>()?.promises();
    let found = promises.iter().find(|(own, _)| *own == id);
    found.map(|(_, entity)| *entity)
}

pub(super) fn keep_promises(world: &mut World) {
    let due = match world.resource::<NameIndex>() {
        Some(index) => std::mem::take(&mut *index.promises()),
        None => return,
    };
    for (id, entity) in due {
        if let Some(mut thing) = world.get_mut::<Thing>(entity).filter(|thing| thing.id == 0) {
            thing.id = id;
        }
    }
}

pub fn give_numbers(world: &mut World, copies: &[Entity]) {
    keep_promises(world);
    let mut next = free(world);
    for entity in copies {
        let thing = world.get_mut::<Thing>(*entity);
        if let Some(mut thing) = thing.filter(|thing| thing.id == 0 && is_numbered_copy(next)) {
            thing.id = next;
            next += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::Me;
    use crate::{Body, Motion, Name, Place};
    use thrust_core::math::Vec3;

    #[test]
    fn a_copy_can_be_taken_by_its_number() {
        let mut world = World::default();
        crate::begin(&mut world).unwrap();
        let own = world
            .spawn((Thing { id: 1, parent: 0 }, Place::default()))
            .unwrap();
        let body = || Body {
            motion: Motion::Free,
            ..Body::default()
        };
        let at = |z: f32| Place {
            position: Vec3::Z * z,
            ..Place::default()
        };
        let name = || Name { text: "Crate".into() };
        let far = world
            .spawn((Thing { id: 2, parent: 0 }, at(-3.0), body(), name()))
            .unwrap();
        let near = world.spawn((Thing::default(), at(-1.0), body(), name())).unwrap();
        let last = world.spawn((Thing::default(), at(9.0), body(), name())).unwrap();
        let mut me = Me::outside(&mut world, own);
        let id = me.nearest_body(5.0, "");
        assert_eq!((id, me.body_ahead(5.0, "")), (FIRST_COPY, FIRST_COPY));
        assert!((id as f32) as u32 == id && me.throw_body(id, Vec3::Y));
        assert_eq!(world.get::<Body>(near).unwrap().velocity, Vec3::Y);
        assert_eq!(world.get::<Body>(last).unwrap().velocity, Vec3::ZERO);
        world.despawn(far);
        let mut me = Me::outside(&mut world, last);
        assert_eq!(me.nearest_body(50.0, ""), id);
        assert!(me.throw_body(id, Vec3::X));
        assert_eq!(world.get::<Thing>(near).unwrap().id, id);
        give_numbers(&mut world, &[last, near]);
        assert_eq!(world.get::<Thing>(last).unwrap().id, id + 1);
        assert_eq!(world.get::<Thing>(near).unwrap().id, id);
    }
}

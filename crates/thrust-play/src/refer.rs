use crate::blocks::is_called;
use crate::{Name, Thing};
use thrust_ecs::{Entity, World};

pub fn split_reference(text: &str) -> (&str, Option<u32>) {
    let pieces = text.rsplit_once('#').filter(|(name, _)| !name.is_empty());
    let pieces = pieces.and_then(|(name, id)| Some((name, id.parse().ok()?)));
    pieces.map_or((text, None), |(name, id)| (name, Some(id)))
}

pub fn reference(name: &str, id: u32) -> String {
    format!("{name}#{id}")
}

pub fn is_meant(world: &World, entity: Entity, wanted: &str) -> bool {
    match split_reference(wanted) {
        (name, Some(0)) => {
            let own = world.get::<Name>(entity).is_some_and(|own| own.text == name);
            own && world.get::<Thing>(entity).is_some_and(|thing| thing.id == 0)
        }
        (_, Some(id)) => world.get::<Thing>(entity).is_some_and(|thing| thing.id == id),
        (name, None) => world
            .get::<Name>(entity)
            .is_some_and(|own| is_called(&own.text, name)),
    }
}

pub fn is_exactly(world: &World, entity: Entity, wanted: &str) -> bool {
    match split_reference(wanted) {
        (_, Some(_)) => is_meant(world, entity, wanted),
        (name, None) => world.get::<Name>(entity).is_some_and(|own| own.text == name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_with_a_number_means_one_thing() {
        assert_eq!(split_reference("Door#12"), ("Door", Some(12)));
        assert_eq!(split_reference("Door"), ("Door", None));
        assert_eq!(split_reference("#12"), ("#12", None));
        assert_eq!(split_reference("Track #a"), ("Track #a", None));
        let mut world = World::default();
        let mut door = |id| {
            let name = Name { text: "Door".into() };
            world.spawn((Thing { id, parent: 0 }, name)).unwrap()
        };
        let (one, two) = (door(1), door(2));
        assert!(is_meant(&world, one, "Door") && is_meant(&world, two, "Door"));
        assert!(!is_meant(&world, one, "Door#2") && is_meant(&world, two, "Old name#2"));
    }
}

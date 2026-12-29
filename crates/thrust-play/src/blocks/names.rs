use super::Me;
use crate::{Name, is_meant, split_reference};
use std::cell::{Cell, OnceCell};
use thrust_core::QuickMap;
use thrust_ecs::{Entity, World};

const SEARCHES: u8 = 3;

#[derive(Default)]
pub(crate) struct Names {
    asked: Cell<u8>,
    known: OnceCell<QuickMap<String, Vec<Entity>>>,
}

fn without_number(name: &str) -> Option<&str> {
    let (stem, number) = name.rsplit_once(' ')?;
    let digits = !number.is_empty() && number.bytes().all(|letter| letter.is_ascii_digit());
    digits.then_some(stem)
}

fn read(world: &World) -> QuickMap<String, Vec<Entity>> {
    let mut known: QuickMap<String, Vec<Entity>> = QuickMap::default();
    let mut add = |name: &str, entity| match known.get_mut(name) {
        Some(list) => list.push(entity),
        None => {
            known.insert(name.to_owned(), vec![entity]);
        }
    };
    for entity in world.entities() {
        if let Some(name) = world.get::<Name>(entity) {
            add(&name.text, entity);
            if let Some(stem) = without_number(&name.text) {
                add(stem, entity);
            }
        }
    }
    known
}

impl Names {
    fn find(&self, world: &World, name: &str) -> Option<&[Entity]> {
        if self.known.get().is_none() {
            self.asked.set(self.asked.get().saturating_add(1));
            if self.asked.get() <= SEARCHES {
                return None;
            }
        }
        let list = self.known.get_or_init(|| read(world)).get(name);
        Some(list.map_or(&[], Vec::as_slice))
    }
}

impl Me<'_> {
    pub(super) fn all_meant<'a>(&'a self, name: &'a str) -> impl Iterator<Item = Entity> + 'a {
        let by_id = split_reference(name).1.is_some();
        let known = (!by_id).then(|| self.names.find(self.world, name)).flatten();
        let all = known.is_none().then(|| self.world.entities());
        let known = known.unwrap_or_default().iter().copied();
        known
            .filter(|entity| self.world.contains(*entity))
            .chain(all.into_iter().flatten())
            .filter(move |entity| *entity != self.own && is_meant(self.world, *entity, name))
    }

    pub(crate) fn forget_names(&mut self) {
        self.names = Names::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_ecs::WorldLimits;

    #[test]
    fn the_index_finds_what_a_search_finds() {
        let mut world = World::new(WorldLimits::default());
        let own = world.spawn((Name { text: "Me".into() },)).unwrap();
        for text in [
            "Fox", "Fox 1", "Fox 12", "Fox 1 2", "Foxes", "Fox a", " 3", "3", "",
        ] {
            world.spawn((Name { text: text.into() },)).unwrap();
        }
        let mut me = Me::outside(&mut world, own);
        let ask = |me: &Me, name: &str| me.all_meant(name).collect::<Vec<_>>();
        let names = [
            "Fox", "Fox 1", "Fox 12", "Foxes", "Me", "", "3", "Fox 1 2", "Wolf",
        ];
        for name in names {
            me.forget_names();
            let searched = ask(&me, name);
            for _ in 0..4 {
                ask(&me, name);
            }
            assert!(me.names.known.get().is_some());
            assert_eq!(ask(&me, name), searched, "{name}");
        }
        assert_eq!(ask(&me, "Fox").len(), 3);
        me.world.despawn(ask(&me, "Fox")[0]);
        assert_eq!(ask(&me, "Fox").len(), 2);
    }
}

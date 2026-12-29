use super::Me;
use crate::{Name, is_meant, split_reference};
use serde_json::Value;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};
use thrust_core::{QuickMap, Result};
use thrust_ecs::{Changed, Entity, QueryState, Resource, World};
use thrust_reflect::Reflect;

const SEARCHES: u8 = 3;

#[derive(Default)]
pub(crate) struct NameIndex {
    asked: AtomicU8,
    known: OnceLock<QuickMap<String, Vec<Entity>>>,
    news: Option<QueryState<Entity, Changed<Name>>>,
}
impl Resource for NameIndex {}

impl Reflect for NameIndex {
    fn kind() -> String {
        "{}".into()
    }

    fn show(&self) -> Value {
        Value::Object(serde_json::Map::new())
    }

    fn parse(_: &Value) -> Result<Self> {
        Ok(Self::default())
    }

    fn encode(&self, _: &mut Vec<u8>) {}

    fn decode(_: &mut &[u8]) -> Result<Self> {
        Ok(Self::default())
    }

    fn adapt(_: Option<&Value>) -> Result<Self> {
        Ok(Self::default())
    }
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

impl NameIndex {
    fn find(&self, world: &World, name: &str) -> Option<&[Entity]> {
        if self.known.get().is_none() && self.asked.load(Ordering::Relaxed) < SEARCHES {
            self.asked.fetch_add(1, Ordering::Relaxed);
            return None;
        }
        let list = self.known.get_or_init(|| read(world)).get(name);
        Some(list.map_or(&[], Vec::as_slice))
    }
}

pub(super) fn look(world: &mut World) {
    let mut own = world.remove_resource::<NameIndex>().unwrap_or_default();
    if own.news.is_none() {
        own.news = QueryState::new(world).ok();
    }
    let news = own.news.as_mut().map(|news| match news.on(world) {
        Ok(found) => found.iter().next().is_some(),
        Err(_) => true,
    });
    if news != Some(false) {
        forget(&mut own);
    }
    if news.is_none() {
        own.news = None;
    }
    world.insert_resource(own);
}

fn forget(own: &mut NameIndex) {
    own.known = OnceLock::new();
    own.asked = AtomicU8::new(0);
}

impl Me<'_> {
    pub(super) fn all_meant<'a>(&'a self, name: &'a str) -> impl Iterator<Item = Entity> + 'a {
        let by_id = split_reference(name).1.is_some();
        let known = self.world.resource::<NameIndex>().filter(|_| !by_id);
        let known = known.and_then(|known| known.find(self.world, name));
        let all = known.is_none().then(|| self.world.entities());
        let known = known.unwrap_or_default().iter().copied();
        known
            .filter(|entity| self.world.contains(*entity))
            .chain(all.into_iter().flatten())
            .filter(move |entity| *entity != self.own && is_meant(self.world, *entity, name))
    }

    pub(crate) fn forget_names(&mut self) {
        if let Some(mut own) = self.world.resource_mut::<NameIndex>() {
            forget(&mut own);
        }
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
            assert!(me.world.resource::<NameIndex>().unwrap().known.get().is_some());
            assert_eq!(ask(&me, name), searched, "{name}");
        }
        assert_eq!(ask(&me, "Fox").len(), 3);
        me.world.despawn(ask(&me, "Fox")[0]);
        assert_eq!(ask(&me, "Fox").len(), 2);
    }

    #[test]
    fn a_new_or_changed_name_is_found_in_the_next_turn() {
        let mut world = World::new(WorldLimits::default());
        let own = world.spawn((Name { text: "Me".into() },)).unwrap();
        let fox = world.spawn((Name { text: "Fox".into() },)).unwrap();
        let count = |world: &mut World, name: &str| {
            let me = Me::outside(world, own);
            (0..6).map(|_| me.all_meant(name).count()).max().unwrap()
        };
        assert_eq!(count(&mut world, "Fox"), 1);
        assert_eq!(count(&mut world, "Fox"), 1);
        assert!(world.resource::<NameIndex>().unwrap().known.get().is_some());
        world.spawn((Name { text: "Fox".into() },)).unwrap();
        assert_eq!(count(&mut world, "Fox"), 2);
        world.get_mut::<Name>(fox).unwrap().text = "Wolf".into();
        assert_eq!((count(&mut world, "Fox"), count(&mut world, "Wolf")), (1, 1));
    }

    #[test]
    #[ignore]
    fn a_name_among_ten_thousand() {
        let mut world = World::new(WorldLimits::default());
        let own = world.spawn((Name { text: "Me".into() },)).unwrap();
        for index in 0..10_000 {
            let text = format!("Tree {index}");
            world.spawn((Name { text },)).unwrap();
        }
        world
            .spawn((Name {
                text: "Valley".into(),
            },))
            .unwrap();
        let start = std::time::Instant::now();
        for _ in 0..1000 {
            let me = Me::outside(&mut world, own);
            assert_eq!(me.all_meant("Valley").count(), 1);
        }
        println!("{:?} a question", start.elapsed() / 1000);
    }
}

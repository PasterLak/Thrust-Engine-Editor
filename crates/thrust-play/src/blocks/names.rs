use super::Me;
use crate::{Name, Thing, is_exactly, is_meant, split_reference};
use serde_json::Value;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use thrust_core::{QuickMap, Result};
use thrust_ecs::{Changed, Component, Entity, QueryState, Resource, World};
use thrust_reflect::Reflect;

const SEARCHES: u8 = 3;
const SHORT: usize = 64;

pub type Known = QuickMap<u32, Entity>;

#[derive(Default)]
pub(crate) struct NameIndex {
    open: bool,
    asked: AtomicU8,
    known: OnceLock<QuickMap<String, Vec<Entity>>>,
    news: Option<QueryState<Entity, Changed<Name>>>,
    ids_asked: AtomicU8,
    ids: OnceLock<Option<Arc<Known>>>,
    ids_news: Option<QueryState<Entity, Changed<Thing>>>,
    things: Option<QueryState<&'static Thing>>,
    promises: Mutex<Vec<(u32, Entity)>>,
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
    let mut add = |name: String, entity| known.entry(name).or_default().push(entity);
    for entity in world.entities() {
        if let Some(name) = world.get::<Name>(entity) {
            let name = name.text.to_ascii_lowercase();
            if let Some(stem) = without_number(&name) {
                add(stem.to_owned(), entity);
            }
            add(name, entity);
        }
    }
    known
}

fn read_ids(world: &World) -> Option<Arc<Known>> {
    let mut known = Known::with_capacity_and_hasher(world.len(), Default::default());
    for entity in world.entities() {
        let id = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
        if id != 0 && known.insert(id, entity).is_some() {
            return None;
        }
    }
    Some(Arc::new(known))
}

fn is_early(asked: &AtomicU8) -> bool {
    let early = asked.load(Ordering::Relaxed) < SEARCHES;
    if early {
        asked.fetch_add(1, Ordering::Relaxed);
    }
    early
}

fn small<R>(name: &str, work: impl FnOnce(&str) -> R) -> R {
    let mut letters = [0; SHORT];
    let short = letters.get_mut(..name.len()).and_then(|short| {
        short.copy_from_slice(name.as_bytes());
        short.make_ascii_lowercase();
        std::str::from_utf8(short).ok()
    });
    match short {
        Some(short) => work(short),
        None => work(&name.to_ascii_lowercase()),
    }
}

impl NameIndex {
    pub(super) fn promises(&self) -> MutexGuard<'_, Vec<(u32, Entity)>> {
        self.promises.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn find(&self, world: &World, name: &str) -> Option<&[Entity]> {
        if self.known.get().is_none() && is_early(&self.asked) {
            return None;
        }
        let known = self.known.get_or_init(|| read(world));
        Some(small(name, |name| known.get(name)).map_or(&[], Vec::as_slice))
    }

    fn of_id(&self, world: &World, id: u32) -> Option<Option<Entity>> {
        if id == 0 || (self.ids.get().is_none() && is_early(&self.ids_asked)) {
            return None;
        }
        let found = self.ids.get_or_init(|| read_ids(world)).as_ref()?.get(&id);
        let found = found.copied().filter(|entity| world.contains(*entity));
        let same = |entity: Entity| world.get::<Thing>(entity).is_some_and(|thing| thing.id == id);
        found.is_none_or(same).then_some(found)
    }

    fn only(&self, world: &World, name: &str) -> Option<Option<Entity>> {
        let same = |own: &Name| own.text.eq_ignore_ascii_case(name);
        let list = self.find(world, name)?.iter().copied();
        let mut list = list.filter(|entity| world.get::<Name>(*entity).is_some_and(same));
        let (first, second) = (list.next(), list.next());
        let numbered = match split_reference(name).1 {
            Some(id) => self.of_id(world, id)?,
            None => None,
        };
        let one = second.is_none() && (first.is_none() || numbered.is_none() || first == numbered);
        one.then(|| first.or(numbered))
    }

    fn has_promises(&mut self) -> bool {
        let own = self.promises.get_mut();
        !own.unwrap_or_else(PoisonError::into_inner).is_empty()
    }

    fn is_fresh(&mut self) -> bool {
        self.known.get().is_none() && *self.asked.get_mut() == 0
    }

    fn has_fresh_ids(&mut self) -> bool {
        self.ids.get().is_none() && *self.ids_asked.get_mut() == 0
    }

    fn forget_ids(&mut self) {
        (self.ids, self.ids_asked) = (OnceLock::new(), AtomicU8::new(0));
    }

    fn forget_names(&mut self) {
        (self.known, self.asked) = (OnceLock::new(), AtomicU8::new(0));
    }
}

fn is_new<T: Component>(world: &mut World, news: &mut Option<QueryState<Entity, Changed<T>>>) -> bool {
    if news.is_none() {
        *news = QueryState::new(world).ok();
    }
    let found = news.as_mut().and_then(|news| news.on(world).ok());
    found.is_none_or(|found| found.iter().next().is_some())
}

fn look_at_promises(world: &mut World) {
    super::numbers::keep_promises(world);
    look(world);
}

pub(crate) fn look(world: &mut World) {
    let Some(mut own) = world.resource_mut::<NameIndex>() else {
        world.insert_resource(NameIndex::default());
        return;
    };
    if own.has_promises() {
        drop(own);
        return look_at_promises(world);
    }
    let (mut names, mut ids) = (own.news.take(), own.ids_news.take());
    let fresh = (own.is_fresh(), own.has_fresh_ids());
    drop(own);
    let changed = (
        !fresh.0 && is_new(world, &mut names),
        !fresh.1 && is_new(world, &mut ids),
    );
    if let Some(mut own) = world.resource_mut::<NameIndex>() {
        (own.news, own.ids_news) = (names, ids);
        if changed.0 {
            own.forget_names();
        }
        if changed.1 {
            own.forget_ids();
        }
    }
}

pub(super) fn look_once(world: &mut World) {
    if world.resource::<NameIndex>().is_none_or(|own| !own.open) {
        look(world);
    }
}

pub fn indexed<R>(world: &mut World, work: impl FnOnce(&mut World) -> R) -> R {
    look(world);
    let open = |world: &mut World, open: bool| {
        let own = world.resource_mut::<NameIndex>();
        own.is_some_and(|mut own| std::mem::replace(&mut own.open, open))
    };
    let before = open(world, true);
    let done = work(world);
    open(world, before);
    done
}

pub(crate) fn forget_names(world: &mut World) {
    if let Some(mut own) = world.resource_mut::<NameIndex>() {
        own.forget_names();
    }
}

pub(crate) fn first_called(world: &World, name: &str) -> Option<Entity> {
    let known = world.resource::<NameIndex>().filter(|own| own.open);
    if let Some(found) = known.and_then(|known| known.only(world, name)) {
        return found;
    }
    let same = |entity: &Entity| {
        let own = world.get::<Name>(*entity);
        own.is_some_and(|own| own.text.eq_ignore_ascii_case(name)) || is_exactly(world, *entity, name)
    };
    world.entities().find(same)
}

fn count(world: &mut World) -> Option<usize> {
    let kept = world.resource_mut::<NameIndex>()?.things.take();
    let mut things = match kept {
        Some(things) => things,
        None => QueryState::new(world).ok()?,
    };
    let mut count = 0;
    things
        .on(world)
        .ok()?
        .each(|thing| count += usize::from(thing.id != 0));
    world.resource_mut::<NameIndex>()?.things = Some(things);
    Some(count)
}

pub fn known_ids(world: &mut World) -> Arc<Known> {
    look(world);
    let count = count(world);
    let known = |world: &World| {
        let own = world.resource::<NameIndex>()?;
        own.ids.get_or_init(|| read_ids(world)).clone()
    };
    let found = known(world).filter(|known| Some(known.len()) == count);
    if let Some(found) = found {
        return found;
    }
    if let Some(mut own) = world.resource_mut::<NameIndex>() {
        own.forget_ids();
    }
    known(world).unwrap_or_else(|| {
        let ids = world.entities();
        let ids = ids.filter_map(|entity| Some((world.get::<Thing>(entity)?.id, entity)));
        Arc::new(ids.filter(|(id, _)| *id != 0).collect())
    })
}

impl Me<'_> {
    pub(super) fn all_meant<'a>(&'a self, name: &'a str) -> impl Iterator<Item = Entity> + 'a {
        let known = self.world.resource::<NameIndex>();
        let (one, list) = match split_reference(name).1 {
            Some(id) => (known.and_then(|known| known.of_id(self.world, id)), None),
            None => (None, known.and_then(|known| known.find(self.world, name))),
        };
        let all = (one.is_none() && list.is_none()).then(|| self.world.entities());
        let known = one.flatten().into_iter();
        known
            .chain(list.unwrap_or_default().iter().copied())
            .chain(all.into_iter().flatten())
            .filter(move |entity| *entity != self.own && is_meant(self.world, *entity, name))
    }

    pub(super) fn thing_of(&self, id: u32) -> Option<Entity> {
        let known = self.world.resource::<NameIndex>();
        if let Some(found) = known.and_then(|known| known.of_id(self.world, id)) {
            return found;
        }
        let same = |entity: &Entity| {
            self.world
                .get::<Thing>(*entity)
                .is_some_and(|thing| thing.id == id)
        };
        (id != 0).then(|| self.world.entities().find(same)).flatten()
    }

    pub(crate) fn forget_names(&mut self) {
        forget_names(self.world);
    }

    pub(super) fn distrust(&mut self) {
        if let Some(mut own) = self.world.resource_mut::<NameIndex>() {
            own.forget_names();
            own.forget_ids();
            own.open = false;
        }
    }
}

#[cfg(test)]
mod compare;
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

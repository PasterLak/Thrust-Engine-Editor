use super::lines::HOST;
use super::record::{State, Trail};
use crate::scene;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_play::blocks::{FIRST_COPY, FIRST_GUEST, give_numbers, is_numbered_copy};
use thrust_play::copies::{id_of, repoint};
use thrust_play::lua::slots::find_part;
use thrust_play::{Body, Elsewhere, Place, Synced, Thing, Whose, listed};
use thrust_reflect::Registry;

const SEATS: u32 = 24;
const MOST_IN_FAMILY: usize = 256;
pub const MOST_MADE: usize = 1024;
const LEFT_BEHIND: [&str; 3] = ["Camera", "CameraArm", "Lasting"];
const ALWAYS: [&str; 15] = [
    "Look.hidden",
    "Look.color",
    "Look.model",
    "Sprite.picture",
    "Sprite.color",
    "Sprite.hidden",
    "Text.words",
    "Actor.playing",
    "Actor.clip",
    "Actor.repeat",
    "Actor.ended",
    "Actor.gesture",
    "Actor.gesture_repeat",
    "Actor.gesture_ended",
    "Lamp.power",
];

pub struct Entry {
    pub entity: Entity,
    pub owner: u32,
    pub home: u32,
    pub made: bool,
    pub trail: Trail,
    pub sent: Option<State>,
    pub turned: u32,
    pub calm: u32,
    known: HashMap<String, Value>,
}

#[derive(Default)]
pub struct Things {
    pub all: BTreeMap<u32, Entry>,
    pub ids: HashMap<Entity, u32>,
    pub lost: BTreeSet<u32>,
    first: Vec<(Entity, u32, Whose)>,
}

pub fn net_id(seat: u32, own: u32) -> u32 {
    seat << SEATS | own
}

pub fn seat_of(net: u32) -> u32 {
    net >> SEATS
}

fn below(world: &World) -> HashMap<u32, Vec<Entity>> {
    let mut all: HashMap<u32, Vec<Entity>> = HashMap::new();
    for entity in world.entities() {
        if let Some(thing) = world.get::<Thing>(entity).filter(|thing| thing.parent != 0) {
            all.entry(thing.parent).or_default().push(entity);
        }
    }
    all
}

pub fn family(world: &World, root: Entity) -> Vec<Entity> {
    let below = below(world);
    let mut all = vec![root];
    let mut next = 0;
    while let Some(entity) = all.get(next).copied() {
        next += 1;
        let id = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
        let children = below.get(&id).into_iter().flatten().filter(|_| id != 0);
        let children: Vec<_> = children.filter(|own| !all.contains(own)).copied().collect();
        all.extend(children);
    }
    all
}

pub fn remove(world: &mut World, root: Entity) {
    for entity in family(world, root) {
        world.despawn(entity);
    }
}

fn names_a_disk(text: &str) -> bool {
    let mut letters = text.chars();
    let (first, second, third) = (letters.next(), letters.next(), letters.next());
    first.is_some_and(|own| own.is_ascii_alphabetic()) && second == Some(':') && third != Some(' ')
}

pub fn is_tame(value: &Value) -> bool {
    match value {
        Value::String(text) => {
            let text = text.replace('\\', "/");
            let climbs = text.split('/').any(|step| step == "..");
            !climbs && !text.starts_with('/') && !names_a_disk(&text)
        }
        Value::Array(all) => all.iter().all(is_tame),
        Value::Object(all) => all.values().all(is_tame),
        _ => true,
    }
}

fn synced(world: &mut World) -> Result<Vec<(Entity, u32, Whose)>> {
    let mut query = world.query::<(Entity, &Synced, &Thing), ()>()?;
    let found = query.on(world)?;
    Ok(found
        .iter()
        .map(|(entity, own, thing)| (entity, thing.id, own.whose))
        .collect())
}

pub fn state_of(world: &World, entity: Entity) -> Option<State> {
    let place = world.get::<Place>(entity)?;
    let moves = world.get::<Body>(entity);
    Some(State {
        place: place.position,
        turn: place.turn(),
        scale: place.scale,
        velocity: moves.map_or_else(Default::default, |body| body.velocity),
        spin: moves.map_or_else(Default::default, |body| body.spin),
    })
}

pub fn lay(world: &mut World, entity: Entity, state: &State) {
    if let Some(mut place) = world.get_mut::<Place>(entity) {
        (place.position, place.scale) = (state.place, state.scale);
        if place.turn().dot(state.turn).abs() < 0.999_999 {
            place.set_turn(state.turn);
        }
    }
    if let Some(mut body) = world.get_mut::<Body>(entity) {
        (body.velocity, body.spin) = (state.velocity, state.spin);
    }
}

impl Things {
    pub fn remember_scene(&mut self, world: &mut World) -> Result<()> {
        *self = Self::default();
        let found = synced(world)?;
        let first = found
            .into_iter()
            .filter(|(_, id, _)| *id != 0 && *id < FIRST_GUEST && !is_numbered_copy(*id));
        self.first = first.collect();
        Ok(())
    }

    pub fn begin(&mut self, world: &mut World, registry: &Registry, me: u32) -> Result<()> {
        for (entity, id, whose) in std::mem::take(&mut self.first) {
            let each = whose == Whose::EachPlayer;
            let net = if each { net_id(me, id) } else { id };
            if !world.contains(entity) {
                if !each {
                    self.lost.insert(net);
                }
                continue;
            }
            self.enter(world, registry, net, entity, if each { me } else { HOST }, each);
            self.assign(world, net, if each { me } else { HOST }, me);
            let apart = world.get::<Synced>(entity).map(|own| own.apart);
            if each
                && me > HOST
                && let (Some(apart), Some(mut place)) = (apart, world.get_mut::<Place>(entity))
            {
                place.position += apart * (me - HOST) as f32;
            }
        }
        Ok(())
    }

    fn enter(&mut self, world: &World, registry: &Registry, net: u32, entity: Entity, home: u32, made: bool) {
        let mut entry = Entry {
            entity,
            owner: home,
            home,
            made,
            trail: Trail::default(),
            sent: None,
            turned: 0,
            calm: 0,
            known: HashMap::new(),
        };
        entry.changed(world, registry, true);
        self.ids.insert(entity, net);
        self.all.insert(net, entry);
    }

    pub fn assign(&mut self, world: &mut World, net: u32, owner: u32, me: u32) {
        let Some(entry) = self.all.get_mut(&net) else {
            return;
        };
        (entry.owner, entry.calm) = (owner, 0);
        entry.trail.clear();
        let away = owner != me;
        for entity in family(world, entry.entity) {
            if away {
                let _ = world.insert(entity, (Elsewhere { owner },));
            } else {
                let _ = world.remove::<Elsewhere>(entity);
            }
        }
        if let Some(mut own) = world.get_mut::<Synced>(entry.entity) {
            (own.owner, own.away) = (owner, away);
        }
    }

    pub fn find_new(&mut self, world: &mut World, registry: &Registry, me: u32) -> Result<Vec<u32>> {
        let found = synced(world)?;
        let fresh: Vec<_> = found
            .into_iter()
            .map(|(entity, ..)| entity)
            .filter(|entity| !self.ids.contains_key(entity) && world.get::<Elsewhere>(*entity).is_none())
            .collect();
        if fresh.is_empty() {
            return Ok(Vec::new());
        }
        give_numbers(world, &fresh);
        let mut made = Vec::new();
        for entity in &fresh {
            let id = world.get::<Thing>(*entity).map_or(0, |thing| thing.id);
            if id == 0 {
                continue;
            }
            let net = net_id(me, id);
            self.enter(world, registry, net, *entity, me, true);
            self.assign(world, net, me, me);
            made.push(net);
        }
        made.retain(|net| {
            let entity = self.all.get(net).map(|entry| entry.entity);
            entity.is_some_and(|entity| !self.is_inside(world, entity))
        });
        Ok(made)
    }

    fn is_inside(&self, world: &World, entity: Entity) -> bool {
        let mut parent = world.get::<Thing>(entity).map_or(0, |thing| thing.parent);
        for _ in 0..32 {
            if parent == 0 {
                return false;
            }
            let above = world
                .entities()
                .find(|own| world.get::<Thing>(*own).is_some_and(|thing| thing.id == parent));
            let Some(above) = above else {
                return false;
            };
            if self.ids.contains_key(&above) {
                return true;
            }
            parent = world.get::<Thing>(above).map_or(0, |thing| thing.parent);
        }
        false
    }

    pub fn roots(&self, world: &World) -> Vec<u32> {
        let made = self.all.iter().filter(|(_, entry)| entry.made);
        made.filter(|(_, entry)| !self.is_inside(world, entry.entity))
            .map(|(net, _)| *net)
            .collect()
    }

    pub fn packed(&self, world: &mut World, registry: &Registry, net: u32) -> Option<Value> {
        let root = self.all.get(&net)?.entity;
        let all = family(world, root);
        if all.len() > MOST_IN_FAMILY {
            return None;
        }
        give_numbers(world, &all);
        let things = all.iter().map(|entity| {
            let mut parts = scene::parts_of(world, registry, *entity);
            if let Some(parts) = parts.as_object_mut() {
                LEFT_BEHIND
                    .iter()
                    .chain(&["Elsewhere"])
                    .for_each(|name| drop(parts.remove(*name)));
            }
            let thing = world.get::<Thing>(*entity);
            let (id, parent) = thing.map_or((0, 0), |thing| (thing.id, thing.parent));
            let parent = if *entity == root { 0 } else { parent };
            let net = self.ids.get(entity).copied().unwrap_or(0);
            json!({ "id": id, "parent": parent, "net": net, "parts": parts })
        });
        Some(Value::Array(things.collect()))
    }

    pub fn arrive(
        &mut self,
        world: &mut World,
        registry: &Registry,
        given: &Value,
        (owner, me): (u32, u32),
    ) -> Result<bool> {
        let things = given.as_array().map(Vec::as_slice).unwrap_or_default();
        let held = self
            .all
            .values()
            .filter(|entry| entry.home == owner && entry.made);
        let nets: Vec<_> = things.iter().filter_map(net_of).collect();
        if things.is_empty()
            || things.len() > MOST_IN_FAMILY
            || held.count() + nets.len() > MOST_MADE
            || nets
                .iter()
                .any(|net| seat_of(*net) != owner || self.all.contains_key(net))
            || !is_tame(given)
        {
            return Ok(false);
        }
        let taken = world
            .entities()
            .filter_map(|own| Some(world.get::<Thing>(own)?.id));
        let first = taken
            .filter(|id| !is_numbered_copy(*id) && *id < FIRST_GUEST)
            .max()
            .unwrap_or(0)
            + 1;
        let ids: HashMap<_, _> = things.iter().map(id_of).zip(first..).collect();
        let renamed = things.iter().enumerate().map(|(place, thing)| {
            let mut parts = thing["parts"].as_object().cloned().unwrap_or_default();
            LEFT_BEHIND
                .iter()
                .chain(&["Elsewhere"])
                .for_each(|name| drop(parts.remove(*name)));
            repoint(&mut parts, &|id| {
                let lost = (id >= FIRST_COPY).then_some(0);
                ids.get(&id).copied().or(lost)
            });
            if place == 0
                && let Some(name) = parts.get("Name").and_then(|name| name["text"].as_str())
                && parts
                    .get("Synced")
                    .is_some_and(|own| own["whose"] == "EachPlayer")
            {
                let mark = format!(" ({owner})");
                let name = format!("{}{mark}", name.strip_suffix(&mark).unwrap_or(name));
                parts.insert("Name".into(), json!({ "text": name }));
            }
            let parent = ids.get(&(thing["parent"].as_u64().unwrap_or(0) as u32));
            json!({ "id": ids.get(&id_of(thing)), "parent": parent.copied().unwrap_or(0), "parts": parts })
        });
        let mut renamed: Vec<_> = renamed.collect();
        for thing in &mut renamed {
            scene::drop_strangers(world, registry, thing, FIRST_GUEST);
        }
        scene::add(world, registry, &renamed)?;
        let fresh: HashMap<_, _> = world
            .entities()
            .filter_map(|entity| Some((world.get::<Thing>(entity)?.id, entity)))
            .collect();
        for thing in things {
            let entity = ids.get(&id_of(thing)).and_then(|id| fresh.get(id));
            if let (Some(net), Some(entity)) = (net_of(thing), entity)
                && world.get::<Synced>(*entity).is_some()
            {
                self.enter(world, registry, net, *entity, owner, true);
                self.assign(world, net, owner, me);
            }
        }
        Ok(true)
    }

    pub fn find_gone(&mut self, world: &World) -> Vec<u32> {
        let gone = self.all.iter().filter(|(_, entry)| !world.contains(entry.entity));
        let gone: Vec<_> = gone.map(|(net, _)| *net).collect();
        for net in &gone {
            self.forget(*net);
        }
        gone
    }

    pub fn forget(&mut self, net: u32) -> Option<Entity> {
        let entry = self.all.remove(&net)?;
        self.ids.remove(&entry.entity);
        if !entry.made {
            self.lost.insert(net);
        }
        Some(entry.entity)
    }

    pub fn drop_one(&mut self, world: &mut World, net: u32) {
        if let Some(entity) = self.forget(net) {
            remove(world, entity);
            self.find_gone(world);
        }
    }
}

fn net_of(thing: &Value) -> Option<u32> {
    let net = thing["net"].as_u64()? as u32;
    (net != 0).then_some(net)
}

fn value_at(world: &World, registry: &Registry, entity: Entity, path: &str) -> Option<Value> {
    let (part, field) = path
        .split_once('.')
        .map_or((path, None), |(one, two)| (one, Some(two)));
    let kind = find_part(registry, part).ok()?;
    if !(kind.has)(world, entity) {
        return None;
    }
    let value = match field {
        Some(field) => (kind.pick)(world, entity, &[field])?,
        None => (kind.pick)(world, entity, &[])?,
    };
    let points = |value: &Value| value.as_str().is_some_and(|text| text.parse::<Entity>().is_ok());
    match value {
        Value::Object(mut all) if field.is_none() => {
            all.retain(|_, value| !points(value));
            Some(Value::Object(all))
        }
        value => (!points(&value)).then_some(value),
    }
}

impl Entry {
    pub fn changed(&mut self, world: &World, registry: &Registry, mine: bool) -> Vec<(String, Value)> {
        let Some(own) = world.get::<Synced>(self.entity) else {
            return Vec::new();
        };
        let always = ALWAYS.iter().copied().filter(|_| mine);
        let mut out = Vec::new();
        for path in always.chain(listed(&own.fields)) {
            let Some(value) = value_at(world, registry, self.entity, path) else {
                continue;
            };
            if self.known.get(path) != Some(&value) {
                self.known.insert(path.to_owned(), value.clone());
                out.push((path.to_owned(), value));
            }
        }
        out
    }

    pub fn values(&self) -> Map<String, Value> {
        self.known
            .iter()
            .map(|(path, value)| (path.clone(), value.clone()))
            .collect()
    }

    pub fn change(&mut self, world: &mut World, registry: &Registry, path: &str, value: &Value, owns: bool) {
        let asked = world
            .get::<Synced>(self.entity)
            .is_some_and(|own| listed(&own.fields).any(|own| own == path));
        if !(asked || owns && ALWAYS.contains(&path)) || !is_tame(value) {
            return;
        }
        let (part, field) = path
            .split_once('.')
            .map_or((path, None), |(one, two)| (one, Some(two)));
        let Ok(kind) = find_part(registry, part) else {
            return;
        };
        if !(kind.has)(world, self.entity) {
            return;
        }
        let change = field.map_or_else(|| value.clone(), |field| json!({ field: value }));
        if (kind.patch)(world, self.entity, &change).is_ok()
            && let Some(now) = value_at(world, registry, self.entity, path)
        {
            self.known.insert(path.to_owned(), now);
        }
        if part == "Actor" && value == &json!(false) {
            restart(world, self.entity, path);
        }
    }
}

fn restart(world: &mut World, entity: Entity, path: &str) {
    if let Some(mut actor) = world.get_mut::<thrust_play::Actor>(entity) {
        match path {
            "Actor.ended" => actor.shown.clear(),
            "Actor.gesture_ended" => actor.gesture_at = 0.0,
            _ => {}
        }
    }
}

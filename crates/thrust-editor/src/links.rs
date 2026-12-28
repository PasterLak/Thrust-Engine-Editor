use crate::document::{State, Thing};
use crate::refs::{repoint, repointed};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Link {
    pub prefab: String,
    pub id: u32,
    pub top: bool,
    pub held: Option<Arc<Value>>,
}

pub struct Source<'a> {
    pub name: &'a str,
    pub old: &'a [Thing],
    pub new: &'a [Thing],
}

impl Link {
    pub fn new(prefab: &str, id: u32, top: bool) -> Self {
        Self {
            prefab: prefab.to_owned(),
            id,
            top,
            held: None,
        }
    }

    pub fn show(&self) -> Value {
        let mut link = json!({ "prefab": self.prefab, "id": self.id, "top": self.top });
        if let Some(held) = &self.held {
            link["held"] = Value::clone(held);
        }
        link
    }

    pub fn read(value: &Value) -> Option<Self> {
        Some(Self {
            prefab: value.get("prefab")?.as_str()?.to_owned(),
            id: value.get("id")?.as_u64()? as u32,
            top: value.get("top")?.as_bool()?,
            held: value.get("held").cloned().map(Arc::new),
        })
    }
}

fn is_own(top: bool, part: &str, field: &str) -> bool {
    top && (part == "Name" || part == "Place" && field != "scale")
}

fn find(things: &[Thing], id: u32) -> Option<&Thing> {
    things.iter().find(|thing| thing.id == id)
}

fn merge(
    mine: &mut Map<String, Value>,
    old: Option<&Thing>,
    new: &Map<String, Value>,
    top: bool,
    force: bool,
) {
    let before = |part: &str| old.and_then(|old| old.parts.get(part));
    for (part, value) in new {
        let was = before(part);
        match (mine.get_mut(part), value) {
            (None, _) if was.is_some() && !force => {}
            (None, _) => {
                mine.insert(part.clone(), value.clone());
            }
            (Some(Value::Object(mine)), Value::Object(fields)) => {
                for (field, value) in fields.iter().filter(|(field, _)| !is_own(top, part, field)) {
                    let was = was.and_then(|was| was.get(field));
                    if force || !mine.contains_key(field) || mine.get(field) == was {
                        mine.insert(field.clone(), value.clone());
                    }
                }
            }
            (Some(mine), value) => {
                if force || Some(&*mine) == was {
                    *mine = value.clone();
                }
            }
        }
    }
    mine.retain(|part, value| new.contains_key(part) || !(force || before(part) == Some(&*value)));
}

pub fn count_changes(state: &State, root: u32, name: &str, source: &[Thing]) -> usize {
    let members = members(state, root, name);
    let mut count = 0;
    for thing in source {
        let Some(mine) = members.get(&thing.id).and_then(|id| state.find(*id)) else {
            count += 1;
            continue;
        };
        let thing = &repointed(thing, &members);
        let top = mine.id == root;
        for (part, value) in &thing.parts {
            count += match (mine.parts.get(part), value) {
                (None, _) => 1,
                (Some(Value::Object(mine)), Value::Object(fields)) => fields
                    .iter()
                    .filter(|(field, value)| !is_own(top, part, field) && mine.get(*field) != Some(value))
                    .count(),
                (Some(mine), value) => usize::from(*mine != *value),
            };
        }
        let more = mine.parts.keys().filter(|part| !thing.parts.contains_key(*part));
        count += more.count();
    }
    count + state.family(root).len().saturating_sub(members.len())
}

pub fn members(state: &State, root: u32, name: &str) -> HashMap<u32, u32> {
    let mut found = HashMap::new();
    let mut others = HashSet::new();
    for id in state.family(root) {
        let Some(thing) = state.find(id) else { continue };
        let is_other = id != root && thing.link.as_ref().is_some_and(|link| link.top);
        if is_other || others.contains(&thing.parent) {
            others.insert(id);
        } else if let Some(link) = thing.link.as_ref().filter(|link| link.prefab == name) {
            found.entry(link.id).or_insert(id);
        }
    }
    found
}

pub fn roots(state: &State, name: &str) -> Vec<u32> {
    let things = state.things.iter();
    let own = things.filter(|thing| {
        let link = thing.link.as_ref();
        link.is_some_and(|link| link.top && link.prefab == name)
    });
    own.map(|thing| thing.id).collect()
}

pub fn renew(state: &mut State, root: u32, source: &Source, force: bool, fresh: &mut dyn FnMut() -> u32) {
    let mut ids = members(state, root, source.name);
    let family = state.family(root);
    let known: HashSet<u32> = ids.keys().copied().collect();
    for thing in source.new {
        if !known.contains(&thing.id) && (force || find(source.old, thing.id).is_none()) {
            ids.insert(thing.id, fresh());
        }
    }
    for thing in source.new {
        let thing = &repointed(thing, &ids);
        let old = find(source.old, thing.id).map(|thing| repointed(thing, &ids));
        let old = old.as_ref();
        let Some(id) = ids.get(&thing.id).copied() else {
            continue;
        };
        if known.contains(&thing.id) {
            let above = |thing: &Thing| ids.get(&thing.parent).copied();
            let (was, next) = (old.and_then(above), above(thing));
            state.change(id, |mine| {
                merge(&mut mine.parts, old, &thing.parts, id == root, force);
                if let Some(next) = next.filter(|_| id != root && (force || was == Some(mine.parent))) {
                    mine.parent = next;
                }
            });
        } else {
            state.things.push(Arc::new(Thing {
                id,
                parent: ids.get(&thing.parent).copied().unwrap_or(root),
                parts: thing.parts.clone(),
                link: Some(Link::new(source.name, thing.id, false)),
                order: thing.order.clone(),
            }));
        }
    }
    let kept: HashSet<u32> = ids
        .iter()
        .filter(|(own, _)| find(source.new, **own).is_some())
        .map(|(_, id)| *id)
        .collect();
    let gone: Vec<u32> = if force {
        family.into_iter().filter(|id| !kept.contains(id)).collect()
    } else {
        let dropped = ids.iter().filter(|(own, _)| find(source.old, **own).is_some());
        dropped
            .map(|(_, id)| *id)
            .filter(|id| !kept.contains(id))
            .collect()
    };
    let gone: HashSet<u32> = gone.into_iter().collect();
    let safe = |state: &State, id: u32| state.family(id).iter().all(|inner| gone.contains(inner));
    let (lost, loose): (Vec<u32>, Vec<u32>) = gone.iter().partition(|id| safe(state, **id));
    for id in loose {
        state.change(id, |thing| thing.link = None);
    }
    state.things.retain(|thing| !lost.contains(&thing.id));
}

pub fn gather(state: &State, root: u32, name: &str, old: &[Thing]) -> (Vec<Thing>, HashMap<u32, u32>) {
    let mut ids: HashMap<u32, u32> = members(state, root, name)
        .into_iter()
        .map(|(own, id)| (id, own))
        .collect();
    let known = old.iter().map(|thing| thing.id).chain(ids.values().copied());
    let mut next = known.max().unwrap_or(0) + 1;
    let family = state.family(root);
    for id in &family {
        ids.entry(*id).or_insert_with(|| {
            next += 1;
            next - 1
        });
    }
    let things = family.iter().filter_map(|id| state.find(*id)).map(|thing| {
        let mut parts = thing.parts.clone();
        repoint(&mut parts, &ids);
        let source = old.iter().find(|old| old.id == ids[&thing.id]);
        if thing.id == root {
            for (part, fields) in source.into_iter().flat_map(|source| &source.parts) {
                for (field, value) in fields.as_object().into_iter().flatten() {
                    if is_own(true, part, field)
                        && let Some(own) = parts.get_mut(part)
                    {
                        own[field] = value.clone();
                    }
                }
            }
        }
        Thing {
            id: ids[&thing.id],
            parent: if thing.id == root { 0 } else { ids[&thing.parent] },
            parts,
            link: match &thing.link {
                Some(link) if link.prefab == name => source.and_then(|source| source.link.clone()),
                link => link.clone(),
            },
            order: thing.order.clone(),
        }
    });
    (things.collect(), ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(id: u32, parent: u32, color: f64, link: Option<(u32, bool)>) -> Thing {
        let parts = json!({
            "Name": { "text": format!("thing {id}") }, "Place": { "position": [id, 0, 0], "scale": [1, 1, 1] },
            "Look": { "color": color, "metal": 0.0 },
        });
        Thing {
            id,
            parent,
            parts: parts.as_object().cloned().unwrap(),
            link: link.map(|(id, top)| Link::new("crate", id, top)),
            order: Vec::new(),
        }
    }

    fn scene() -> State {
        let things = [
            thing(10, 0, 1.0, Some((1, true))),
            thing(11, 10, 1.0, Some((2, false))),
            thing(20, 0, 5.0, Some((1, true))),
            thing(21, 20, 1.0, Some((2, false))),
            thing(22, 21, 1.0, None),
        ];
        let mut state = State::default();
        state.things.extend(things.into_iter().map(Arc::new));
        state
    }

    fn color(state: &State, id: u32) -> f64 {
        state.find(id).unwrap().parts["Look"]["color"].as_f64().unwrap()
    }

    #[test]
    fn new_values_reach_copies_but_leave_their_own_changes() {
        let mut state = scene();
        let old = [thing(1, 0, 1.0, None), thing(2, 1, 1.0, None)];
        let new = [
            thing(1, 0, 2.0, None),
            thing(2, 1, 3.0, None),
            thing(3, 2, 4.0, None),
        ];
        let source = Source {
            name: "crate",
            old: &old,
            new: &new,
        };
        let mut next = 100;
        for root in roots(&state, "crate") {
            renew(&mut state, root, &source, false, &mut || {
                next += 1;
                next
            });
        }
        assert_eq!([10, 11, 20, 21].map(|id| color(&state, id)), [2.0, 3.0, 5.0, 3.0]);
        assert_eq!(state.find(101).unwrap().parent, 11);
        assert_eq!(state.find(20).unwrap().parts["Place"]["position"][0], 20);
        assert_eq!(count_changes(&state, 10, "crate", &new), 2);
        assert_eq!(count_changes(&state, 20, "crate", &new), 4);
        renew(&mut state, 20, &source, true, &mut || 0);
        assert_eq!(color(&state, 20), 2.0);
        assert!(state.find(22).is_none());
    }

    #[test]
    fn a_child_listed_before_its_parent_still_lands_in_it() {
        let mut state = scene();
        let whole = [
            thing(1, 0, 1.0, None),
            thing(4, 3, 1.0, None),
            thing(3, 1, 1.0, None),
        ];
        let source = Source {
            name: "crate",
            old: &whole,
            new: &whole,
        };
        let mut next = 100;
        renew(&mut state, 10, &source, true, &mut || {
            next += 1;
            next
        });
        let copy = |own: u32| {
            let mut things = state.things.iter().filter(|thing| thing.id > 100);
            things
                .find(|thing| thing.link.as_ref().unwrap().id == own)
                .unwrap()
        };
        assert_eq!((copy(3).parent, copy(4).parent), (10, copy(3).id));
    }

    #[test]
    fn things_gone_from_the_prefab_leave_the_copies() {
        let mut state = scene();
        let old = [thing(1, 0, 1.0, None), thing(2, 1, 1.0, None)];
        let source = Source {
            name: "crate",
            old: &old,
            new: &old[..1],
        };
        renew(&mut state, 10, &source, false, &mut || 0);
        renew(&mut state, 20, &source, false, &mut || 0);
        assert!(state.find(11).is_none());
        assert!(state.find(21).is_some_and(|thing| thing.link.is_none()));
    }

    #[test]
    fn a_copy_becomes_the_prefab_without_its_place() {
        let old = [thing(1, 0, 1.0, None), thing(2, 1, 1.0, None)];
        let (things, ids) = gather(&scene(), 20, "crate", &old);
        assert_eq!(things.iter().map(|thing| thing.id).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!((things[2].parent, ids[&22]), (2, 3));
        assert_eq!(things[0].parts["Look"]["color"], 5.0);
        assert_eq!(things[0].parts["Place"]["position"][0], 1);
    }
}

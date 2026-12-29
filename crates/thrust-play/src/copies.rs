mod same;
#[cfg(test)]
mod tests;

use crate::{reference, split_reference};
use same::{Change, fresh_parts};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type Things = Arc<Vec<Value>>;
type Ids = BTreeMap<u32, u32>;

pub struct Prefabs {
    folder: PathBuf,
    known: HashMap<String, Option<Things>>,
    renewed: HashMap<String, Option<Things>>,
    opening: Vec<String>,
}

pub fn id_of(thing: &Value) -> u32 {
    whole(thing, "id")
}

fn whole(thing: &Value, name: &str) -> u32 {
    thing.get(name).and_then(Value::as_u64).unwrap_or(0) as u32
}

fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value
        .get(name)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn link_of(thing: &Value) -> Option<(&str, u32, bool)> {
    let link = thing.get("link")?;
    let top = link.get("top")?.as_bool()?;
    Some((link.get("prefab")?.as_str()?, whole(link, "id"), top))
}

fn each_text(value: &mut Value, change: &mut dyn FnMut(&str) -> Option<String>) {
    match value {
        Value::String(text) => {
            if let Some(next) = change(text) {
                *text = next;
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|value| each_text(value, change)),
        Value::Object(map) => map.values_mut().for_each(|value| each_text(value, change)),
        _ => {}
    }
}

pub fn repoint(parts: &mut Map<String, Value>, find: &dyn Fn(u32) -> Option<u32>) {
    let mut change = |text: &str| {
        let (name, own) = split_reference(text);
        Some(reference(name, find(own?)?))
    };
    for (part, value) in parts {
        if part != "Name" {
            each_text(value, &mut change);
        }
    }
}

fn write_ids(ids: &Ids) -> String {
    let mut runs: Vec<[u32; 3]> = Vec::new();
    for (own, id) in ids {
        match runs.last_mut() {
            Some([first, last, start]) if *own == *last + 1 && *id == *start + (*own - *first) => {
                *last = *own
            }
            _ => runs.push([*own, *own, *id]),
        }
    }
    let run = |[first, last, start]: &[u32; 3]| {
        if first == last {
            format!("{first}:{start}")
        } else {
            format!("{first}-{last}:{start}")
        }
    };
    runs.iter().map(run).collect::<Vec<_>>().join(" ")
}

fn read_ids(text: &str) -> Ids {
    let mut ids = Ids::new();
    for run in text.split_whitespace() {
        let Some((own, start)) = run.split_once(':') else {
            continue;
        };
        let (first, last) = own.split_once('-').unwrap_or((own, own));
        if let (Ok(first), Ok(last), Ok(start)) =
            (first.parse::<u32>(), last.parse::<u32>(), start.parse::<u32>())
        {
            let most = last.min(first.saturating_add(1 << 20));
            ids.extend((first..=most).map(|own| (own, start.saturating_add(own - first))));
        }
    }
    ids
}

fn adopt(saved: &[Value], things: &mut [Value]) {
    let known: HashSet<u32> = things.iter().map(id_of).collect();
    let lost = |thing: &Value| {
        let above = whole(thing, "parent");
        above != 0 && !known.contains(&above)
    };
    if !things.iter().any(lost) {
        return;
    }
    let mut homes = HashMap::new();
    for thing in saved {
        let ids = thing.get("ids").and_then(Value::as_str).map(read_ids);
        for id in ids.into_iter().flat_map(Ids::into_values) {
            homes.insert(id, id_of(thing));
        }
    }
    for thing in things.iter_mut().filter(|thing| lost(thing)) {
        let home = homes.get(&whole(thing, "parent"));
        if let Some(home) = home.filter(|home| known.contains(home)) {
            thing["parent"] = (*home).into();
        }
    }
}

pub fn home_of(path: &Path) -> Option<&Path> {
    let own = |folder: &&Path| {
        let name = folder.file_name().and_then(|name| name.to_str());
        matches!(name, Some("scenes" | "prefabs"))
    };
    let usual = || path.ancestors().skip(1).find(own)?.parent();
    crate::places::root_of(path).or_else(usual)
}

pub fn is_prefab(path: &Path) -> bool {
    let name = path.to_string_lossy();
    let scene = name.ends_with(".scene.json");
    let own = |home: &Path| match crate::places::root_of(path) {
        Some(_) => name.ends_with(".json"),
        None => path.starts_with(home.join("prefabs")),
    };
    !scene && home_of(path).is_some_and(own)
}

pub fn rename(scene: &mut Value, old: &str, new: &str) -> bool {
    let mut changed = false;
    let things = scene.get_mut("things").and_then(Value::as_array_mut);
    for thing in things.into_iter().flatten() {
        let inner = thing.pointer("/link/prefab").is_some();
        let own = if inner {
            thing.pointer_mut("/link/prefab")
        } else {
            thing.get_mut("copy")
        };
        if let Some(own) = own.filter(|own| own.as_str() == Some(old)) {
            *own = new.into();
            changed = true;
        }
    }
    changed
}

pub fn has_copies(scene: &Value) -> bool {
    list(scene, "things")
        .iter()
        .any(|thing| thing.get("copy").is_some())
}

pub fn unfolded(path: &Path, scene: Value) -> Value {
    match home_of(path) {
        Some(home) if has_copies(&scene) => Prefabs::new(home).unfolded(scene),
        _ => scene,
    }
}

pub fn root_of(things: &[Value]) -> Option<&Value> {
    let mut roots = things.iter().filter(|thing| whole(thing, "parent") == 0);
    roots.next().filter(|_| roots.next().is_none())
}

fn renew_all(things: &mut [Value]) {
    let parts = things.iter_mut().filter_map(|thing| thing.get_mut("parts"));
    parts.for_each(crate::renew);
}

impl Prefabs {
    pub fn new(root: &Path) -> Self {
        Self {
            folder: crate::places::Places::of(root).home("prefabs"),
            known: HashMap::new(),
            renewed: HashMap::new(),
            opening: Vec::new(),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        crate::places::neat(&self.folder.join(format!("{name}.json")))
    }

    pub fn forget(&mut self) {
        self.known.clear();
        self.renewed.clear();
    }

    pub fn get(&mut self, name: &str) -> Option<Things> {
        if let Some(known) = self.renewed.get(name) {
            return known.clone();
        }
        let saved = self.saved(name);
        let things = saved.map(|saved| {
            let mut things = saved.to_vec();
            renew_all(&mut things);
            if things == *saved { saved } else { Arc::new(things) }
        });
        if self.opening.is_empty() {
            self.renewed.insert(name.to_owned(), things.clone());
        }
        things
    }

    fn saved(&mut self, name: &str) -> Option<Things> {
        if let Some(known) = self.known.get(name) {
            return known.clone();
        }
        if self.opening.iter().any(|open| open == name) {
            return None;
        }
        let text = std::fs::read_to_string(self.path(name)).ok();
        let saved = text.and_then(|text| serde_json::from_str::<Value>(&text).ok());
        self.opening.push(name.to_owned());
        let things = saved.map(|saved| Arc::new(self.spread(list(&saved, "things"))));
        self.opening.pop();
        let things = things.filter(|things| root_of(things).is_some());
        self.known.insert(name.to_owned(), things.clone());
        things
    }

    pub fn holds(&mut self, name: &str, wanted: &str) -> bool {
        if name == wanted {
            return true;
        }
        let things = self.get(name);
        let inner: HashSet<String> = things
            .iter()
            .flat_map(|things| things.iter())
            .filter_map(|thing| Some(link_of(thing)?.0.to_owned()))
            .collect();
        inner
            .iter()
            .any(|inner| inner != name && self.holds(inner, wanted))
    }

    pub fn unfolded(&mut self, mut scene: Value) -> Value {
        scene["things"] = self.unfold(list(&scene, "things")).into();
        scene
    }

    pub fn folded(&mut self, mut scene: Value) -> Value {
        scene["things"] = self.fold(list(&scene, "things")).into();
        scene
    }

    pub fn unfold(&mut self, things: &[Value]) -> Vec<Value> {
        let mut out = self.spread(things);
        renew_all(&mut out);
        out
    }

    fn spread(&mut self, things: &[Value]) -> Vec<Value> {
        let mut last = 0;
        for thing in things {
            let ids = thing.get("ids").and_then(Value::as_str).map(read_ids);
            let most = ids.and_then(|ids| ids.values().max().copied()).unwrap_or(0);
            last = last.max(id_of(thing)).max(most);
        }
        let mut out = Vec::with_capacity(things.len());
        for thing in things {
            let Some(name) = thing.get("copy").and_then(Value::as_str) else {
                out.push(thing.clone());
                continue;
            };
            match self.saved(name) {
                Some(source) => unfold_one(thing, name, &source, &mut last, &mut out),
                None => {
                    let link = json!({ "prefab": name, "id": 0, "top": true, "held": thing });
                    let mut own = json!({
                        "id": thing["id"], "parent": thing["parent"], "link": link,
                        "parts": thing.get("parts").cloned().unwrap_or_else(|| json!({})),
                    });
                    if let Some(order) = thing.get("order") {
                        own["order"] = order.clone();
                    }
                    out.push(own);
                }
            }
        }
        adopt(things, &mut out);
        out
    }

    pub fn fold(&mut self, things: &[Value]) -> Vec<Value> {
        let mut family = HashMap::<u32, Vec<&Value>>::new();
        for thing in things {
            family.entry(whole(thing, "parent")).or_default().push(thing);
        }
        let (mut gone, mut copies) = (HashSet::new(), HashMap::new());
        for thing in things {
            let Some((name, own, true)) = link_of(thing) else {
                continue;
            };
            if let Some(held) = thing.get("link").and_then(|link| link.get("held")) {
                let mut held = held.clone();
                for field in ["id", "parent", "parts", "order"] {
                    if let Some(value) = thing.get(field) {
                        held[field] = value.clone();
                    }
                }
                copies.insert(id_of(thing), held);
                continue;
            }
            let Some(source) = self.get(name) else { continue };
            if root_of(&source).is_none_or(|root| id_of(root) != own) {
                continue;
            }
            let members = members_of(thing, name, &family);
            let members: BTreeMap<u32, &Value> = members
                .into_iter()
                .filter(|(own, _)| source.iter().any(|thing| id_of(thing) == *own))
                .collect();
            gone.extend(members.values().map(|member| id_of(member)));
            copies.insert(id_of(thing), fold_one(thing, name, &source, &members));
        }
        let plain = |thing: &&Value| copies.contains_key(&id_of(thing)) || !gone.contains(&id_of(thing));
        let kept = things.iter().filter(plain);
        kept.map(|thing| copies.get(&id_of(thing)).unwrap_or(thing).clone())
            .collect()
    }
}

pub fn members_of<'a>(
    top: &'a Value,
    name: &str,
    family: &HashMap<u32, Vec<&'a Value>>,
) -> BTreeMap<u32, &'a Value> {
    let mut found = BTreeMap::new();
    let mut seen = HashSet::new();
    let mut waiting = vec![top];
    while let Some(thing) = waiting.pop() {
        if !seen.insert(id_of(thing)) {
            continue;
        }
        match link_of(thing) {
            Some((_, _, true)) if id_of(thing) != id_of(top) => continue,
            Some((prefab, own, _)) if prefab == name => {
                found.entry(own).or_insert(thing);
            }
            _ => {}
        }
        let inner = family.get(&id_of(thing)).into_iter().flatten();
        waiting.extend(inner.rev());
    }
    found
}

fn fold_one(top: &Value, name: &str, source: &[Value], members: &BTreeMap<u32, &Value>) -> Value {
    let ids: Ids = members.iter().map(|(own, thing)| (*own, id_of(thing))).collect();
    let find = |own: u32| ids.get(&own).copied();
    let mut out = json!({ "id": id_of(top), "parent": whole(top, "parent"), "copy": name });
    let inner: Ids = ids
        .iter()
        .filter(|(_, id)| **id != id_of(top))
        .map(|(own, id)| (*own, *id))
        .collect();
    if !inner.is_empty() {
        out["ids"] = write_ids(&inner).into();
    }
    let mut changes = Map::new();
    let mut without = Vec::new();
    for thing in source {
        let own = id_of(thing);
        let Some(mine) = members.get(&own) else {
            without.push(own);
            continue;
        };
        let parts = fresh_parts(thing, &find);
        let mut change = Change::between(&parts, mine).show();
        if thing.get("order") != mine.get("order") {
            change.insert("order".into(), json!(list(mine, "order")));
        }
        if id_of(mine) == id_of(top) {
            for (field, value) in change {
                out[field] = value;
            }
            continue;
        }
        let above = whole(mine, "parent");
        if find(whole(thing, "parent")) != Some(above) {
            change.insert("parent".into(), above.into());
        }
        if !change.is_empty() {
            changes.insert(own.to_string(), Value::Object(change));
        }
    }
    if !changes.is_empty() {
        out["changes"] = Value::Object(changes);
    }
    if !without.is_empty() {
        out["without"] = json!(without);
    }
    out
}

fn unfold_one(top: &Value, name: &str, source: &[Value], last: &mut u32, out: &mut Vec<Value>) {
    let Some(root) = root_of(source).map(id_of) else {
        return;
    };
    let mut ids = read_ids(top.get("ids").and_then(Value::as_str).unwrap_or_default());
    ids.insert(root, id_of(top));
    let without: HashSet<u32> = list(top, "without")
        .iter()
        .filter_map(|own| Some(own.as_u64()? as u32))
        .collect();
    let parents: HashMap<u32, u32> = source
        .iter()
        .map(|thing| (id_of(thing), whole(thing, "parent")))
        .collect();
    let lost = |own: u32| {
        let mut next = own;
        for _ in 0..=parents.len() {
            if without.contains(&next) {
                return true;
            }
            match parents.get(&next) {
                Some(above) if *above != 0 => next = *above,
                _ => return false,
            }
        }
        true
    };
    let blank = json!({});
    let changes = top.get("changes").unwrap_or(&blank);
    for thing in source {
        let own = id_of(thing);
        if without.contains(&own) || (!ids.contains_key(&own) && lost(own)) {
            ids.remove(&own);
        } else {
            ids.entry(own).or_insert_with(|| {
                *last += 1;
                *last
            });
        }
    }
    let find = |own: u32| ids.get(&own).copied();
    for thing in source {
        let own = id_of(thing);
        let Some(id) = find(own) else { continue };
        let is_top = own == root;
        let change = if is_top {
            top
        } else {
            changes.get(own.to_string()).unwrap_or(&blank)
        };
        let mut parts = fresh_parts(thing, &find);
        Change::read(change).apply(&mut parts);
        let above = find(whole(thing, "parent")).unwrap_or_else(|| id_of(top));
        let parent = match change.get("parent").and_then(Value::as_u64) {
            Some(parent) => parent,
            None => u64::from(above),
        };
        let mut next = json!({
            "id": id, "parent": parent, "parts": parts,
            "link": { "prefab": name, "id": own, "top": is_top },
        });
        if let Some(order) = change.get("order").or(thing.get("order"))
            && order.as_array().is_some_and(|order| !order.is_empty())
        {
            next["order"] = order.clone();
        }
        out.push(next);
    }
}

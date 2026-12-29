use crate::document::Thing;
use crate::palette::score;
use crate::signs;
use crate::work::Work;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;
use thrust_ui::Icon;

const ALIKE: usize = 4;
const DEEPEST: usize = 32;

pub type Crowd = (u32, String);

#[derive(Default)]
pub struct Listed {
    edition: u64,
    wanted: String,
    folded: HashSet<u32>,
    opened: HashSet<Crowd>,
    bared: HashSet<u32>,
    rows: Arc<Vec<Row>>,
    pub shown: u32,
}

pub struct Row {
    pub id: u32,
    pub depth: usize,
    pub name: String,
    pub said: String,
    pub icon: Icon,
    pub look: Option<bool>,
    pub folded: Option<bool>,
    pub inside: usize,
    pub number: usize,
    pub path: String,
    pub crowd: Option<Crowd>,
    pub ids: Vec<u32>,
    pub linked: bool,
    pub moving: bool,
}

impl Row {
    fn new(thing: &Thing, depth: usize) -> Self {
        let look = ["Look", "Sprite", "Text", "Tiles"]
            .iter()
            .find_map(|part| thing.parts.get(*part));
        let hidden = |look: &Value| look.get("hidden").and_then(Value::as_bool).unwrap_or(false);
        Self {
            id: thing.id,
            depth,
            name: thing.name().to_owned(),
            said: if thing.name().is_empty() {
                thing.said().to_owned()
            } else {
                String::new()
            },
            icon: match signs::of_thing(thing) {
                Icon::Dot if is_top(thing) => Icon::Stack,
                icon => icon,
            },
            look: look.map(hidden),
            folded: None,
            inside: 0,
            number: 0,
            path: String::new(),
            crowd: None,
            ids: vec![thing.id],
            linked: is_top(thing),
            moving: thing.parts.contains_key("Track"),
        }
    }
}

fn is_top(thing: &Thing) -> bool {
    thing.link.as_ref().is_some_and(|link| link.top)
}

fn stem(name: &str) -> &str {
    match name.rsplit_once(' ') {
        Some((stem, end)) if !end.is_empty() && end.bytes().all(|byte| byte.is_ascii_digit()) => stem,
        _ => name,
    }
}

struct Forest<'a> {
    family: HashMap<u32, Vec<&'a Thing>>,
    folded: &'a HashSet<u32>,
    opened: &'a HashSet<Crowd>,
    bared: &'a HashSet<u32>,
    rows: Vec<Row>,
}

impl<'a> Forest<'a> {
    fn new(
        things: &'a [Arc<Thing>],
        folded: &'a HashSet<u32>,
        opened: &'a HashSet<Crowd>,
        bared: &'a HashSet<u32>,
    ) -> Self {
        let mut family = HashMap::<_, Vec<_>>::new();
        for thing in things {
            family.entry(thing.parent).or_default().push(&**thing);
        }
        Self {
            family,
            folded,
            opened,
            bared,
            rows: Vec::with_capacity(things.len()),
        }
    }

    fn inner(&self, thing: &Thing) -> Vec<&'a Thing> {
        let mut found = Vec::new();
        let mut waiting: Vec<_> = self
            .family
            .get(&thing.id)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        if !is_top(thing) || self.bared.contains(&thing.id) {
            return waiting;
        }
        waiting.reverse();
        let mut steps = self.family.len() * 2 + waiting.len();
        while let Some(next) = waiting.pop().filter(|_| steps > 0) {
            steps -= 1;
            if next.link.as_ref().is_some_and(|link| !link.top) {
                waiting.extend(self.family.get(&next.id).into_iter().flatten().rev());
            } else {
                found.push(next);
            }
        }
        found
    }

    fn alike(&self, things: &[&Thing]) -> usize {
        let Some(first) = things.first() else { return 0 };
        let (name, icon) = (stem(first.name()), signs::of_thing(first));
        let same = things.iter().take_while(|thing| {
            stem(thing.name()) == name && signs::of_thing(thing) == icon && self.inner(thing).is_empty()
        });
        same.count()
    }

    fn grow(&mut self, parent: u32, depth: usize) {
        let things = self.family.get(&parent).cloned().unwrap_or_default();
        self.list(&things, parent, depth);
    }

    fn list(&mut self, things: &[&Thing], parent: u32, depth: usize) {
        if depth > DEEPEST {
            return;
        }
        let mut rest = things;
        while let Some(first) = rest.first() {
            let count = self.alike(rest);
            if count >= ALIKE {
                let (run, others) = rest.split_at(count);
                self.crowd(run, parent, depth);
                rest = others;
                continue;
            }
            self.single(first, depth);
            rest = &rest[1..];
        }
    }

    fn single(&mut self, thing: &Thing, depth: usize) {
        let mut row = Row::new(thing, depth);
        let inner = self.inner(thing);
        row.inside = inner.len();
        let folded = self.folded.contains(&thing.id);
        if row.inside > 0 {
            row.folded = Some(folded);
            if row.icon == Icon::Dot {
                row.icon = Icon::Folder;
            }
        }
        let open = row.inside > 0 && !folded;
        self.rows.push(row);
        if open {
            self.list(&inner, thing.id, depth + 1);
        }
    }

    fn crowd(&mut self, things: &[&Thing], parent: u32, depth: usize) {
        let key = (parent, stem(things[0].name()).to_owned());
        let open = self.opened.contains(&key);
        let rows: Vec<_> = things.iter().map(|thing| Row::new(thing, depth + 1)).collect();
        let looks: Vec<_> = rows.iter().filter_map(|row| row.look).collect();
        self.rows.push(Row {
            depth,
            name: key.1.clone(),
            said: String::new(),
            folded: Some(!open),
            inside: things.len(),
            look: (!looks.is_empty()).then(|| looks.iter().all(|hidden| *hidden)),
            crowd: Some(key),
            ids: things.iter().map(|thing| thing.id).collect(),
            linked: rows.iter().all(|row| row.linked),
            moving: rows.iter().any(|row| row.moving),
            ..Row::new(things[0], depth)
        });
        if open {
            let same = rows.windows(2).any(|pair| pair[0].name == pair[1].name);
            self.rows
                .extend(rows.into_iter().enumerate().map(|(index, row)| Row {
                    number: if same && row.said.is_empty() { index + 1 } else { 0 },
                    ..row
                }));
        }
    }
}

fn path_of(names: &HashMap<u32, &Arc<Thing>>, thing: &Thing) -> String {
    let mut path = Vec::new();
    let mut above = thing.parent;
    while let Some(thing) = names.get(&above).filter(|_| path.len() < DEEPEST) {
        path.push(thing.name());
        above = thing.parent;
    }
    path.reverse();
    path.join(" / ")
}

fn found(things: &[Arc<Thing>], wanted: &str) -> Vec<Row> {
    let names: HashMap<_, _> = things.iter().map(|thing| (thing.id, thing)).collect();
    let fits = things.iter().filter(|thing| {
        let name = Some(thing.name()).filter(|name| !name.is_empty());
        score(name.unwrap_or_else(|| thing.said()), wanted).is_some()
    });
    let mut rows: Vec<_> = fits
        .map(|thing| Row {
            path: path_of(&names, thing),
            ..Row::new(thing, 0)
        })
        .collect();
    let parents: HashSet<_> = things.iter().map(|thing| thing.parent).collect();
    let mut counts = HashMap::<_, usize>::new();
    for row in &mut rows {
        let count = counts.entry((row.path.clone(), row.name.clone())).or_default();
        *count += 1;
        row.number = *count;
        if row.icon == Icon::Dot && parents.contains(&row.id) {
            row.icon = Icon::Folder;
        }
    }
    for row in &mut rows {
        if !row.said.is_empty() || counts.get(&(row.path.clone(), row.name.clone())) == Some(&1) {
            row.number = 0;
        }
    }
    rows
}

pub fn branch(rows: &[Row], selection: u32) -> Option<(usize, Range<usize>)> {
    let own = rows
        .iter()
        .position(|row| row.crowd.is_none() && row.id == selection)?;
    let end_of = |top: usize| {
        let inner = rows[top + 1..]
            .iter()
            .take_while(|row| row.depth > rows[top].depth);
        top + 1 + inner.count()
    };
    let top = if end_of(own) > own + 1 {
        own
    } else {
        rows[..own].iter().rposition(|row| row.depth < rows[own].depth)?
    };
    Some((rows[top].depth, top + 1..end_of(top)))
}

impl Work {
    pub fn listed(&mut self, wanted: &str) -> Arc<Vec<Row>> {
        if let Some(id) = self.rename {
            self.uncover(id);
        }
        let (edition, old) = (self.document.edition, &self.listed);
        let same = old.edition == edition && old.wanted == wanted;
        if !same || old.folded != self.folded || old.opened != self.opened || old.bared != self.bared {
            let things = &self.document.state.things;
            let rows = if wanted.is_empty() {
                let mut forest = Forest::new(things, &self.folded, &self.opened, &self.bared);
                forest.grow(0, 0);
                forest.rows
            } else {
                found(things, wanted)
            };
            self.listed = Listed {
                edition,
                wanted: wanted.to_owned(),
                folded: self.folded.clone(),
                opened: self.opened.clone(),
                bared: self.bared.clone(),
                rows: Arc::new(rows),
                shown: self.listed.shown,
            };
        }
        self.listed.rows.clone()
    }

    pub fn outer(&self, id: u32) -> u32 {
        let (mut found, mut next) = (id, id);
        for _ in 0..DEEPEST {
            let Some(thing) = self.document.state.find(next) else {
                break;
            };
            if is_top(thing) && !self.bared.contains(&next) {
                found = next;
            } else if next == found && thing.link.is_none() {
                break;
            }
            next = thing.parent;
        }
        found
    }

    pub(crate) fn bare_around(&mut self, id: u32) {
        let mut next = self.document.state.find(id).map_or(0, |thing| thing.parent);
        for _ in 0..DEEPEST {
            let Some(thing) = self.document.state.find(next).cloned() else {
                break;
            };
            if is_top(&thing) {
                self.bared.insert(next);
            }
            next = thing.parent;
        }
    }

    fn uncover(&mut self, id: u32) {
        let rows = &self.listed.rows;
        let crowd = rows
            .iter()
            .find(|row| row.crowd.is_some() && row.ids.contains(&id));
        if let Some(key) = crowd.and_then(|row| row.crowd.clone()) {
            self.opened.insert(key);
        }
    }

    pub fn turn(&mut self, row: &Row) {
        if let Some(key) = &row.crowd {
            if !self.opened.remove(key) {
                self.opened.insert(key.clone());
            }
        } else if !self.folded.remove(&row.id) {
            self.folded.insert(row.id);
        }
    }

    pub fn fold_all(&mut self, folded: bool) {
        self.opened.clear();
        self.folded.clear();
        let things = &self.document.state.things;
        if folded {
            self.folded.extend(things.iter().map(|thing| thing.parent));
            self.folded.remove(&0);
        } else {
            let crowds = things
                .iter()
                .map(|thing| (thing.parent, stem(thing.name()).to_owned()));
            self.opened.extend(crowds);
        }
    }

    pub fn show_tree(&self) -> Value {
        let rows = self.listed.rows.iter().map(|row| {
            let count = if row.inside > 0 {
                format!(" x{}", row.inside)
            } else {
                String::new()
            };
            format!("{}{}{count}", ".".repeat(row.depth), row.name)
        });
        json!(rows.collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(id: u32, parent: u32, name: &str) -> Arc<Thing> {
        let parts = json!({ "Name": { "text": name } });
        Arc::new(Thing {
            id,
            parent,
            parts: parts.as_object().unwrap().clone(),
            link: None,
            order: Vec::new(),
        })
    }

    fn scene() -> Vec<Arc<Thing>> {
        vec![
            thing(1, 0, "Walls"),
            thing(2, 1, "North"),
            thing(3, 1, "South"),
            thing(4, 0, "Crate"),
            thing(5, 0, "Crate 2"),
            thing(6, 0, "Crate 3"),
            thing(7, 0, "Crate 4"),
            thing(8, 0, "Lamp"),
        ]
    }

    fn rows(things: &[Arc<Thing>], opened: &HashSet<Crowd>) -> Vec<Row> {
        let folded = HashSet::new();
        let bared = HashSet::new();
        let mut forest = Forest::new(things, &folded, opened, &bared);
        forest.grow(0, 0);
        forest.rows
    }

    #[test]
    fn a_copy_of_a_prefab_is_one_row_until_it_is_bared() {
        let linked = |id, parent, own, top| {
            let link = Some(crate::links::Link::new("house", own, top));
            let mut thing = Thing::clone(&thing(id, parent, "House"));
            thing.link = link;
            Arc::new(thing)
        };
        let things = vec![
            linked(1, 0, 1, true),
            linked(2, 1, 2, false),
            linked(3, 2, 3, false),
            thing(4, 3, "Cat"),
        ];
        let ids = |bared: &[u32]| {
            let (folded, opened) = (HashSet::new(), HashSet::new());
            let bared = bared.iter().copied().collect();
            let mut forest = Forest::new(&things, &folded, &opened, &bared);
            forest.grow(0, 0);
            forest.rows.iter().map(|row| row.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(&[]), [1, 4]);
        assert_eq!(ids(&[1]), [1, 2, 3, 4]);
    }

    #[test]
    fn alike_neighbours_share_a_row_until_it_is_opened() {
        let things = scene();
        let closed = rows(&things, &HashSet::new());
        let names: Vec<_> = closed.iter().map(|row| (row.depth, row.name.as_str())).collect();
        assert_eq!(
            names,
            [
                (0, "Walls"),
                (1, "North"),
                (1, "South"),
                (0, "Crate"),
                (0, "Lamp")
            ]
        );
        assert_eq!(closed[3].ids, [4, 5, 6, 7]);
        let open = rows(&things, &HashSet::from([(0, "Crate".to_owned())]));
        assert_eq!(open.len(), 9);
        assert_eq!((open[4].id, open[4].depth), (4, 1));
    }

    #[test]
    fn a_thing_with_children_stays_out_of_the_crowd() {
        let mut things = scene();
        things.push(thing(9, 6, "Label"));
        assert!(
            rows(&things, &HashSet::new())
                .iter()
                .all(|row| row.crowd.is_none())
        );
    }

    #[test]
    fn the_branch_of_the_selection_is_found() {
        let rows = rows(&scene(), &HashSet::new());
        assert_eq!(branch(&rows, 3), Some((0, 1..3)));
        assert_eq!(branch(&rows, 1), Some((0, 1..3)));
        assert_eq!(branch(&rows, 8), None);
    }

    #[test]
    fn found_things_say_where_they_are() {
        let rows = found(&scene(), "north");
        assert_eq!((rows.len(), rows[0].path.as_str()), (1, "Walls"));
    }

    #[test]
    fn a_text_without_a_name_is_known_by_its_words() {
        let text = |id, name: &str, words: &str| {
            Arc::new(Thing {
                id,
                parent: 0,
                parts: serde_json::from_value(
                    json!({ "Name": { "text": name }, "Text": { "words": words } }),
                )
                .unwrap(),
                link: None,
                order: Vec::new(),
            })
        };
        let things = [text(1, "", "\n Library \nrest"), text(2, "Title", "Library")];
        let list = rows(&things, &HashSet::new());
        let said: Vec<_> = list.iter().map(|row| row.said.as_str()).collect();
        assert_eq!(said, ["Library", ""]);
        let ids: Vec<_> = found(&things, "libr").iter().map(|row| row.id).collect();
        assert_eq!(ids, [1]);
    }
}

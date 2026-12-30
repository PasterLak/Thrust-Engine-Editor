mod along;
mod owners;
pub mod read;
mod scene;
mod tables;
mod twins;

use super::{Finding, Place};
use read::{Kind, Met, Mets};
use scene::Scenes;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::OnceLock;
use thrust_play::rules::{plain, snake};
use thrust_play::{is_same_message, message_letters};
use thrust_play_build::blocks::part_name;
use thrust_play_build::script::thrust::near;

const ASKED: [&str; 6] = ["heard", "near", "part_of", "scene", "thing", "touches"];

pub const TOLD: [&str; 12] = [
    "check.shared.stranger",
    "check.fact.twice",
    "check.fact.taken",
    "check.word.thing",
    "check.value.private",
    "check.value.script",
    "check.shared.twice",
    "check.shared.other",
    "check.unheard",
    "check.unsent",
    "check.value",
    "check.along",
];

pub type Files = [(String, String)];
pub type Key = (Kind, String);

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Spot {
    pub file: String,
    pub line: u32,
    pub text: String,
}

#[derive(Clone, Default, Debug)]
pub struct Word {
    pub born: Vec<Spot>,
    pub used: Vec<Spot>,
    gives: Vec<Option<String>>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Remark {
    pub severe: bool,
    pub file: String,
    pub line: u32,
    pub text: &'static str,
    pub about: String,
}

pub struct Sources<'a> {
    pub scripts: &'a Files,
    pub blocks: &'a Files,
    pub minds: &'a Files,
    pub rules: &'a Files,
    pub scenes: &'a [(String, String, String)],
}

#[derive(Clone, Default)]
pub struct Bridges {
    pub remarks: Vec<Remark>,
    words: BTreeMap<Key, Word>,
    values: BTreeMap<String, BTreeSet<String>>,
    scripts: BTreeSet<String>,
    minds: BTreeMap<String, BTreeSet<String>>,
    scenes: Scenes,
    foreign: HashSet<String>,
}

type Fields = BTreeMap<String, BTreeSet<String>>;

fn engine() -> &'static Fields {
    static FIELDS: OnceLock<Fields> = OnceLock::new();
    FIELDS.get_or_init(|| {
        let mut registry = thrust_play::reflect::Registry::default();
        thrust_play::engine_types(&mut registry);
        let parts = registry.components().iter().map(|own| (own.name, (own.kind)()));
        let world = registry.resources().iter().map(|own| (own.name, (own.kind)()));
        let split = |kind: String| crate::inspector::split(&kind).into_iter().map(|own| own.0);
        let all = parts.chain(world).filter(|(name, _)| *name != "Everyone");
        all.map(|(name, kind)| (name.to_owned(), split(kind).collect()))
            .collect()
    })
}

fn has(part: &str, field: &str) -> bool {
    engine().get(part).is_some_and(|own| own.contains(field))
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn bare(word: &str) -> String {
    word.replace('_', "").to_lowercase()
}

pub fn short(spot: &Spot) -> String {
    let name = spot.file.rsplit('/').next().unwrap_or_default();
    match spot.line {
        0 => {
            let scene = name.trim_end_matches(".json").trim_end_matches(".scene");
            if spot.text.is_empty() {
                scene.to_owned()
            } else {
                format!("{} ({scene})", spot.text)
            }
        }
        line => format!("{name}:{line}"),
    }
}

fn same(own: &str) -> Option<String> {
    let own = own.trim().trim_end_matches([',', ';']).trim();
    if let Ok(number) = own.parse::<f64>() {
        return Some(number.to_string());
    }
    let quoted = own.len() > 1 && own.starts_with(['"', '\'']) && own.ends_with(['"', '\'']);
    if quoted {
        return Some(format!("{:?}", &own[1..own.len() - 1]));
    }
    matches!(own, "true" | "false").then(|| own.to_owned())
}

impl Bridges {
    pub fn read(from: &Sources) -> Self {
        let mut own = Self::default();
        for (_, file, text) in from.scenes {
            if let Ok(whole) = serde_json::from_str(text) {
                own.scenes.read(file, &whole);
            }
        }
        for (name, file, _) in from.scenes.iter().filter(|(name, ..)| !name.is_empty()) {
            own.scenes.names.insert(plain(name), file.clone());
        }
        let ends = |file: &str, all: &[&str]| all.iter().any(|end| file.ends_with(end));
        let (known, foreign): (Vec<_>, Vec<_>) =
            (from.scripts.iter()).partition(|(file, _)| ends(file, &[".thrust", ".lua", ".blocks"]));
        for (_, text) in foreign.into_iter().chain(from.blocks) {
            let words = text
                .split(|letter| !is_word(letter))
                .filter(|word| !word.is_empty());
            own.foreign.extend(words.map(bare));
        }
        let all = known.into_iter().chain(from.minds).chain(from.rules);
        let all: Vec<(&str, &str, Mets)> = all
            .map(|(file, text)| {
                let text = text.trim_start_matches('\u{feff}');
                (file.as_str(), text, read::read(file, text))
            })
            .collect();
        for (file, _, mets) in &all {
            own.meet(file, mets);
        }
        for (file, text, mets) in &all {
            let lines: Vec<_> = text.lines().collect();
            for (line, met) in mets {
                let text = lines.get(*line as usize - 1).map_or("", |line| line.trim());
                let spot = Spot {
                    file: (*file).to_owned(),
                    line: *line,
                    text: text.to_owned(),
                };
                own.put(spot, met);
            }
        }
        for (spot, met) in std::mem::take(&mut own.scenes.used) {
            own.put(spot, &met);
        }
        own.twice();
        own.strangers();
        own.secrets();
        own.clashes();
        own.twins(from.rules);
        own.unheard();
        own.remarks.extend(along::unread(from.scripts));
        for (file, _, mets) in all.iter().filter(|(file, ..)| file.ends_with(".mind")) {
            own.unknown(file, mets);
        }
        own.remarks
            .sort_by(|one, two| (&one.file, one.line).cmp(&(&two.file, two.line)));
        own.remarks.dedup();
        own
    }

    fn meet(&mut self, file: &str, mets: &Mets) {
        let name = file.rsplit('/').next().unwrap_or_default();
        if !file.ends_with(".mind") && !file.ends_with(".rules") {
            self.scripts
                .insert(part_name(name.split('.').next().unwrap_or_default()));
        }
        for (_, met) in mets.iter().filter(|(_, met)| met.makes) {
            match met.kind {
                Kind::Value => {
                    let known = self.values.entry(met.name.clone()).or_default();
                    known.insert(met.of.clone());
                }
                Kind::Mind => {
                    let known = self.minds.entry(file.to_owned()).or_default();
                    known.insert(met.name.clone());
                }
                Kind::Shared | Kind::Fact => {
                    self.words.entry((met.kind, met.name.clone())).or_default();
                }
                _ => {}
            }
        }
    }

    fn put(&mut self, spot: Spot, met: &Met) {
        let keys = match met.kind {
            Kind::Message => vec![(met.kind, message_letters(&met.name).collect())],
            Kind::Shared | Kind::Mind | Kind::Deed => vec![(met.kind, met.name.clone())],
            Kind::Value | Kind::Path | Kind::Field | Kind::Fact => self.resolve(&spot.file, met),
            _ => return,
        };
        for key in keys.into_iter().filter(|key| key.0 != Kind::Engine) {
            let word = self.words.entry(key).or_default();
            let list = if met.makes { &mut word.born } else { &mut word.used };
            if list.last() != Some(&spot) {
                list.push(spot.clone());
                if met.makes {
                    word.gives.push(met.gives.clone());
                }
            }
        }
    }

    pub fn word(&self, key: &Key) -> Option<&Word> {
        if key.0 == Kind::Message {
            return self.words.get(&(key.0, message_letters(&key.1).collect()));
        }
        self.words.get(key)
    }

    pub fn parts(&self) -> impl Iterator<Item = &str> {
        let own = self.scripts.iter().map(String::as_str);
        own.chain(engine().keys().map(String::as_str))
    }

    pub fn fields(&self, part: &str) -> Vec<String> {
        let own = self.values.iter().filter(|(_, parts)| parts.contains(part));
        let own = own.map(|(name, _)| name.clone());
        own.chain(engine().get(part).into_iter().flatten().cloned())
            .collect()
    }

    fn is_value(&self, part: &str, name: &str) -> bool {
        self.values.get(name).is_some_and(|own| own.contains(part))
    }

    fn thinkers(&self, file: &str) -> BTreeSet<&String> {
        let minds = self.minds.get(file).into_iter().flatten();
        let parts = minds.filter_map(|mind| self.scenes.thinkers.get(mind));
        parts.flatten().collect()
    }

    fn plain_path(&self, file: &str, name: &str) -> Vec<Key> {
        let mine = self.thinkers(file);
        let holders = || self.values.get(name).into_iter().flatten();
        let value = |part: &String| (Kind::Value, format!("{part}.{name}"));
        let own: Vec<_> = holders().filter(|part| mine.contains(part)).map(value).collect();
        if !own.is_empty() {
            return own;
        }
        let shared = (Kind::Shared, name.to_owned());
        if self.words.contains_key(&shared) {
            return vec![shared];
        }
        let parts = || engine().iter().filter(|(_, fields)| fields.contains(name));
        let inner = |(part, _): (&String, _)| (Kind::Engine, format!("{part}.{name}"));
        let own: Vec<_> = parts()
            .filter(|(part, _)| mine.contains(part))
            .map(inner)
            .collect();
        if !own.is_empty() {
            return own;
        }
        let all: Vec<_> = holders().map(value).collect();
        if all.is_empty() {
            parts().map(inner).collect()
        } else {
            all
        }
    }

    fn path(&self, file: &str, name: &str) -> Vec<Key> {
        let steps: Vec<_> = name.split('.').map(str::trim).collect();
        let pair = |part: &str, field: &str| {
            let name = format!("{part}.{field}");
            if self.is_value(part, field) {
                Some(vec![(Kind::Value, name)])
            } else {
                has(part, field).then(|| vec![(Kind::Engine, name)])
            }
        };
        match steps[..] {
            [name] => self.plain_path(file, name),
            ["Everyone" | "shared", name, ..]
                if self.words.contains_key(&(Kind::Shared, name.to_owned())) =>
            {
                vec![(Kind::Shared, name.to_owned())]
            }
            [first, second, ref rest @ ..] => pair(first, second)
                .or_else(|| pair(second, rest.first()?))
                .or_else(|| rest.is_empty().then(|| self.plain_path(file, first)))
                .unwrap_or_default(),
            [] => Vec::new(),
        }
    }

    fn field(&self, met: &Met) -> Vec<Key> {
        let holders = self.values.get(&met.name).into_iter().flatten();
        let parts = self.scenes.things.get(&plain(&met.of));
        let fits = |part: &&String| parts.is_none_or(|parts| parts.contains(*part));
        let own = holders.filter(fits);
        own.map(|part| (Kind::Value, format!("{part}.{}", met.name)))
            .collect()
    }

    fn fact(&self, name: &str) -> Vec<Key> {
        let key = (Kind::Fact, name.to_owned());
        if self.words.contains_key(&key) || ASKED.contains(&name) {
            return vec![key];
        }
        if let Some(shared) = name.strip_prefix("shared_") {
            let key = (Kind::Shared, shared.to_owned());
            return self.words.contains_key(&key).then_some(key).into_iter().collect();
        }
        let of = |part: &str| {
            let rest = name.strip_prefix(&snake(part))?;
            if rest.is_empty() {
                return Some(String::new());
            }
            rest.strip_prefix('_').map(str::to_owned)
        };
        for part in &self.scripts {
            match of(part) {
                Some(field) if field.is_empty() => return vec![key],
                Some(field) if self.is_value(part, &field) => {
                    return vec![(Kind::Value, format!("{part}.{field}"))];
                }
                _ => {}
            }
        }
        let found = engine().keys().find_map(|part| {
            let field = of(part)?;
            (field.is_empty() || has(part, &field)).then(|| format!("{part}.{field}"))
        });
        found.map(|name| (Kind::Engine, name)).into_iter().collect()
    }

    pub fn resolve(&self, file: &str, met: &Met) -> Vec<Key> {
        let known = |kind: Kind, name: String, yes: bool| yes.then_some((kind, name)).into_iter().collect();
        match met.kind {
            Kind::Path => self.path(file, &met.name),
            Kind::Field => self.field(met),
            Kind::Fact => self.fact(&met.name),
            Kind::Value => vec![(Kind::Value, format!("{}.{}", met.of, met.name))],
            Kind::Thing | Kind::Scene => {
                let name = plain(&met.name);
                let yes = match met.kind {
                    Kind::Thing => self.scenes.things.contains_key(&name),
                    _ => self.scenes.names.contains_key(&name),
                };
                known(met.kind, name, yes)
            }
            Kind::Message => {
                let key = (met.kind, message_letters(&met.name).collect());
                self.words.contains_key(&key).then_some(key).into_iter().collect()
            }
            Kind::Shared | Kind::Mind => {
                let key = (met.kind, met.name.clone());
                let yes = self.words.contains_key(&key);
                known(met.kind, met.name.clone(), yes)
            }
            Kind::Deed | Kind::Built | Kind::Engine => Vec::new(),
        }
    }

    pub fn homes(&self, key: &Key) -> Vec<String> {
        let files: Vec<_> = match key.0 {
            Kind::Thing => self.scenes.places.get(&key.1).into_iter().flatten().collect(),
            Kind::Scene => self.scenes.names.get(&key.1).into_iter().collect(),
            _ => Vec::new(),
        };
        let spot = |file: &String| Spot {
            file: file.clone(),
            ..Spot::default()
        };
        files.into_iter().map(|file| short(&spot(file))).collect()
    }

    fn twice(&mut self) {
        let mut found = Vec::new();
        for ((_, name), word) in self.words.iter().filter(|(key, _)| key.0 == Kind::Shared) {
            let drawn = |spot: &Spot| spot.file.ends_with(".blocks");
            let mut all: Vec<_> = word.born.iter().zip(&word.gives).collect();
            all.sort_by_key(|(spot, _)| drawn(spot));
            let Some(((owner, first), others)) = all.split_first() else {
                continue;
            };
            let first = first.as_deref().unwrap_or_default();
            for (spot, gives) in others {
                let gives = gives.as_deref().unwrap_or_default();
                let (one, two) = (same(first), same(gives));
                let differs = one.is_some() && two.is_some() && one != two;
                if !differs && (drawn(spot) || one != two || one.is_none() && first != gives) {
                    continue;
                }
                let home = format!("{}:{}", owner.file, owner.line);
                found.push(Remark {
                    severe: differs,
                    file: spot.file.clone(),
                    line: spot.line,
                    text: if differs {
                        "check.shared.other"
                    } else {
                        "check.shared.twice"
                    },
                    about: if differs {
                        format!("{name} = {gives}, {home}: {name} = {first}")
                    } else {
                        format!("{name}, {home}")
                    },
                });
            }
        }
        self.remarks.extend(found);
    }

    fn unheard(&mut self) {
        let messages = || self.words.iter().filter(|(key, _)| key.0 == Kind::Message);
        let open = self.words.get(&(Kind::Message, String::new()));
        let mut found = Vec::new();
        for ((_, name), word) in messages().filter(|((_, name), _)| !name.is_empty()) {
            let sent = !word.born.is_empty();
            let (spots, free) = if sent {
                (&word.born, open.is_some_and(|open| !open.used.is_empty()))
            } else {
                (&word.used, open.is_some_and(|open| !open.born.is_empty()))
            };
            let answered = sent && !word.used.is_empty();
            let loose = self.foreign.contains(&bare(name))
                || !sent && self.scenes.words.iter().any(|own| is_same_message(own, name));
            if free || answered || loose {
                continue;
            }
            let Some(spot) = spots.iter().min_by_key(|spot| spot.line == 0) else {
                continue;
            };
            let others = messages().filter(|(_, word)| {
                let list = if sent { &word.used } else { &word.born };
                !list.is_empty()
            });
            let near = near(name, others.map(|((_, name), _)| name.as_str()));
            found.push(Remark {
                severe: false,
                file: spot.file.clone(),
                line: spot.line,
                text: if sent { "check.unheard" } else { "check.unsent" },
                about: near.map_or_else(|| name.clone(), |near| format!("{near}? {name}")),
            });
        }
        self.remarks.extend(found);
    }

    fn unknown(&mut self, file: &str, mets: &Mets) {
        if self.thinkers(file).is_empty() {
            return;
        }
        let mut found = Vec::new();
        for (line, met) in mets.iter().filter(|(_, met)| met.sure && met.kind == Kind::Path) {
            let foreign = met.name.split('.').any(|own| self.foreign.contains(&bare(own)));
            if foreign || !self.path(file, &met.name).is_empty() {
                continue;
            }
            let near = self.meant(&met.name);
            found.push(Remark {
                severe: true,
                file: file.to_owned(),
                line: *line,
                text: "check.value",
                about: near.map_or_else(|| met.name.clone(), |near| format!("{near}? {}", met.name)),
            });
        }
        self.remarks.extend(found);
    }

    fn meant(&self, name: &str) -> Option<String> {
        let shared = self.words.keys().filter(|key| key.0 == Kind::Shared);
        let shared = shared.map(|(_, name)| name.as_str());
        let Some((above, last)) = name.rsplit_once('.') else {
            return near(name, self.values.keys().map(String::as_str).chain(shared)).map(str::to_owned);
        };
        if above == "shared" {
            return near(last, shared).map(|found| format!("{above}.{found}"));
        }
        let part = above.rsplit('.').next()?;
        let fields = self.values.iter().filter(|(_, own)| own.contains(part));
        let fields = fields.map(|(name, _)| name.as_str());
        let known = engine().get(part).into_iter().flatten().map(String::as_str);
        if let Some(found) = near(last, fields.chain(known)) {
            return Some(format!("{above}.{found}"));
        }
        let parts = self.scripts.iter().filter(|part| self.is_value(part, last));
        let found = near(part, parts.map(String::as_str))?;
        let start = &above[..above.len() - part.len()];
        Some(format!("{start}{found}.{last}"))
    }

    pub fn findings(&self) -> impl Iterator<Item = Finding> + '_ {
        self.remarks.iter().map(|own| Finding {
            severe: own.severe,
            who: match own.line {
                0 => own.file.clone(),
                line => format!("{}:{line}", own.file),
            },
            text: own.text.to_owned(),
            about: own.about.clone(),
            why: String::new(),
            rule: (own.line > 0).then(|| (own.file.clone(), own.line)),
            place: Place::File(own.file.clone()),
        })
    }
}

#[cfg(test)]
mod tests;

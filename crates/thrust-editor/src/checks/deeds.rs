use super::bridges::{Bridges, Sources};
use super::{Finding, Place};
use crate::tongue::Tongue;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use thrust_play::minds::{DEEDS, Wanted, own_deeds};
use thrust_play::places::Places;
use thrust_play_build::blocks::part_name;
use thrust_play_build::script::thrust::near;

const TOLD: [&str; 2] = [".thrust", ".lua"];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Origin {
    pub file: String,
    pub line: u32,
    told: bool,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Doubt {
    pub file: String,
    pub line: u32,
    pub deed: String,
    pub given: usize,
    pub near: Option<String>,
    pub script: Option<String>,
}

#[derive(Clone, Default)]
pub struct Deeds {
    pub doubts: Vec<Doubt>,
    origins: HashMap<String, Vec<Origin>>,
    wanted: Vec<(String, Wanted)>,
    callers: HashMap<String, BTreeMap<String, Vec<(String, u32)>>>,
    broken: BTreeSet<String>,
    pub bridges: Bridges,
    pub commons: Vec<Common>,
    pub said: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Common {
    pub owner: String,
    pub name: String,
    pub label: String,
}

pub fn commons(file: &str, text: &str) -> Vec<Common> {
    let name = file.rsplit('/').next().unwrap_or_default();
    let Some((name, end)) = name.rsplit_once('.') else {
        return Vec::new();
    };
    let owner = part_name(name);
    if end != "thrust" {
        let all = thrust_play_build::gives::offered(file, text).into_iter();
        let all = all.map(|(name, label)| Common {
            owner: owner.clone(),
            name,
            label,
        });
        return all.collect();
    }
    let heads = text.lines().filter_map(|line| {
        let own = line.trim_start().strip_prefix("shared function ")?;
        let label = own.split_inclusive(')').next()?.trim();
        let name = label.split('(').next()?.trim();
        Some(Common {
            owner: owner.clone(),
            name: name.to_owned(),
            label: label.to_owned(),
        })
    });
    heads.collect()
}

fn texts(root: &Path, kind: &str, ends: &[&str]) -> Vec<(String, String)> {
    let places = Places::of(root);
    let files = places.files(kind).into_iter();
    let read = |path: std::path::PathBuf| {
        let name = places.within(&path)?;
        let fits = ends.is_empty() || ends.iter().any(|end| name.ends_with(end));
        let text = fits.then(|| std::fs::read_to_string(&path).ok())??;
        Some((name, text))
    };
    files.filter_map(read).collect()
}

fn scenes(root: &Path) -> Vec<(String, String, String)> {
    let places = Places::of(root);
    let named = |file: &str, scene: bool| {
        let path = root.join(file);
        if scene {
            places.scene_name(&path)
        } else {
            String::new()
        }
    };
    let all = [("scenes", true), ("prefabs", false)].into_iter();
    let all = all.flat_map(|(kind, scene)| {
        let files = texts(root, kind, &[]).into_iter();
        files.map(move |(file, text)| (scene, file, text))
    });
    all.map(|(scene, file, text)| (named(&file, scene), file, text))
        .collect()
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

pub fn made(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let line = line.strip_prefix("local ").unwrap_or(line);
    let whole = match line.strip_prefix("function ") {
        Some(rest) => rest.split('(').next()?,
        None => {
            line.split_once('=')
                .filter(|(_, rest)| rest.trim_start().starts_with("function"))?
                .0
        }
    };
    let name = whole.trim().rsplit([':', '.']).next()?;
    (!name.is_empty() && name.chars().all(is_word)).then_some(name)
}

fn quoted(line: &str) -> impl Iterator<Item = &str> {
    let pieces = line.split(['"', '\'']);
    pieces.filter(|word| !word.is_empty() && word.chars().all(is_word))
}

impl Deeds {
    pub fn read(root: &Path, last: &Self) -> Self {
        let mut own = Self::default();
        let minds = texts(root, "minds", &[".mind"]);
        let bare = minds.iter().map(|(_, text)| text.trim_start_matches('\u{feff}'));
        let found = own_deeds(&bare.collect::<Vec<_>>());
        for ((file, _), deeds) in minds.iter().zip(found) {
            if let Some(deeds) = deeds {
                own.wanted
                    .extend(deeds.into_iter().map(|deed| (file.clone(), deed)));
            } else {
                let old = last.wanted.iter().filter(|(known, _)| known == file);
                own.wanted.extend(old.cloned());
                own.broken.insert(file.clone());
            }
        }
        let scripts = texts(root, "scripts", &[]);
        let blocks = texts(root, "assets", &[".block"]);
        let mut rules = texts(root, "rules", &[]);
        rules.extend(texts(root, "checks", &[]));
        let scenes = scenes(root);
        own.commons = scripts
            .iter()
            .flat_map(|(file, text)| commons(file, text))
            .collect();
        for (file, text) in scripts.iter().chain(&blocks) {
            crate::mentions::said(Tongue::of(Path::new(file)), text, &mut own.said);
        }
        own.bridges = Bridges::read(&Sources {
            scripts: &scripts,
            blocks: &blocks,
            minds: &minds,
            rules: &rules,
            scenes: &scenes,
        });
        if own.wanted.is_empty() {
            return own;
        }
        let asked: BTreeSet<String> = own.wanted.iter().map(|(_, deed)| deed.deed.clone()).collect();
        for (file, text) in scripts.iter().chain(&blocks) {
            let told = TOLD.iter().any(|end| file.ends_with(end));
            for (index, line) in text.lines().enumerate() {
                let own_name = made(line).filter(|_| told);
                let names = quoted(line).filter(|word| asked.contains(*word));
                let names = own_name
                    .map(|name| (name, true))
                    .into_iter()
                    .chain(names.map(|name| (name, false)));
                for (name, told) in names {
                    own.origins.entry(name.to_owned()).or_default().push(Origin {
                        file: file.clone(),
                        line: index as u32 + 1,
                        told,
                    });
                }
            }
        }
        own.doubt(&scripts, &scenes);
        own.call();
        own
    }

    fn doubt(&mut self, scripts: &[(String, String)], scenes: &[(String, String, String)]) {
        let lost = |deed: &Wanted| !self.origins.contains_key(&deed.deed);
        if !self.wanted.iter().any(|(_, deed)| lost(deed)) {
            return;
        }
        let scenes = scenes.iter().map(|(.., text)| text.as_str());
        let scripts = scripts.iter().map(|(_, text)| text.as_str());
        let thinkers: String = scenes.chain(scripts).collect();
        let used = |mind: &str| thinkers.contains(&format!("\"{mind}\""));
        let known = || {
            let told = self
                .origins
                .iter()
                .filter(|(_, all)| all.iter().any(|origin| origin.told));
            told.map(|(name, _)| name.as_str())
                .chain(DEEDS.iter().map(|(name, _)| *name))
        };
        let lost = self
            .wanted
            .iter()
            .filter(|(file, deed)| lost(deed) && used(&deed.mind) && !self.broken.contains(file));
        let doubts = lost.map(|(file, deed)| Doubt {
            file: file.clone(),
            line: deed.line as u32,
            deed: deed.deed.clone(),
            given: deed.given.len(),
            near: near(&deed.deed, known()).map(str::to_owned),
            script: self.home(file),
        });
        self.doubts = doubts.collect();
    }

    fn weights(&self, mind: &str) -> HashMap<&str, usize> {
        let own = self.wanted.iter().filter(|(file, _)| file == mind);
        let names: BTreeSet<_> = own.map(|(_, deed)| deed.deed.as_str()).collect();
        let mut found = HashMap::new();
        for origin in names.iter().filter_map(|name| self.origins.get(*name)).flatten() {
            *found.entry(origin.file.as_str()).or_insert(0) += if origin.told { 2 } else { 1 };
        }
        found
    }

    fn home(&self, mind: &str) -> Option<String> {
        let weights = self.weights(mind).into_iter();
        let told = weights.filter(|(file, _)| TOLD.iter().any(|end| file.ends_with(end)));
        let best = told.max_by_key(|(file, count)| (*count, std::cmp::Reverse(*file)));
        best.map(|(file, _)| file.to_owned())
    }

    pub fn origin(&self, mind: &str, deed: &str) -> Option<&Origin> {
        let wanted = |(file, own): &(String, Wanted)| file == mind && own.deed == deed;
        if !self.wanted.iter().any(wanted) {
            return None;
        }
        let weights = self.weights(mind);
        let weight = |origin: &Origin| weights.get(origin.file.as_str()).copied().unwrap_or(0);
        let all = self.origins.get(deed)?.iter();
        all.max_by_key(|origin| {
            (
                origin.told,
                weight(origin),
                std::cmp::Reverse((&origin.file, origin.line)),
            )
        })
    }

    fn call(&mut self) {
        let mut callers: HashMap<String, BTreeMap<String, Vec<(String, u32)>>> = HashMap::new();
        for (mind, own) in &self.wanted {
            let origin = self.origin(mind, &own.deed).filter(|origin| origin.told);
            if let Some(origin) = origin {
                let known = callers.entry(origin.file.clone()).or_default();
                let known = known.entry(own.deed.clone()).or_default();
                known.push((mind.clone(), own.line as u32));
            }
        }
        self.callers = callers;
    }

    pub fn callers(&self, script: &str, deed: &str) -> &[(String, u32)] {
        let known = self.callers.get(script).and_then(|known| known.get(deed));
        known.map_or(&[], Vec::as_slice)
    }

    pub fn names(&self, file: &str) -> BTreeSet<String> {
        if file.ends_with(".mind") {
            let own = self.wanted.iter().filter(|(mind, _)| mind == file);
            return own.map(|(_, deed)| deed.deed.clone()).collect();
        }
        let known = self.callers.get(file).into_iter();
        known.flat_map(|known| known.keys().cloned()).collect()
    }

    pub fn findings(&self) -> impl Iterator<Item = Finding> + '_ {
        let doubts = self.doubts.iter().map(|doubt| Finding {
            severe: true,
            who: format!("{}:{}", doubt.file, doubt.line),
            text: "check.deed".to_owned(),
            about: doubt.about(),
            why: String::new(),
            rule: Some((doubt.file.clone(), doubt.line)),
            place: Place::File(doubt.file.clone()),
        });
        doubts.chain(self.bridges.findings())
    }
}

impl Doubt {
    pub fn about(&self) -> String {
        match &self.near {
            Some(near) => format!("{near}? {}", self.deed),
            None => self.deed.clone(),
        }
    }

    pub fn body(&self, text: &str) -> Option<String> {
        let given: Vec<_> = (1..=self.given).map(|place| format!("word_{place}")).collect();
        let head = format!("{}({})", self.deed, given.join(", "));
        if self.script.as_deref()?.ends_with(".thrust") {
            return Some(format!("function {head} {{\n    return true\n}}\n"));
        }
        let part = text.lines().find_map(|line| {
            let (name, rest) = line.trim_start().strip_prefix("local ")?.split_once('=')?;
            rest.trim_start()
                .starts_with("part")
                .then(|| name.trim().to_owned())
        })?;
        Some(format!("function {part}:{head}\n    return true\nend\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functions_are_found_in_both_languages() {
        let lines = [
            "function chase() {",
            "function Guard:chase(delta)",
            "  Guard.chase = function(self)",
            "local function chase(a)",
        ];
        assert!(lines.iter().all(|line| made(line) == Some("chase")));
        assert_eq!(made("chase()"), None);
        assert_eq!(
            quoted("if is_doing(\"flee\") or doing() == 'nap'").collect::<Vec<_>>(),
            ["flee", "nap"]
        );
    }

    #[test]
    fn a_new_deed_fits_its_script() {
        let mut doubt = Doubt {
            deed: "nap".into(),
            given: 1,
            ..Doubt::default()
        };
        assert_eq!(doubt.body(""), None);
        doubt.script = Some("scripts/a.thrust".into());
        assert_eq!(
            doubt.body("").unwrap(),
            "function nap(word_1) {\n    return true\n}\n"
        );
        doubt.script = Some("scripts/a.lua".into());
        let made = doubt.body("local Cat = part { a = 1 }\n").unwrap();
        assert_eq!(made, "function Cat:nap(word_1)\n    return true\nend\n");
        assert_eq!(doubt.body("x = 1"), None);
    }
}

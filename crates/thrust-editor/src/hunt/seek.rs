use crate::desk::text::is_word;
use crate::project::SCENE_END;
use crate::shades::Graph;
use crate::tongue::Tongue;
use serde_json::Value;
use std::path::{Path, PathBuf};
use thrust_play::split_reference;
use thrust_play_build::blocks::Program;

const MOST: usize = 2000;
const LARGEST: u64 = 2 << 20;
const DEEP: u32 = 4;
const SILENT: [&str; 3] = ["is", "kind", "version"];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Ways {
    pub exact: bool,
    pub whole: bool,
    pub quoted: bool,
}

pub struct Needle {
    letters: Vec<char>,
    ways: Ways,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Code,
    Blocks,
    Drawn,
    Scene,
    Prefab,
}

#[derive(PartialEq, Debug)]
pub enum Spot {
    Line(u32),
    Block,
    Thing(u32),
}

#[derive(PartialEq, Debug)]
pub struct Found {
    pub spot: Spot,
    pub label: String,
    pub text: String,
    pub mark: [usize; 2],
}

pub struct File {
    pub path: PathBuf,
    pub kind: Kind,
    pub found: Vec<Found>,
}

#[derive(Default)]
pub struct Answer {
    pub files: Vec<File>,
    pub more: bool,
}

fn small(letter: char) -> char {
    letter.to_lowercase().next().unwrap_or(letter)
}

impl Needle {
    pub fn new(wanted: &str, ways: Ways) -> Option<Self> {
        let letters: Vec<_> = if ways.exact {
            wanted.chars().collect()
        } else {
            wanted.chars().map(small).collect()
        };
        (!letters.is_empty()).then_some(Self { letters, ways })
    }

    fn end(&self, rest: &str) -> Option<usize> {
        let mut letters = rest.char_indices();
        for wanted in &self.letters {
            let (_, letter) = letters.next()?;
            let letter = if self.ways.exact { letter } else { small(letter) };
            if letter != *wanted {
                return None;
            }
        }
        Some(letters.next().map_or(rest.len(), |(at, _)| at))
    }

    fn stands(&self, before: Option<char>, after: Option<char>) -> bool {
        let edge = |letter: Option<char>| !letter.is_some_and(is_word);
        let quotes = before == after && matches!(before, Some('"' | '\''));
        (!self.ways.whole || (edge(before) && edge(after))) && (!self.ways.quoted || quotes)
    }

    pub fn spots(&self, text: &str) -> Vec<[usize; 2]> {
        let mut spots = Vec::new();
        let (mut before, mut next) = (None, 0);
        for (at, letter) in text.char_indices() {
            if at >= next
                && let Some(end) = self.end(&text[at..])
                && self.stands(before, text[at + end..].chars().next())
            {
                spots.push([at, at + end]);
                next = at + end;
            }
            before = Some(letter);
        }
        spots
    }

    fn in_value(&self, text: &str) -> Vec<[usize; 2]> {
        if !self.ways.quoted {
            return self.spots(text);
        }
        let name = split_reference(text).0;
        match self.end(name) {
            Some(end) if end == name.len() => vec![[0, end]],
            _ => Vec::new(),
        }
    }
}

fn swapped(text: &str, spots: &[[usize; 2]], instead: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for [from, to] in spots {
        out.push_str(&text[last..*from]);
        out.push_str(instead);
        last = *to;
    }
    out.push_str(&text[last..]);
    out
}

fn each_text<'a>(value: &'a Value, label: &str, see: &mut dyn FnMut(&str, &'a str)) {
    match value {
        Value::String(text) => see(label, text),
        Value::Array(list) => list.iter().for_each(|value| each_text(value, label, see)),
        Value::Object(map) => {
            let own = map.get("is").and_then(Value::as_str);
            for (key, value) in map {
                if own.is_some() && SILENT.contains(&key.as_str()) {
                    continue;
                }
                let label = match own {
                    Some(own) => own.replace('_', " "),
                    None if label.is_empty() => key.clone(),
                    None => format!("{label}.{key}"),
                };
                each_text(value, &label, see);
            }
        }
        _ => {}
    }
}

fn swap_texts(value: &mut Value, needle: &Needle, instead: &str) {
    match value {
        Value::String(text) => *text = swapped(text, &needle.in_value(text), instead),
        Value::Array(list) => list
            .iter_mut()
            .for_each(|value| swap_texts(value, needle, instead)),
        Value::Object(map) => {
            for (key, value) in map {
                if !SILENT.contains(&key.as_str()) {
                    swap_texts(value, needle, instead);
                }
            }
        }
        _ => {}
    }
}

pub fn replaced(kind: Kind, text: &str, needle: &Needle, instead: &str) -> Option<String> {
    let next = match kind {
        Kind::Code => swapped(text, &needle.spots(text), instead),
        Kind::Blocks => {
            let mut value = serde_json::from_str(text).ok()?;
            swap_texts(&mut value, needle, instead);
            Program::read(&value.to_string()).ok()?.show()
        }
        Kind::Drawn | Kind::Scene | Kind::Prefab => return None,
    };
    (next != text).then_some(next)
}

pub fn look(kind: Kind, text: &str, needle: &Needle) -> Vec<Found> {
    let mut found = Vec::new();
    let mut keep = |spot: Spot, label: &str, text: &str, spots: Vec<[usize; 2]>| {
        found.extend(spots.first().map(|mark| Found {
            spot,
            label: label.to_owned(),
            text: text.to_owned(),
            mark: *mark,
        }));
    };
    match kind {
        Kind::Code | Kind::Drawn => {
            for (line, text) in (1..).zip(text.lines()) {
                if !text.starts_with("//graph ") {
                    keep(Spot::Line(line), "", text, needle.spots(text));
                }
            }
        }
        Kind::Blocks => {
            let value = serde_json::from_str::<Value>(text).unwrap_or_default();
            let stacks = value.get("stacks").unwrap_or(&Value::Null);
            let variables = value.get("variables").and_then(Value::as_array);
            for name in variables
                .into_iter()
                .flatten()
                .filter_map(|own| own["name"].as_str())
            {
                keep(Spot::Block, "", name, needle.in_value(name));
            }
            each_text(stacks, "", &mut |label, text| {
                keep(Spot::Block, label, text, needle.in_value(text));
            });
        }
        Kind::Scene | Kind::Prefab => {
            let value = serde_json::from_str::<Value>(text).unwrap_or_default();
            for thing in value["things"].as_array().into_iter().flatten() {
                let id = thing["id"].as_u64().unwrap_or(0) as u32;
                let name = thing.pointer("/parts/Name/text").and_then(Value::as_str);
                let name = name.unwrap_or_default();
                each_text(&thing["parts"], "", &mut |label, text| {
                    let label = format!("{name}  ·  {label}");
                    keep(Spot::Thing(id), &label, text, needle.in_value(text));
                });
            }
        }
    }
    found
}

pub fn kind_of(path: &Path, text: &str) -> Option<Kind> {
    let name = path.file_name()?.to_string_lossy();
    if name.ends_with(SCENE_END) {
        return Some(Kind::Scene);
    }
    if name.ends_with(".json") {
        return Some(Kind::Prefab);
    }
    Some(match Tongue::known(path).then(|| Tongue::of(path)) {
        Some(Tongue::Blocks) => Kind::Blocks,
        Some(_) => Kind::Code,
        None if name.ends_with(".glsl") && Graph::read(text).is_some() => Kind::Drawn,
        None if name.ends_with(".glsl") || name.ends_with(".rules") || name.ends_with(".mind") => Kind::Code,
        None => return None,
    })
}

fn files(folder: &Path, deep: u32, out: &mut Vec<PathBuf>) {
    let list = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut list: Vec<_> = list.collect();
    list.sort_by_key(std::fs::DirEntry::file_name);
    for file in list {
        let Ok(facts) = file.metadata() else { continue };
        if facts.is_file() && facts.len() <= LARGEST {
            out.push(file.path());
        } else if facts.is_dir() && deep > 0 {
            files(&file.path(), deep - 1, out);
        }
    }
}

pub fn search(
    root: &Path,
    open: &[(PathBuf, String)],
    needle: &Needle,
    go_on: impl Fn() -> bool,
) -> Option<Answer> {
    let mut paths = Vec::new();
    for folder in [
        "scripts", "rules", "checks", "minds", "shaders", "scenes", "prefabs",
    ] {
        files(&root.join(folder), DEEP, &mut paths);
    }
    let mut answer = Answer::default();
    let mut count = 0;
    for path in paths {
        if !go_on() {
            return None;
        }
        let own = open.iter().find(|(known, _)| *known == path);
        let text = match own {
            Some((_, text)) => text.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(_) => continue,
            },
        };
        let Some(kind) = kind_of(&path, &text) else {
            continue;
        };
        let mut found = look(kind, &text, needle);
        if count + found.len() > MOST {
            found.truncate(MOST - count);
            answer.more = true;
        }
        count += found.len();
        if !found.is_empty() {
            answer.files.push(File { path, kind, found });
        }
        if answer.more {
            break;
        }
    }
    Some(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn needle(text: &str, [exact, whole, quoted]: [bool; 3]) -> Needle {
        Needle::new(text, Ways { exact, whole, quoted }).unwrap()
    }

    #[test]
    fn letters_words_and_strings_are_told_apart() {
        let text = "door Door doorway \"Door\" ДВЕРЬ дверь";
        let count = |wanted, ways| needle(wanted, ways).spots(text).len();
        assert_eq!(count("door", [false; 3]), 4);
        assert_eq!(count("Door", [true, false, false]), 2);
        assert_eq!(count("door", [false, true, false]), 3);
        assert_eq!(count("door", [false, false, true]), 1);
        assert_eq!(count("дверь", [false; 3]), 2);
        assert!(Needle::new("", Ways::default()).is_none());
        assert_eq!(needle("aa", [false; 3]).spots("aaaaa").len(), 2);
    }

    #[test]
    fn code_is_replaced_and_keeps_its_line_ends() {
        let text = "a.find(\"Door\")\r\nDoor = 1\r\n";
        let quoted = needle("Door", [true, false, true]);
        let next = replaced(Kind::Code, text, &quoted, "Gate").unwrap();
        assert_eq!(next, "a.find(\"Gate\")\r\nDoor = 1\r\n");
        assert_eq!(replaced(Kind::Code, &next, &quoted, "Gate"), None);
    }

    #[test]
    fn blocks_are_searched_by_their_words_and_stay_whole() {
        let text = include_str!("../../../../tests/templates/blocks/scripts/star.blocks");
        let fox = needle("Fox", [true, false, true]);
        let found = look(Kind::Blocks, text, &fox);
        assert!(!found.is_empty() && found[0].label == "when touch");
        let next = replaced(Kind::Blocks, text, &fox, "Wolf \"1\"").unwrap();
        assert!(Program::read(&next).is_ok() && look(Kind::Blocks, &next, &fox).is_empty());
        assert!(look(Kind::Blocks, text, &needle("when_touch", [false; 3])).is_empty());
    }

    #[test]
    fn a_project_is_searched_with_the_text_that_is_not_saved_yet() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/isle");
        let spark = needle("spark", [false; 3]);
        let answer = search(&root, &[], &spark, || true).unwrap();
        let kinds: Vec<_> = answer.files.iter().map(|file| file.kind).collect();
        assert!(kinds.contains(&Kind::Prefab) && kinds.contains(&Kind::Scene));
        let open = [(root.join("scripts/shade.lua"), "local sparkle = 1".to_owned())];
        let answer = search(&root, &open, &needle("sparkle", [false; 3]), || true).unwrap();
        assert_eq!(answer.files[0].found[0].spot, Spot::Line(1));
        assert!(search(&root, &[], &spark, || false).is_none());
    }
}

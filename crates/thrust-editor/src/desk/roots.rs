use super::text::is_word;
use crate::tongue::Tongue;
use std::path::{Path, PathBuf};
use thrust_play::places::Places;

const LONGEST: usize = 80;
const MOST: usize = 12;
const LARGEST: u64 = 2 << 20;
const FACTS: [&str; 15] = [
    "know",
    "known",
    "forget",
    "forgetothers",
    "change",
    "changefact",
    "istrue",
    "countfacts",
    "findfact",
    "findfacts",
    "nearestfact",
    "count",
    "find",
    "first",
    "why",
];
const GIVES: [&str; 4] = ["know", "change", "changefact", "setfact"];
const NO_TYPES: [&str; 14] = [
    "return", "new", "await", "throw", "else", "in", "is", "as", "yield", "case", "goto", "out", "ref", "not",
];

pub struct Asked {
    pub root: PathBuf,
    pub path: PathBuf,
    pub word: String,
    pub before: String,
    pub pages: Vec<(PathBuf, String)>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Root {
    pub path: PathBuf,
    pub line: u32,
    pub first: u32,
    pub lines: Vec<String>,
}

fn starts<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(word)?;
    (!rest.starts_with(is_word)).then_some(rest)
}

fn is_put(rest: &str) -> bool {
    let rest = rest.trim_start();
    rest.starts_with('=') && !rest.starts_with("==")
}

fn plain(name: &str) -> String {
    let name: String = name.chars().filter(|letter| *letter != '_').collect();
    let name = name.to_lowercase();
    name.strip_suffix("as").map(str::to_owned).unwrap_or(name)
}

fn calls(before: &str) -> Vec<String> {
    let mut open = Vec::new();
    let mut from = 0;
    for (at, letter) in before.char_indices() {
        match letter {
            '(' => open.push(plain(&before[from..at])),
            ')' => drop(open.pop()),
            _ => {}
        }
        if !is_word(letter) {
            from = at + letter.len_utf8();
        }
    }
    open
}

pub fn is_fact(before: &str, tongue: Tongue) -> bool {
    tongue == Tongue::Rules || calls(before).iter().any(|name| FACTS.contains(&&name[..]))
}

fn typed(line: &str, word: &str) -> Option<(usize, bool)> {
    let at = line.match_indices(word).map(|(at, _)| at).find(|at| {
        let before = line[..*at].chars().next_back();
        !before.is_some_and(is_word) && starts(&line[*at..], word).is_some()
    })?;
    let kind = line[..at].trim_end();
    let fits = |letter: char| is_word(letter) || " <>[]?,".contains(letter);
    let last = kind.rsplit(' ').next().unwrap_or_default();
    if kind.is_empty() || !kind.chars().all(fits) || NO_TYPES.contains(&last) {
        return None;
    }
    let rest = line[at + word.len()..].trim_start();
    let called = rest.starts_with('(') || rest.starts_with('<');
    let whole = called && (!line.trim_end().ends_with(';') || line.contains("=>"));
    let value = is_put(rest) || rest.starts_with(';') || rest.starts_with('{');
    (whole || value).then_some((at, whole))
}

fn rank(line: &str, word: &str, tongue: Tongue) -> Option<u8> {
    let line = line.trim_start();
    let named = |heads: &[&str]| {
        let mut rest = line;
        while let Some((head, next)) = rest.split_once(char::is_whitespace) {
            if heads.contains(&head) && starts(next.trim_start(), word).is_some() {
                return true;
            }
            rest = next.trim_start();
            if head.is_empty() || !(head.starts_with("pub") || head.chars().all(char::is_lowercase)) {
                return false;
            }
        }
        false
    };
    let value = |line: &str| starts(line, word).is_some_and(is_put).then_some(1);
    match tongue {
        Tongue::Thrust => {
            if named(&["function"]) {
                return Some(0);
            }
            let bare = line
                .strip_prefix("shared ")
                .or(line.strip_prefix("given "))
                .unwrap_or(line);
            value(bare).or_else(|| (bare.trim_end() == word && bare != line).then_some(1))
        }
        Tongue::Lua => {
            let local = line.strip_prefix("local ").unwrap_or(line);
            let own = local.strip_prefix("function ").and_then(|rest| {
                let (name, _) = rest.split_once('(')?;
                name.rsplit(['.', ':']).next()
            });
            if own.is_some_and(|name| name.trim() == word) {
                return Some(0);
            }
            let last = local.split('=').next().unwrap_or_default().trim_end();
            let tail = last.rsplit('.').next().unwrap_or_default();
            let made = tail == word && is_put(&local[last.len()..]);
            made.then(|| u8::from(!local.contains("function")))
        }
        Tongue::Rust => {
            let items = ["fn", "struct", "enum", "trait", "type", "mod", "macro_rules!"];
            if named(&items) {
                Some(0)
            } else {
                named(&["const", "static", "let", "mut"]).then_some(1)
            }
        }
        Tongue::Sharp | Tongue::Shader => {
            if named(&["class", "struct", "enum", "interface", "record", "#define"]) {
                return Some(0);
            }
            typed(line, word).map(|(_, whole)| u8::from(!whole))
        }
        Tongue::Minds => named(&["mind", "goal", "function"]).then_some(0),
        Tongue::Rules | Tongue::Blocks => None,
    }
}

fn depth(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn cut(text: &str, at: usize, tongue: Tongue, path: &Path) -> Root {
    let lines: Vec<&str> = text.lines().collect();
    let note = tongue.note().trim_end();
    let mut first = at;
    while first > 0 && lines[first - 1].trim_start().starts_with(note) {
        first -= 1;
    }
    let own = depth(lines[at]);
    let mut last = at;
    if tongue == Tongue::Rules {
        while last + 1 < lines.len() && !lines[last].trim_end().ends_with('.') {
            last += 1;
        }
    } else {
        let deeper = lines[at + 1..].iter().find(|line| !line.trim().is_empty());
        let opens = deeper.is_some_and(|line| depth(line) > own || line.trim() == "{");
        for (index, line) in lines.iter().enumerate().skip(at + 1).filter(|_| opens) {
            if line.trim().is_empty() || depth(line) > own {
                continue;
            }
            if line.trim() == "{" {
                continue;
            }
            if line.trim_start().starts_with(['}', ')', ']']) || line.trim_start().starts_with("end") {
                last = index;
            }
            break;
        }
    }
    let last = last.min(first + LONGEST);
    Root {
        path: path.to_owned(),
        line: at as u32 + 1,
        first: first as u32 + 1,
        lines: lines[first..=last.max(at)]
            .iter()
            .map(|line| (*line).to_owned())
            .collect(),
    }
}

fn named(text: &str, word: &str, tongue: Tongue, path: &Path) -> Vec<(u8, Root)> {
    let ranks = text.lines().enumerate();
    let found = ranks.filter_map(|(at, line)| Some((rank(line, word, tongue)?, at)));
    let mut found: Vec<_> = found.collect();
    let best = found.iter().map(|(rank, _)| *rank).min();
    found.retain(|(rank, _)| Some(*rank) == best);
    if best == Some(1) {
        found.truncate(1);
    }
    let all = found.into_iter();
    all.map(|(rank, at)| (rank, cut(text, at, tongue, path)))
        .collect()
}

fn heads(text: &str, word: &str, path: &Path) -> Vec<Root> {
    let mut found: Vec<Root> = Vec::new();
    let mut fresh = true;
    for (at, line) in text.lines().enumerate() {
        let bare = line.trim();
        if bare.is_empty() || bare.starts_with('%') {
            continue;
        }
        let begins = std::mem::replace(&mut fresh, bare.ends_with('.') || bare.contains(". %"));
        if !begins || !starts(bare, word).is_some_and(|rest| rest.trim_start().starts_with('(')) {
            continue;
        }
        let own = cut(text, at, Tongue::Rules, path);
        match found.last_mut() {
            Some(last) if last.first + last.lines.len() as u32 == own.first => last.lines.extend(own.lines),
            _ => found.push(own),
        }
    }
    found
}

fn gives(text: &str, word: &str, path: &Path) -> Vec<Root> {
    let mut found = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let given = line.match_indices(word).any(|(from, _)| {
            let whole = !line[..from].ends_with(is_word) && starts(&line[from..], word).is_some();
            let last = calls(&line[..from]).pop();
            whole && last.is_some_and(|name| GIVES.contains(&&name[..]))
        });
        if given {
            found.push(Root {
                path: path.to_owned(),
                line: at as u32 + 1,
                first: at as u32 + 1,
                lines: vec![line.trim().to_owned()],
            });
        }
    }
    found
}

fn read(asked: &Asked, path: &Path) -> String {
    if let Some((_, text)) = asked.pages.iter().find(|(own, _)| super::same(own, path)) {
        return text.clone();
    }
    if std::fs::metadata(path).is_ok_and(|about| about.len() > LARGEST) {
        return String::new();
    }
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.replace("\r\n", "\n")
}

fn relations(asked: &Asked, places: &Places) -> Vec<Root> {
    let word = &asked.word;
    let checks = places.files("checks");
    let mut kinds = [places.files("rules"), checks];
    if kinds[1].iter().any(|path| super::same(path, &asked.path)) {
        kinds.reverse();
    }
    for files in &kinds {
        let found = files
            .iter()
            .flat_map(|path| heads(&read(asked, path), word, path));
        let mut found: Vec<_> = found.collect();
        if !found.is_empty() {
            found.sort_by_key(|root| !super::same(&root.path, &asked.path));
            return found;
        }
    }
    let scripts = places.files("scripts");
    let scripts = scripts.iter().filter(|path| Tongue::of(path) != Tongue::Blocks);
    scripts
        .flat_map(|path| gives(&read(asked, path), word, path))
        .collect()
}

fn functions(asked: &Asked, places: &Places) -> Vec<Root> {
    let tongue = Tongue::of(&asked.path);
    let mut found = named(&read(asked, &asked.path), &asked.word, tongue, &asked.path);
    if found.is_empty() {
        let files = places.files(tongue.folder());
        let files = files.iter().filter(|path| Tongue::of(path) == tongue);
        let others = files.flat_map(|path| named(&read(asked, path), &asked.word, tongue, path));
        found = others.filter(|(rank, _)| *rank == 0).collect();
        let owner = asked.before.strip_suffix('.').unwrap_or_default();
        let owner = plain(owner.rsplit(|letter| !is_word(letter)).next().unwrap_or_default());
        let mine = |path: &Path| {
            path.file_stem()
                .is_some_and(|own| plain(&own.to_string_lossy()) == owner)
        };
        found.sort_by_key(|(_, root)| !mine(&root.path));
        if !owner.is_empty() && !found.iter().any(|(_, root)| mine(&root.path)) {
            let files = places.files("scripts");
            let files = files
                .iter()
                .filter(|path| mine(path) && Tongue::of(path) != Tongue::Blocks);
            let foreign = files.flat_map(|path| {
                let tongue = Tongue::of(path);
                let word = match tongue {
                    Tongue::Sharp => thrust_play_build::commands::pascal(&asked.word),
                    _ => asked.word.clone(),
                };
                named(&read(asked, path), &word, tongue, path)
            });
            let foreign: Vec<_> = foreign.filter(|(rank, _)| *rank == 0).collect();
            if !foreign.is_empty() {
                found = foreign;
            }
        }
    }
    found.into_iter().map(|(_, root)| root).collect()
}

pub fn find(asked: &Asked) -> Vec<Root> {
    let places = Places::of(&asked.root);
    let tongue = Tongue::of(&asked.path);
    let fact = is_fact(&asked.before, tongue);
    let ways: [fn(&Asked, &Places) -> Vec<Root>; 2] = if fact {
        [relations, functions]
    } else {
        [functions, relations]
    };
    let found = ways.iter().map(|way| way(asked, &places));
    let mut found = found
        .into_iter()
        .find(|found| !found.is_empty())
        .unwrap_or_default();
    found.truncate(MOST);
    found
}

pub fn at(path: &Path, text: &str, line: u32) -> Option<Root> {
    let at = (line as usize).saturating_sub(1);
    (at < text.lines().count()).then(|| cut(text, at, Tongue::of(path), path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str, word: &str, tongue: Tongue) -> Vec<Vec<String>> {
        let found = named(text, word, tongue, Path::new("a"));
        found.into_iter().map(|(_, root)| root.lines).collect()
    }

    #[test]
    fn functions_of_every_language_are_found_whole() {
        let thrust = "speed = 5\n// Turns.\nfunction turn(who) {\n    if who = me {\n        turn(who)\n    }\n}\n\nevery step { turn(me) }\n";
        let found = lines(thrust, "turn", Tongue::Thrust);
        assert_eq!((found.len(), found[0].len()), (1, 6));
        assert_eq!(found[0][0], "// Turns.");
        assert_eq!(lines(thrust, "speed", Tongue::Thrust), [["speed = 5"]]);
        let lua = "local Door = {}\nfunction Door:open(by)\n  self.by = by\nend\nreturn Door\n";
        assert_eq!(lines(lua, "open", Tongue::Lua)[0].len(), 3);
        assert_eq!(lines(lua, "Door", Tongue::Lua), [["local Door = {}"]]);
        let sharp = "class Door : Part\n{\n    public float Speed = 2;\n    void Open(int by)\n    {\n        Open(by);\n        return Open(1);\n    }\n}\n";
        assert_eq!(lines(sharp, "Open", Tongue::Sharp)[0].len(), 5);
        assert_eq!(lines(sharp, "Door", Tongue::Sharp)[0].len(), 9);
        assert_eq!(lines(sharp, "Speed", Tongue::Sharp).len(), 1);
        let rust = "pub fn open(a: u32) {\n    open(a);\n}\n\npub(crate) struct Door;\n";
        assert_eq!(lines(rust, "open", Tongue::Rust)[0].len(), 3);
        assert_eq!(lines(rust, "Door", Tongue::Rust).len(), 1);
        let shader = "float wave(vec2 at) {\n    return sin(at.x);\n}\nvec3 b = wave(c);\n";
        assert_eq!(lines(shader, "wave", Tongue::Shader)[0].len(), 3);
    }

    #[test]
    fn relations_are_found_in_rules_and_where_scripts_tell_them() {
        let rules = "% Who lies.\nlies(X) :- says(X, A),\n    placed(X, B).\nlies(X) :- odd(X).\n\nodd(X) :- lies(X).\nlies(bob).\n";
        let found = heads(rules, "lies", Path::new("a"));
        let sizes: Vec<_> = found.iter().map(|root| (root.line, root.lines.len())).collect();
        assert_eq!(sizes, [(2, 4), (7, 1)]);
        let script = "when start {\n    know(says(me, room))\n    if known(says(me, _)) { go() }\n}";
        let found = gives(script, "says", Path::new("a"));
        assert_eq!((found.len(), found[0].line), (1, 2));
        assert_eq!(gives("self:know(\"open(me)\")", "open", Path::new("a")).len(), 1);
    }

    #[test]
    fn a_word_inside_a_question_is_a_fact() {
        assert!(is_fact("if known(", Tongue::Thrust));
        assert!(is_fact("x = find_fact(goal(", Tongue::Thrust));
        assert!(is_fact("if self:is_true(\"", Tongue::Lua));
        assert!(is_fact("if (IsTrue(\"", Tongue::Sharp));
        assert!(!is_fact("if known(open(me)) { ", Tongue::Thrust));
        assert!(!is_fact("say(", Tongue::Thrust));
    }
}

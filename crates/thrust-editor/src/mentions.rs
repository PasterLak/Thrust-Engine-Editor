use crate::tongue::Tongue;
use crate::work::swap::Swap;
use std::collections::{BTreeMap, BTreeSet};

const SCENES: [&str; 8] = [
    "load_scene",
    "load_scene_with",
    "load_scene_one",
    "go_to_scene",
    "LoadScene",
    "GoToScene",
    "Go",
    "scene",
];
const PREFABS: [&str; 3] = ["make", "make_at", "Make"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Scene,
    Prefab,
    Material,
    Shader,
    Path,
    Word,
}

struct Piece {
    from: usize,
    to: usize,
    is_text: bool,
}

pub struct Part<'a> {
    pub old: &'a str,
    pub new: &'a str,
    pub stems: [&'a str; 2],
    pub own: &'a str,
}

pub struct Change<'a> {
    pub swap: Option<&'a Swap>,
    pub prefabs: &'a [(String, String)],
    pub part: Option<Part<'a>>,
    pub thing: Option<[&'a str; 2]>,
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn notes(tongue: Tongue) -> &'static str {
    match tongue {
        Tongue::Lua => "--",
        Tongue::Rules => "%",
        Tongue::Minds => "#",
        _ => "//",
    }
}

fn pieces(tongue: Tongue, text: &str) -> Vec<Piece> {
    let (mut found, mut at) = (Vec::new(), 0);
    let note = notes(tongue);
    let single = matches!(tongue, Tongue::Lua | Tongue::Rules | Tongue::Minds);
    while let Some(first) = text[at..].chars().next() {
        let rest = &text[at..];
        if tongue != Tongue::Blocks && rest.starts_with(note) {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if first == '"' || (single && first == '\'') {
            let from = at + 1;
            let mut hidden = false;
            let end = text[from..].char_indices().find(|(_, letter)| {
                let ends = !hidden && (*letter == first || *letter == '\n');
                hidden = !hidden && *letter == '\\';
                ends
            });
            let to = end.map_or(text.len(), |(end, _)| from + end);
            let is_text = true;
            found.push(Piece { from, to, is_text });
            at = (to + 1).min(text.len());
        } else if is_word(first) {
            let to = at + rest.find(|letter| !is_word(letter)).unwrap_or(rest.len());
            found.push(Piece {
                from: at,
                to,
                is_text: false,
            });
            at = to;
        } else {
            at += first.len_utf8();
        }
    }
    found
}

fn last_word(text: &str) -> &str {
    let text = text.trim_end();
    let start = text.rfind(|letter| !is_word(letter));
    &text[start.map_or(0, |at| at + text[at..].chars().next().map_or(1, char::len_utf8))..]
}

fn near_of<'t>(tongue: Tongue, text: &'t str, all: &[Piece], index: usize) -> &'t str {
    let before = &text[..all[index].from - 1];
    if tongue == Tongue::Blocks {
        let said = |piece: &Piece| &text[piece.from..piece.to];
        let named = (1..index).rev().find(|at| said(&all[at - 1]) == "is");
        return named.map_or("", |at| said(&all[at]));
    }
    let mut before = before.trim_end();
    if let Some(label) = before.strip_suffix(':') {
        before = label.trim_end_matches(is_word).trim_end();
    }
    before.strip_suffix('(').map_or("", last_word)
}

fn sort_of(tongue: Tongue, text: &str, all: &[Piece], index: usize) -> Sort {
    let own = &all[index];
    if !own.is_text {
        return Sort::Word;
    }
    let before = &text[..own.from - 1];
    let near = near_of(tongue, text, all, index);
    if SCENES.contains(&near) {
        return Sort::Scene;
    }
    if PREFABS.contains(&near) {
        return Sort::Prefab;
    }
    let line = before.rfind('\n').map_or(before, |at| &before[at..]);
    if line.contains("aterial") {
        Sort::Material
    } else if line.contains("hader") {
        Sort::Shader
    } else {
        Sort::Path
    }
}

pub fn at(tongue: Tongue, text: &str, caret: usize) -> Option<(Sort, &str)> {
    let all = pieces(tongue, text);
    let index = all.iter().position(|own| own.from <= caret && caret <= own.to)?;
    let own = &all[index];
    Some((sort_of(tongue, text, &all, index), &text[own.from..own.to]))
}

pub fn part_at(text: &str, caret: usize) -> &str {
    let from = text[..caret].rfind(|letter| !is_word(letter));
    let from = from.map_or(0, |at| at + text[at..].chars().next().map_or(1, char::len_utf8));
    let rest = &text[caret..];
    &text[from..caret + rest.find(|letter| !is_word(letter)).unwrap_or(rest.len())]
}

#[derive(Debug)]
pub struct Quote<'t> {
    pub call: &'t str,
    pub place: usize,
    pub first: &'t str,
    pub label: &'t str,
    pub compared: &'t str,
    pub range: [usize; 2],
}

pub const MESSAGES: &str = "\0message";

fn quoted<'t>(text: &'t str, all: &[Piece], index: usize) -> Quote<'t> {
    let own = &all[index];
    let begin = text[..own.from].rfind('\n').map_or(0, |at| at + 1);
    let mut before = text[begin..own.from - 1].trim_end();
    let mut quote = Quote {
        call: "",
        place: 0,
        first: "",
        label: "",
        compared: "",
        range: [own.from, own.to],
    };
    if let Some(rest) = before.strip_suffix(':') {
        quote.label = last_word(rest);
        before = rest.trim_end_matches(is_word).trim_end();
    }
    if let Some(rest) = before.strip_suffix(['=', '~', '!']) {
        quote.compared = last_word(rest.trim_end_matches(['=', '!', '~']));
        return quote;
    }
    let mut depth = 0;
    let inside = |at: usize| all.iter().any(|own| own.is_text && own.from <= at && at < own.to);
    for (at, sign) in before.char_indices().rev() {
        if inside(begin + at) {
            continue;
        }
        match sign {
            ')' | ']' | '}' => depth += 1,
            '(' if depth == 0 => {
                quote.call = last_word(&before[..at]);
                let first = all.iter().find(|own| own.from > begin + at);
                quote.first = first.map_or("", |own| &text[own.from..own.to]);
                break;
            }
            '(' | '[' | '{' if depth > 0 => depth -= 1,
            '[' | '{' => break,
            ',' if depth == 0 => quote.place += 1,
            _ => {}
        }
    }
    quote
}

pub fn quote(tongue: Tongue, line: &str, caret: usize) -> Option<Quote<'_>> {
    if !matches!(
        tongue,
        Tongue::Thrust | Tongue::Lua | Tongue::Sharp | Tongue::Rust
    ) {
        return None;
    }
    let all = pieces(tongue, line);
    let index = all
        .iter()
        .position(|own| own.is_text && own.from <= caret && caret <= own.to)?;
    let own = &all[index];
    let mut depth = 0_i32;
    for sign in line[own.from..caret].chars() {
        depth += i32::from(sign == '{') - i32::from(sign == '}');
    }
    let quote = quoted(line, &all, index);
    let closed = line[own.to..].starts_with(['"', '\'']);
    let range = [own.from, if closed { own.to } else { caret }];
    (depth <= 0 || tongue != Tongue::Thrust).then_some(Quote { range, ..quote })
}

pub fn said(tongue: Tongue, text: &str, out: &mut BTreeMap<String, BTreeSet<String>>) {
    let all = pieces(tongue, text);
    for (index, own) in all.iter().enumerate().filter(|(_, own)| own.is_text) {
        let word = &text[own.from..own.to];
        if word.is_empty() || word.len() > 40 || word.contains(['{', '\\', '\n']) {
            continue;
        }
        let name = if tongue == Tongue::Blocks {
            let first = index > 0 && &text[all[index - 1].from..all[index - 1].to] == "slots";
            match near_of(tongue, text, &all, index) {
                "send" | "hear" | "when_hear" | "heard" if first => MESSAGES,
                _ => continue,
            }
        } else {
            let quote = quoted(text, &all, index);
            let place = match quote.call {
                "send_to" | "SendTo" => 1,
                "when" | "When" if matches!(quote.first, "hear") => 1,
                "send" | "hear" | "heard" | "send_with" | "Send" | "Heard" => 0,
                _ => usize::MAX,
            };
            if quote.place == place && quote.label != "to" || quote.compared == "message" {
                MESSAGES
            } else if quote.compared.is_empty() {
                continue;
            } else {
                quote.compared
            }
        };
        out.entry(name.to_owned()).or_default().insert(word.to_owned());
    }
}

fn is_step(letter: char) -> bool {
    is_word(letter) || matches!(letter, '.' | ' ' | '-')
}

fn led(path: &str, part: &Part) -> Option<String> {
    let mut steps: Vec<_> = path.split('.').collect();
    let is_value = |step: &str| step.starts_with(|first: char| first.is_lowercase() || first == '_');
    let place = if steps.len() > 1 && steps[0].trim() == part.old && is_value(steps[1]) {
        0
    } else if steps.len() > 2 && steps[1] == part.old && is_value(steps[2]) {
        1
    } else {
        return None;
    };
    let step = steps[place].replace(part.old, part.new);
    steps[place] = &step;
    Some(steps.join("."))
}

fn slug(name: &str) -> String {
    thrust_play::rules::snake(name)
}

fn fact(word: &str, called: bool, part: &Part) -> Option<String> {
    let rest = word.strip_prefix(&slug(part.old))?.strip_prefix('_')?;
    let known = || part.own.split(|letter| !is_word(letter)).any(|own| own == rest);
    (called && !rest.is_empty() && known()).then(|| format!("{}_{rest}", slug(part.new)))
}

fn facts_in(text: &str, part: &Part) -> Option<String> {
    let (mut out, mut done) = (String::new(), 0);
    for (at, _) in text.match_indices('(') {
        let word = last_word(&text[done..at]);
        if let Some(next) = fact(word, true, part) {
            out.push_str(&text[done..at - word.len()]);
            out.push_str(&next);
            done = at;
        }
    }
    out.push_str(&text[done..]);
    (done > 0).then_some(out)
}

fn paths_in(text: &str, part: &Part) -> Option<String> {
    let (mut out, mut changed, mut rest) = (String::new(), false, text);
    while !rest.is_empty() {
        let end = rest.find(|letter| !is_step(letter)).unwrap_or(rest.len());
        let next = led(&rest[..end], part);
        changed |= next.is_some();
        out.push_str(next.as_deref().unwrap_or(&rest[..end]));
        rest = &rest[end..];
        let skip = rest.find(is_step).unwrap_or(rest.len());
        out.push_str(&rest[..skip]);
        rest = &rest[skip..];
    }
    changed.then_some(out)
}

const ON_THINGS: [&str; 22] = [
    "when_touch",
    "when_apart",
    "touches",
    "distance_to",
    "sees",
    "count_of",
    "go_to",
    "face",
    "follow",
    "walk_to",
    "trail",
    "look_at",
    "turn_towards",
    "way_to",
    "copy",
    "thing",
    "nearest",
    "all",
    "open_menu",
    "close_menu",
    "touch",
    "apart",
];
const ON_FACTS: [&str; 9] = [
    "known",
    "know",
    "forget",
    "change_fact",
    "find_fact",
    "find_facts",
    "nearest_fact",
    "count_facts",
    "why",
];

fn atoms(text: &str, [old, new]: [&str; 2]) -> Option<String> {
    let [old, new] = [old, new].map(thrust_play::rules::plain);
    let (mut out, mut done) = (String::new(), 0);
    let ends = text.match_indices(|letter| !is_word(letter)).map(|(at, _)| at);
    let mut from = 0;
    for at in ends.chain([text.len()]) {
        if from <= at && text[from..at] == *old && !text[at..].starts_with('(') {
            out.push_str(&text[done..from]);
            out.push_str(&new);
            done = at;
        }
        from = at + text[at..].chars().next().map_or(1, char::len_utf8);
    }
    out.push_str(&text[done..]);
    (done > 0).then_some(out)
}

fn is_asked(text: &str, at: usize) -> bool {
    let begin = text[..at].rfind('\n').map_or(0, |at| at + 1);
    let mut depth = 0;
    for (place, sign) in text[begin..at].char_indices().rev() {
        match sign {
            ')' => depth += 1,
            '(' if depth > 0 => depth -= 1,
            '(' if ON_FACTS.contains(&last_word(&text[begin..begin + place])) => return true,
            _ => {}
        }
    }
    false
}

impl Change<'_> {
    fn thing(&self, tongue: Tongue, text: &str, all: &[Piece], index: usize) -> Option<String> {
        let [old, new] = self.thing?;
        let piece = &all[index];
        let own = &text[piece.from..piece.to];
        if !piece.is_text {
            let atom = match tongue {
                Tongue::Rules | Tongue::Minds => true,
                Tongue::Thrust => is_asked(text, piece.from) && !text.contains(&format!("\n{own} = ")),
                _ => false,
            };
            let called = text[piece.to..].starts_with('(');
            return (atom && !called).then(|| atoms(own, [old, new]))?;
        }
        let path = || {
            let rest = own.strip_prefix(old)?.strip_prefix('.')?;
            let part = rest.starts_with(char::is_uppercase);
            part.then(|| format!("{new}.{rest}"))
        };
        if tongue == Tongue::Blocks {
            let first = index > 0 && &text[all[index - 1].from..all[index - 1].to] == "slots";
            let named = own == old && first && ON_THINGS.contains(&near_of(tongue, text, all, index));
            return if named { Some(new.to_owned()) } else { path() };
        }
        if matches!(tongue, Tongue::Rules | Tongue::Minds) {
            return (own == old && !near_of(tongue, text, all, index).is_empty()).then(|| new.to_owned());
        }
        let quote = quoted(text, all, index);
        let call = thrust_play::rules::snake(quote.call);
        if call == "is_true" || ON_FACTS.contains(&call.as_str()) {
            return atoms(own, [old, new]);
        }
        let named = own == old && crate::desk::quotes::names_thing(tongue, &quote);
        if named { Some(new.to_owned()) } else { path() }
    }

    fn text(&self, sort: Sort, own: &str) -> Option<String> {
        let prefab = || {
            let known = self.prefabs.iter().find(|(old, _)| old == own)?;
            Some(known.1.clone())
        };
        let named = match (sort, self.swap) {
            (Sort::Scene, Some(Swap::Files { scenes, .. })) => scenes.get(own).cloned(),
            (Sort::Material, Some(Swap::Material(old, new)))
            | (Sort::Shader, Some(Swap::Shader(old, new))) => (old == own).then(|| new.clone()),
            (Sort::Prefab, _) => prefab(),
            _ => None,
        };
        let part = || {
            let part = self.part.as_ref()?;
            paths_in(own, part).or_else(|| facts_in(own, part))
        };
        named.or_else(|| self.swap?.asset(own)).or_else(part)
    }

    fn word(&self, tongue: Tongue, text: &str, own: &Piece) -> Option<String> {
        let part = self.part.as_ref()?;
        let (word, before, after) = (&text[own.from..own.to], &text[..own.from], &text[own.to..]);
        let leads = after
            .strip_prefix('.')
            .is_some_and(|rest| rest.starts_with(is_word));
        match tongue {
            Tongue::Thrust | Tongue::Lua | Tongue::Minds if word == part.old && leads => {
                Some(part.new.to_owned())
            }
            Tongue::Thrust | Tongue::Rules | Tongue::Minds => fact(word, after.starts_with('('), part),
            Tongue::Rust if word == part.stems[0] => {
                let inner = ["super::", "crate::"].iter().any(|own| before.ends_with(own));
                inner.then(|| part.stems[1].to_owned())
            }
            _ => None,
        }
    }

    pub fn mend(&self, tongue: Tongue, text: &str) -> Option<String> {
        let named = |part: &Part| tongue == Tongue::Lua && text.contains(&format!("local {} =", part.old));
        let own = self.part.as_ref().is_some_and(named);
        let all = pieces(tongue, text);
        let (mut out, mut done) = (String::with_capacity(text.len()), 0);
        for (index, piece) in all.iter().enumerate() {
            let next = if self.thing.is_some() {
                self.thing(tongue, text, &all, index)
            } else if piece.is_text {
                self.text(sort_of(tongue, text, &all, index), &text[piece.from..piece.to])
            } else if own {
                None
            } else {
                self.word(tongue, text, piece)
            };
            if let Some(next) = next {
                out.push_str(&text[done..piece.from]);
                out.push_str(&next);
                done = piece.to;
            }
        }
        out.push_str(&text[done..]);
        (done > 0 && out != text).then_some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn door(tongue: Tongue, text: &str) -> Option<String> {
        let part = Part {
            old: "Door",
            new: "BigGate",
            stems: ["door", "big_gate"],
            own: "speed = 1\nhome = 2",
        };
        let change = Change {
            swap: None,
            prefabs: &[],
            part: Some(part),
            thing: None,
        };
        change.mend(tongue, text)
    }

    #[test]
    fn a_new_name_of_a_script_reaches_code_paths_and_facts() {
        let text = "// Door.speed\nDoor.speed = 2\nset(\"Red Door.Door.speed\", 1)\nsay(\"{Door.speed} Door. x\")\n\
                    a = get(\"Door.Place.x\")\nif known(door_speed(me, 1)) { Door.open() }\nDoorway.x = 1\n";
        let wanted = "// Door.speed\nBigGate.speed = 2\nset(\"Red Door.BigGate.speed\", 1)\nsay(\"{BigGate.speed} Door. x\")\n\
                      a = get(\"Door.Place.x\")\nif known(big_gate_speed(me, 1)) { BigGate.open() }\nDoorway.x = 1\n";
        assert_eq!(door(Tongue::Thrust, text).unwrap(), wanted);
        assert_eq!(
            door(
                Tongue::Rules,
                "fast(D) :- door_speed(D, S), door_step(D), S > 3. % door_speed(\n"
            )
            .unwrap(),
            "fast(D) :- big_gate_speed(D, S), door_step(D), S > 3. % door_speed(\n"
        );
        assert_eq!(
            door(Tongue::Rust, "use super::door::open; let door = 1;").unwrap(),
            "use super::big_gate::open; let door = 1;"
        );
        assert_eq!(
            door(Tongue::Sharp, "me.Get(\"Door.speed\"); Door x;").unwrap(),
            "me.Get(\"BigGate.speed\"); Door x;"
        );
        let own = "local Door = part { speed = 1 }\nfunction Door:update() print('a') end\nDoor.x = 1";
        assert_eq!(door(Tongue::Lua, own), None);
    }

    #[test]
    fn a_new_name_of_a_thing_reaches_scripts_and_rules() {
        let change = Change {
            swap: None,
            prefabs: &[],
            part: None,
            thing: Some(["Red Door", "Gate"]),
        };
        let text = "when touch(\"Red Door\") { say(\"Red Door\") }\nif other = \"Red Door\" { }\n\
                    set(\"Red Door.Door.open\", true)\nif known(open(red_door, X)) { red_door = 1 }\n";
        let wanted = "when touch(\"Gate\") { say(\"Red Door\") }\nif other = \"Gate\" { }\n\
                      set(\"Gate.Door.open\", true)\nif known(open(gate, X)) { red_door = 1 }\n";
        assert_eq!(change.mend(Tongue::Thrust, text).unwrap(), wanted);
        assert_eq!(
            change
                .mend(
                    Tongue::Rules,
                    "fits(key, red_door). red_door(X) :- a(X, \"red_door\")."
                )
                .unwrap(),
            "fits(key, gate). red_door(X) :- a(X, \"red_door\")."
        );
        assert_eq!(
            change
                .mend(
                    Tongue::Lua,
                    "self:is_true(\"open(red_door)\") self:go_to('Red Door')"
                )
                .unwrap(),
            "self:is_true(\"open(gate)\") self:go_to('Gate')"
        );
    }

    #[test]
    fn scenes_prefabs_and_files_change_only_where_they_are_meant() {
        let pair = |old: &str, new: &str| (old.to_owned(), new.to_owned());
        let swap = Swap::Files {
            folder: Some(pair("sounds", "noise")),
            assets: [pair("a.png", "b.png")].into(),
            scenes: [pair("forest", "wood")].into(),
        };
        let change = Change {
            swap: Some(&swap),
            prefabs: &[pair("egg", "big egg")],
            part: None,
            thing: None,
        };
        let text = "area = \"forest\"\nload_scene(\"forest\", with: 1)\nmake( prefab: \"egg\", 1)\nsay(\"egg\")\n\
                    play_sound(\"sounds/{n}.wav\")\nset(\"Look.texture\", \"a.png\")";
        let wanted = "area = \"forest\"\nload_scene(\"wood\", with: 1)\nmake( prefab: \"big egg\", 1)\nsay(\"egg\")\n\
                      play_sound(\"noise/{n}.wav\")\nset(\"Look.texture\", \"b.png\")";
        assert_eq!(change.mend(Tongue::Thrust, text).unwrap(), wanted);
        let blocks = "{\"is\": \"make\", \"slots\": [\"egg\"]}, {\"is\": \"say\", \"slots\": [\"egg\"]}";
        assert_eq!(
            change.mend(Tongue::Blocks, blocks).unwrap(),
            blocks.replacen("egg", "big egg", 1)
        );
        assert_eq!(at(Tongue::Thrust, text, 32), Some((Sort::Scene, "forest")));
    }
}

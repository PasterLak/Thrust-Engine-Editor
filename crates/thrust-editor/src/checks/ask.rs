use super::facts::{Book, Defaults, Said, Scene};
use super::files::Files;
use super::{Story, Texts, defaults_of, state_of};
use crate::document::State;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;
use thrust_core::{Error, Result};
use thrust_play::rules::{placed, words_of};
use thrust_rules::Value;

const ASKED: &str = "asked_by_hand";
const ANSWERS: usize = 50;
const REASONS: usize = 3;
const SAMPLES: usize = 3;
const ROWS: usize = 80;
const WIDEST: usize = 160;
const COLUMNS: usize = 8;

pub struct Project {
    texts: [Texts; 2],
    files: Files,
    defaults: Defaults,
    scenes: Vec<(String, State)>,
}

struct Known {
    facts: BTreeMap<String, Vec<Vec<String>>>,
    rules: BTreeMap<String, (String, String)>,
    words: BTreeSet<String>,
}

fn written(word: &str) -> String {
    let number = word.parse::<i64>().is_ok();
    let mut letters = word.chars();
    let small = letters.next().is_some_and(char::is_lowercase);
    if number || (small && letters.all(|letter| letter.is_alphanumeric() || letter == '_')) {
        word.to_owned()
    } else {
        format!("'{word}'")
    }
}

fn fact(name: &str, row: &[String]) -> String {
    let words: Vec<_> = row.iter().map(|word| written(word)).collect();
    format!("{name}({})", words.join(", "))
}

struct Token {
    text: String,
    called: bool,
    quoted: bool,
}

fn tokens(question: &str) -> Vec<Token> {
    let mut found = Vec::new();
    let mut rest = question;
    while let Some(letter) = rest.chars().next() {
        if letter == '\'' {
            let inside = &rest[1..];
            let end = inside.find('\'').unwrap_or(inside.len());
            found.push(Token {
                text: inside[..end].to_owned(),
                called: false,
                quoted: true,
            });
            rest = inside.get(end + 1..).unwrap_or_default();
        } else if letter.is_alphabetic() || letter == '_' {
            let own = |letter: char| letter.is_alphanumeric() || letter == '_';
            let end = rest.find(|letter| !own(letter)).unwrap_or(rest.len());
            let called = rest[end..].trim_start().starts_with('(');
            found.push(Token {
                text: rest[..end].to_owned(),
                called,
                quoted: false,
            });
            rest = &rest[end..];
        } else {
            rest = &rest[letter.len_utf8()..];
        }
    }
    found
}

fn variables(question: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for token in tokens(question) {
        let own = !token.quoted && token.text.starts_with(char::is_uppercase);
        if own && !found.contains(&token.text) {
            found.push(token.text);
        }
    }
    found.truncate(COLUMNS);
    found
}

fn closest<'a>(word: &str, all: impl Iterator<Item = &'a String>) -> Vec<String> {
    let same = |other: &str| {
        let pairs = word.chars().zip(other.chars());
        pairs.take_while(|(one, two)| one == two).count()
    };
    let near = |other: &String| {
        let inside = other.contains(word) || (other.len() > 3 && word.contains(other.as_str()));
        let far = word.len().abs_diff(other.len());
        (inside || same(other) >= 4).then(|| (usize::MAX - same(other), far, other.clone()))
    };
    let found: BTreeSet<_> = all.filter_map(near).collect();
    found.into_iter().take(5).map(|(_, _, other)| other).collect()
}

impl Known {
    fn doubts(&self, question: &str) -> Vec<String> {
        let mut found = Vec::new();
        for token in tokens(question) {
            let word = &token.text;
            let small = token.quoted || word.starts_with(char::is_lowercase);
            if !small || word == "not" {
                continue;
            }
            let (known, near) = if token.called {
                let known = self.facts.contains_key(word) || self.rules.contains_key(word);
                (known, closest(word, self.facts.keys().chain(self.rules.keys())))
            } else {
                (self.words.contains(word), closest(word, self.words.iter()))
            };
            if !known {
                let kind = if token.called {
                    "fact or rule"
                } else {
                    "thing or word"
                };
                let mut line = format!("no {kind} is called {}", written(word));
                if !near.is_empty() {
                    line = format!("{line}, but there is {}", near.join(", "));
                }
                found.push(line);
            }
        }
        found
    }
}

impl Project {
    pub fn read(root: &Path, scene: Option<&str>) -> Result<Self> {
        if !root.join("thrust.json").is_file() && !root.join("scenes").is_dir() {
            let text = format!("{} is no project", root.display());
            return Err(Error::new("editor.project", text));
        }
        let files = Files::read(root);
        let fits = |name: &&String| scene.is_none_or(|scene| scene == name.as_str());
        let names: Vec<_> = files.scenes.iter().filter(fits).cloned().collect();
        let read = |name: String| Some((name.clone(), state_of(root, &name)?));
        let scenes: Vec<_> = names.into_iter().filter_map(read).collect();
        if scenes.is_empty() {
            let text = format!("no such scene, there are: {}", files.scenes.join(", "));
            return Err(Error::new("editor.scene", text));
        }
        Ok(Self {
            texts: [Texts::read(root, true), Texts::read(root, false)],
            defaults: defaults_of(root, None),
            files,
            scenes,
        })
    }

    fn known(&self, name: &str, state: &State) -> Result<Known> {
        let mut book = Book::all()?;
        let scene = scene(name, state);
        book.take_files(&self.files)?;
        book.take_scene(&scene, &self.defaults, &self.files)?;
        let mut known = Known {
            facts: BTreeMap::new(),
            rules: BTreeMap::new(),
            words: BTreeSet::new(),
        };
        for Said { name, row } in book.said.into_iter().flatten() {
            known.words.extend(row.iter().cloned());
            let rows = known.facts.entry(name).or_default();
            if !rows.contains(&row) {
                rows.push(row);
            }
        }
        for (file, text) in &self.texts[0].files {
            known
                .words
                .extend(words_of(text).map(|(word, _)| word.to_owned()));
            for (index, line) in text.lines().enumerate() {
                let head = line.split(":-").next().unwrap_or_default();
                let head = head.trim_end().trim_end_matches('.');
                let name = head.split('(').next().unwrap_or_default();
                let own = name.starts_with(char::is_lowercase)
                    && name
                        .chars()
                        .all(|letter| letter.is_alphanumeric() || letter == '_');
                if own {
                    let file = if file.is_empty() { "built in" } else { file };
                    let place = format!("{file}:{}", index + 1);
                    let entry = known.rules.entry(name.to_owned());
                    entry.or_insert_with(|| (head.to_owned(), place));
                }
            }
        }
        Ok(known)
    }

    pub fn ask(&self, question: &str) -> Result<String> {
        let question = question.trim().trim_end_matches('.').trim();
        if question.is_empty() || question.contains(":-") {
            let text = "a question is what stands behind :- in a rule, like gate(X), not can_reach(X)";
            return Err(Error::new("rules.question", text));
        }
        let mut out = String::new();
        for (name, state) in &self.scenes {
            if self.scenes.len() > 1 {
                let _ = writeln!(out, "scene {name}");
            }
            self.ask_in(&scene(name, state), question, &mut out)?;
            for doubt in self.known(name, state)?.doubts(question) {
                let _ = writeln!(out, "note: {doubt}");
            }
        }
        Ok(out)
    }

    fn ask_in(&self, scene: &Scene, question: &str, out: &mut String) -> Result<()> {
        let names = variables(question);
        let row = if names.is_empty() {
            "yes".to_owned()
        } else {
            names.join(", ")
        };
        let rule = format!("{ASKED}({row}) :- {question}.");
        let solved = |texts: &Texts| -> Result<Book> {
            let mut book = Book::new(&format!("{}\n{rule}", texts.whole()))?;
            book.take_files(&self.files)?;
            book.take_scene(scene, &self.defaults, &self.files)?;
            book.rules.solve()?;
            Ok(book)
        };
        let [all, own] = &self.texts;
        let (mut book, texts) = match solved(all) {
            Ok(book) => (book, all),
            Err(error) => match solved(own) {
                Ok(book) => {
                    let _ = writeln!(out, "note: the folder rules is left out, {}", said(all, &error));
                    (book, own)
                }
                Err(error) => return Err(Error::new("rules.question", said(own, &error))),
            },
        };
        let relation = book.rules.relation(ASKED, names.len().max(1))?;
        let rows: Vec<_> = book.rules.rows(relation).map(<[_]>::to_vec).collect();
        if rows.is_empty() {
            let _ = writeln!(out, "no");
            let wanted = vec![None; names.len().max(1)];
            let reason = book.rules.explain_missing(relation, &wanted);
            let mut story = Story::default();
            story.tell_all(
                &reason.map(|reason| reason.because).unwrap_or_default(),
                texts,
                1,
                0,
            );
            for line in story.lines {
                let _ = writeln!(out, "{line}");
            }
            return Ok(());
        }
        if !names.is_empty() {
            let _ = writeln!(out, "{} answers", rows.len());
        }
        for (index, row) in rows.iter().take(ANSWERS).enumerate() {
            let value = |value: &Value| match value {
                Value::Number(number) => number.to_string(),
                value => written(book.rules.text_of(*value).unwrap_or_default()),
            };
            let pairs = names.iter().zip(row);
            let pairs: Vec<_> = pairs
                .map(|(name, own)| format!("{name} = {}", value(own)))
                .collect();
            let line = if pairs.is_empty() {
                "yes".to_owned()
            } else {
                pairs.join(", ")
            };
            let _ = writeln!(out, "{line}");
            if index < REASONS
                && let Some(reason) = book.rules.explain_whole(relation, row)
            {
                let mut story = Story::default();
                story.tell_all(&reason.because, texts, 1, 0);
                for line in story.lines {
                    let _ = writeln!(out, "{line}");
                }
            }
        }
        if rows.len() > ANSWERS {
            let _ = writeln!(out, "and {} more", rows.len() - ANSWERS);
        }
        Ok(())
    }

    pub fn facts(&self, wanted: Option<&str>) -> Result<String> {
        let mut out = String::new();
        for (name, state) in &self.scenes {
            if self.scenes.len() > 1 {
                let _ = writeln!(out, "scene {name}");
            }
            let known = self.known(name, state)?;
            match wanted {
                None => vocabulary(&known, &mut out),
                Some(wanted) => about(&known, wanted, &mut out),
            }
        }
        Ok(out)
    }
}

fn scene<'a>(name: &'a str, state: &'a State) -> Scene<'a> {
    Scene {
        name,
        things: &state.things,
        world: &state.world,
    }
}

fn said(texts: &Texts, error: &Error) -> String {
    let (line, text) = placed(error);
    match texts.place(line as usize) {
        ("", _) => format!("in the question: {text}"),
        (file, line) => format!("{file}:{line}: {text}"),
    }
}

fn vocabulary(known: &Known, out: &mut String) {
    let _ = writeln!(
        out,
        "facts of the project, with their count and examples; instead of (x, yes) a rule may say (x)"
    );
    for (name, rows) in &known.facts {
        let some: Vec<_> = rows.iter().take(SAMPLES).map(|row| fact(name, row)).collect();
        let some: String = some.join("  ").chars().take(WIDEST).collect();
        let _ = writeln!(out, "  {:4}  {some}", rows.len());
    }
    let _ = writeln!(out, "what follows from rules");
    for (head, place) in known.rules.values() {
        let _ = writeln!(out, "  {head}   {place}");
    }
}

fn about(known: &Known, wanted: &str, out: &mut String) {
    let word = thrust_play::rules::plain(wanted);
    let is = |own: &String| own == wanted || *own == word;
    let mut count = 0;
    for (name, rows) in &known.facts {
        for row in rows.iter().filter(|row| name == wanted || row.iter().any(is)) {
            count += 1;
            if count <= ROWS {
                let _ = writeln!(out, "{}", fact(name, row));
            }
        }
    }
    if count > ROWS {
        let _ = writeln!(out, "and {} more", count - ROWS);
    }
    if let Some((head, place)) = known.rules.get(wanted) {
        let _ = writeln!(out, "{head} follows from rules, see {place}");
    } else if count == 0 {
        let _ = writeln!(out, "nothing is known about {wanted}");
        let near = closest(&word, known.words.iter().chain(known.facts.keys()));
        if !near.is_empty() {
            let _ = writeln!(out, "there is {}", near.join(", "));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_and_words_of_a_question_are_told_apart() {
        let question = "uses(Who, 'assets/A b.png'), not near(Who, _), Who != red_door";
        assert_eq!(variables(question), ["Who"]);
        let words = tokens(question)
            .into_iter()
            .map(|token| (token.text, token.called));
        let words: Vec<_> = words.collect();
        assert!(words.contains(&("uses".into(), true)) && words.contains(&("red_door".into(), false)));
        assert!(words.contains(&("assets/A b.png".into(), false)));
        assert_eq!(
            [written("a_b"), written("7"), written("#7")],
            ["a_b", "7", "'#7'"]
        );
    }
}

use crate::resource;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use thrust_core::{Error, Result};
use thrust_reflect::Reflect;

pub use thrust_text::forms;

pub const FOLDER: &str = "languages";
const END: &str = "txt";
const KEPT: usize = 512;

#[derive(Clone, PartialEq, Debug)]
pub struct Language {
    pub now: String,
    pub own: String,
    pub offers: Vec<String>,
}
resource!(Language {
    now: String::new(),
    own: "en".into(),
    offers: Vec::new(),
});

#[derive(Default, Debug)]
pub struct Phrasebook {
    pub language: String,
    pub asked: Option<String>,
    phrases: HashMap<String, Vec<String>>,
    patterns: Vec<(Vec<String>, Vec<String>, String)>,
    met: Mutex<HashMap<String, Option<String>>>,
}
impl thrust_ecs::Resource for Phrasebook {}

impl Reflect for Phrasebook {
    fn kind() -> String {
        "{}".into()
    }

    fn show(&self) -> Value {
        Value::Object(serde_json::Map::new())
    }

    fn parse(_: &Value) -> Result<Self> {
        Ok(Self::default())
    }

    fn encode(&self, _: &mut Vec<u8>) {}

    fn decode(_: &mut &[u8]) -> Result<Self> {
        Ok(Self::default())
    }

    fn adapt(_: Option<&Value>) -> Result<Self> {
        Ok(Self::default())
    }
}

fn pattern(key: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (mut plain, mut names) = (Vec::new(), Vec::new());
    let mut rest = key;
    while let Some((before, after)) = rest.split_once('{') {
        let (name, after) = after.split_once('}')?;
        plain.push(before.to_owned());
        names.push(name.to_owned());
        rest = after;
    }
    plain.push(rest.to_owned());
    if names.is_empty() {
        return None;
    }
    let letters = plain.iter().flat_map(|part| part.chars());
    let known = letters.filter(|letter| letter.is_alphabetic()).count();
    let apart = plain[1..plain.len() - 1].iter().all(|part| !part.is_empty());
    (known > 1 && apart).then_some((plain, names))
}

fn matched<'a>(plain: &[String], words: &'a str) -> Option<Vec<&'a str>> {
    let mut rest = words.strip_prefix(plain[0].as_str())?;
    let mut found = Vec::new();
    for (place, part) in plain.iter().enumerate().skip(1) {
        let (value, after) = if place + 1 == plain.len() {
            (rest.strip_suffix(part.as_str())?, "")
        } else {
            rest.split_once(part.as_str())?
        };
        if value.is_empty() || value.contains('\n') {
            return None;
        }
        found.push(value);
        rest = after;
    }
    Some(found)
}

fn unfolded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut letters = text.trim().chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('n') => out.push('\n'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            },
            letter => out.push(letter),
        }
    }
    out
}

pub fn folded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (place, letter) in text.chars().enumerate() {
        match letter {
            '\n' => out.push_str("\\n"),
            '\\' | '=' | '|' => out.extend(['\\', letter]),
            '#' if place == 0 => out.push_str("\\#"),
            letter => out.push(letter),
        }
    }
    out
}

fn parts(text: &str, mark: char) -> Vec<&str> {
    let (mut found, mut start, mut escaped) = (Vec::new(), 0, false);
    for (place, letter) in text.char_indices() {
        if letter == mark && !escaped {
            found.push(&text[start..place]);
            start = place + letter.len_utf8();
        }
        escaped = letter == '\\' && !escaped;
    }
    found.push(&text[start..]);
    found
}

pub fn lines(text: &str) -> impl Iterator<Item = (usize, String, &str)> {
    let text = text.trim_start_matches('\u{feff}').lines().enumerate();
    let text = text.filter(|(_, line)| !line.trim().is_empty() && !line.trim_start().starts_with('#'));
    text.map(|(index, line)| {
        let key = parts(line, '=')[0];
        let rest = line.get(key.len() + 1..).unwrap_or_default();
        (index + 1, unfolded(key), rest.trim())
    })
}

impl Phrasebook {
    pub fn read(language: &str, text: &str) -> (Self, Vec<String>) {
        let wanted = thrust_text::forms(language);
        let (mut phrases, mut problems) = (HashMap::new(), Vec::new());
        for (line, key, words) in lines(text) {
            if words.is_empty() {
                continue;
            }
            let forms: Vec<_> = parts(words, '|').into_iter().map(unfolded).collect();
            if forms.len() > 1 && forms.len() != wanted.len() {
                problems.push(format!(
                    "line {line}: {language} needs {} forms: {wanted:?}",
                    wanted.len()
                ));
                continue;
            }
            phrases.insert(key, forms);
        }
        let patterns = phrases.keys().filter_map(|key: &String| {
            let (plain, names) = pattern(key)?;
            Some((plain, names, key.clone()))
        });
        let mut patterns: Vec<_> = patterns.collect();
        patterns.sort_by_key(|(plain, _, key)| {
            let long: usize = plain.iter().map(String::len).sum();
            (std::cmp::Reverse(long), key.clone())
        });
        let language = language.to_owned();
        (
            Self {
                language,
                asked: None,
                patterns,
                met: Mutex::default(),
                phrases,
            },
            problems,
        )
    }

    pub fn is_empty(&self) -> bool {
        self.phrases.is_empty()
    }

    pub fn of<'a>(&'a self, words: &'a str, count: impl Fn(&str) -> Option<f64>) -> Cow<'a, str> {
        if self.phrases.contains_key(words) {
            return Cow::Borrowed(self.exact(words, count));
        }
        if self.patterns.is_empty() || words.is_empty() {
            return Cow::Borrowed(words);
        }
        let mut met = self.met.lock().unwrap_or_else(PoisonError::into_inner);
        if !met.contains_key(words) {
            if met.len() >= KEPT {
                met.clear();
            }
            met.insert(words.to_owned(), self.like(words));
        }
        let found = met.get(words).cloned().flatten();
        found.map_or(Cow::Borrowed(words), Cow::Owned)
    }

    fn like(&self, words: &str) -> Option<String> {
        self.patterns.iter().find_map(|(plain, names, key)| {
            let values = matched(plain, words)?;
            let value = |name: &str| {
                let place = names.iter().position(|own| own == name)?;
                values.get(place).copied()
            };
            let found = self.exact(key, |name| value(name)?.trim().parse().ok());
            let mut out = String::with_capacity(found.len());
            let mut rest = found;
            while let Some((before, (name, after))) = rest
                .split_once('{')
                .and_then(|(before, after)| Some((before, after.split_once('}')?)))
            {
                out.push_str(before);
                out.push_str(value(name).unwrap_or_default());
                rest = after;
            }
            out.push_str(rest);
            Some(out)
        })
    }

    fn exact<'a>(&'a self, words: &'a str, count: impl Fn(&str) -> Option<f64>) -> &'a str {
        let Some(forms) = self.phrases.get(words) else {
            return words;
        };
        let mut numbers = crate::ui::asked(words).filter_map(count);
        let place = match numbers.next() {
            Some(number) if forms.len() > 1 && number.fract() == 0.0 => {
                thrust_text::form(&self.language, number.abs() as u64)
            }
            _ => forms.len() - 1,
        };
        forms.get(place).map_or(words, String::as_str)
    }
}

pub fn offers(assets: &Path) -> Vec<String> {
    let files = std::fs::read_dir(assets.join(FOLDER))
        .into_iter()
        .flatten()
        .flatten();
    let files = files
        .map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|end| end == END));
    let mut names: Vec<_> = files
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    names.sort();
    names
}

pub fn file(assets: &Path, language: &str) -> PathBuf {
    assets.join(FOLDER).join(format!("{language}.{END}"))
}

pub fn choose<'a>(wanted: &[String], offered: &[&'a str]) -> Option<&'a str> {
    thrust_text::Phrases::choose(wanted, offered)
}

pub fn open(assets: &Path, language: &str) -> Result<(Phrasebook, Vec<String>)> {
    let path = file(assets, language);
    let text = std::fs::read_to_string(&path).map_err(Error::wrap("game.language", path.display()))?;
    Ok(Phrasebook::read(language, &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUSSIAN: &str = "# меню\nStart game = Начать игру\n{coins} coins = {coins} монета | {coins} монеты | {coins} монет\na \\= b = а \\= б\nOne\\nTwo = Раз\\nДва\nEmpty =\nBad {n} = x | y";

    #[test]
    fn texts_are_found_by_their_own_words() {
        let (book, problems) = Phrasebook::read("ru", RUSSIAN);
        let plain = |words| book.of(words, |_| None);
        assert_eq!(plain("Start game"), "Начать игру");
        assert_eq!(plain("a = b"), "а = б");
        assert_eq!(plain("One\nTwo"), "Раз\nДва");
        assert_eq!(plain("Empty"), "Empty");
        assert_eq!(plain("Unknown"), "Unknown");
        assert!(
            problems.len() == 1 && problems[0].starts_with("line 7"),
            "{problems:?}"
        );
    }

    #[test]
    fn numbers_choose_the_form() {
        let (book, _) = Phrasebook::read("ru", RUSSIAN);
        let say = |count: f64| book.of("{coins} coins", |name| (name == "coins").then_some(count));
        assert_eq!(
            [1.0, 3.0, 11.0, 1.5].map(say),
            [
                "{coins} монета",
                "{coins} монеты",
                "{coins} монет",
                "{coins} монет"
            ]
        );
    }

    #[test]
    fn texts_with_values_put_in_already_are_known_too() {
        let text = "{n} coins = {n} монета | {n} монеты | {n} монет\nHello, {who}! You have {n} coins = Привет, {who}! Монет: {n}";
        let (book, problems) = Phrasebook::read("ru", text);
        assert_eq!(problems, Vec::<String>::new());
        let say = |words| book.of(words, |_| None).into_owned();
        assert_eq!(say("3 coins"), "3 монеты");
        assert_eq!(say("Hello, Ada! You have 7 coins"), "Привет, Ada! Монет: 7");
        assert_eq!(say("3 coins"), "3 монеты");
        assert_eq!(say("no money"), "no money");
    }

    #[test]
    fn a_written_key_is_read_again() {
        for text in ["a = b | c", "# one\ntwo", "back\\slash"] {
            let line = format!("{} = x", folded(text));
            let (_, key, words) = lines(&line).next().unwrap();
            assert_eq!((key.as_str(), words), (text, "x"));
        }
    }
}

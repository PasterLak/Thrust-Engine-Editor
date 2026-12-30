use crate::tongue::Tongue;
use serde_json::Value;
use std::collections::HashSet;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use thrust_core::Result;
use thrust_play::language::{file, folded, lines};
use thrust_play::places::Places;

const FIELDS: [(&str, &str); 3] = [("Text", "words"), ("Tip", "words"), ("Speech", "text")];
const SAYING: [&str; 9] = [
    "tell", "say", "ask", "talk", "choose", "words", "Tell", "Say", "Ask",
];
const BLOCKS: [&str; 4] = ["tell", "say", "ask", "think"];

struct Texts {
    known: HashSet<String>,
    found: Vec<String>,
}

pub type Told = (String, Result<Report>);

pub struct Report {
    pub fresh: usize,
    pub all: usize,
}

impl Texts {
    fn add(&mut self, text: &str) {
        let mut rest = text;
        let mut letters = 0;
        while let Some((before, after)) = rest.split_once('{') {
            letters += before.chars().filter(|letter| letter.is_alphabetic()).count();
            rest = after.split_once('}').map_or("", |(_, after)| after);
        }
        letters += rest.chars().filter(|letter| letter.is_alphabetic()).count();
        if letters > 0 && self.known.insert(text.to_owned()) {
            self.found.push(text.to_owned());
        }
    }

    fn scene(&mut self, value: &Value) {
        for thing in value
            .get("things")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let parts = thing.get("parts");
            let part = |name: &str| parts.and_then(|parts| parts.get(name));
            let types = part("Field").is_some();
            for (name, field) in FIELDS {
                let text = part(name).and_then(|part| part.get(field)?.as_str());
                if let Some(text) = text.filter(|_| !(types && name == "Text")) {
                    self.add(text);
                }
            }
            let options = part("Choice").and_then(|part| part.get("options"));
            match options {
                Some(Value::String(all)) => all.split([';', '\n']).for_each(|one| self.add(one.trim())),
                Some(Value::Array(all)) => all.iter().filter_map(Value::as_str).for_each(|one| self.add(one)),
                _ => {}
            }
        }
    }

    fn blocks(&mut self, value: &Value) {
        match value {
            Value::Object(own) => {
                let is = own.get("is").and_then(Value::as_str).unwrap_or_default();
                if BLOCKS.iter().any(|name| is.starts_with(name)) {
                    let slots = own.get("slots").and_then(Value::as_array);
                    let plain = slots.into_iter().flatten().filter_map(Value::as_str);
                    plain.for_each(|text| self.add(text));
                }
                own.values().for_each(|inner| self.blocks(inner));
            }
            Value::Array(all) => all.iter().for_each(|inner| self.blocks(inner)),
            _ => {}
        }
    }

    fn code(&mut self, text: &str) {
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with("//") || line.starts_with("--") {
                continue;
            }
            let quotes = quoted(line);
            let words = line
                .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
                .any(|word| SAYING.contains(&word));
            if words || line.starts_with('"') {
                quotes.iter().for_each(|text| self.add(text));
            }
        }
    }
}

fn quoted(line: &str) -> Vec<String> {
    let (mut found, mut now) = (Vec::new(), None::<String>);
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match (&mut now, letter) {
            (None, '"') => now = Some(String::new()),
            (Some(_), '"') => found.extend(now.take()),
            (Some(text), '\\') => match letters.next() {
                Some('n') => text.push('\n'),
                Some(other) => text.push(other),
                None => {}
            },
            (Some(text), letter) => text.push(letter),
            (None, _) => {}
        }
    }
    found
}

fn gather(root: &Path, open: &[(PathBuf, String)]) -> Vec<String> {
    let mut texts = Texts {
        known: HashSet::new(),
        found: Vec::new(),
    };
    let census = Places::of(root).census();
    let read = |path: &Path| match open.iter().find(|(own, _)| own == path) {
        Some((_, text)) => text.clone(),
        None => std::fs::read_to_string(path).unwrap_or_default(),
    };
    for kind in ["scenes", "prefabs"] {
        for own in census.of(kind) {
            texts.scene(&serde_json::from_str(&read(&own.path)).unwrap_or_default());
        }
    }
    for own in census.of("scripts") {
        match Tongue::of(&own.path) {
            Tongue::Blocks => texts.blocks(&serde_json::from_str(&read(&own.path)).unwrap_or_default()),
            _ => texts.code(&read(&own.path)),
        }
    }
    texts.found
}

pub fn is_language(name: &str) -> bool {
    let mut parts = name.split('-');
    let first = parts.next().unwrap_or_default();
    let plain = |part: &str| part.chars().all(|letter| letter.is_ascii_alphanumeric());
    (2..=3).contains(&first.len())
        && first.chars().all(|letter| letter.is_ascii_lowercase())
        && parts.all(|part| (2..=4).contains(&part.len()) && plain(part))
}

pub fn collect(root: &Path, language: &str, open: &[(PathBuf, String)]) -> Result<Report> {
    let texts = gather(root, open);
    let path = file(&Places::of(root).home("assets"), language);
    let mut old = std::fs::read_to_string(&path).unwrap_or_default();
    let known: HashSet<String> = lines(&old).map(|(_, key, _)| key).collect();
    let fresh: Vec<_> = texts.iter().filter(|text| !known.contains(*text)).collect();
    let report = Report {
        fresh: fresh.len(),
        all: texts.len(),
    };
    if fresh.is_empty() && path.is_file() {
        return Ok(report);
    }
    if old.is_empty() {
        let forms = thrust_play::language::forms(language);
        let _ = writeln!(old, "# {language}: text of the game = its translation");
        if forms.len() > 1 {
            let names: Vec<_> = forms
                .iter()
                .map(|form| format!("{form:?}").to_lowercase())
                .collect();
            let _ = writeln!(
                old,
                "# forms for numbers: {{n}} coins = {}",
                names
                    .iter()
                    .map(|name| format!("{{n}} ({name})"))
                    .collect::<Vec<_>>()
                    .join(" | ")
            );
        }
        old.push('\n');
    } else if !old.ends_with('\n') {
        old.push('\n');
    }
    for text in fresh {
        let _ = writeln!(old, "{} =", folded(text));
    }
    crate::home::write(&path, old.as_bytes())?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_gathered_and_translations_stay() {
        let root = std::env::temp_dir().join(format!("thrust-phrases-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for folder in ["scenes", "scripts", "assets/languages"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
        write("thrust.json", "{}");
        write(
            "scenes/main.scene.json",
            r#"{"things":[{"id":1,"parts":{"Text":{"words":"{coins} coins"}}},{"id":2,"parts":{"Text":{"words":"{coins}"}}},{"id":3,"parts":{"Text":{"words":"Ada"},"Field":{}}}]}"#,
        );
        write(
            "scripts/guard.thrust",
            "when start {\n    x = thing(\"Door\")\n    tell(\"Stop = halt!\")\n    talk {\n        \"Yes.\" { }\n    }\n}\n",
        );
        write(
            "scripts/a.blocks",
            r#"{"stacks":[{"blocks":[{"is":"tell","slots":["Hello!"]},{"is":"log","slots":["no"]}]}]}"#,
        );
        write(
            "assets/languages/de.txt",
            "{coins} coins = {coins} Münzen\nOld = Alt",
        );
        let report = collect(&root, "de", &[]).unwrap();
        assert_eq!((report.fresh, report.all), (3, 4));
        let text = std::fs::read_to_string(root.join("assets/languages/de.txt")).unwrap();
        assert!(
            text.starts_with("{coins} coins = {coins} Münzen\nOld = Alt\n"),
            "{text}"
        );
        for line in ["Hello! =", "Stop \\= halt! =", "Yes. ="] {
            assert!(text.lines().any(|own| own == line), "{line} in {text}");
        }
        assert_eq!(collect(&root, "de", &[]).unwrap().fresh, 0);
        let scene = r#"{"things":[{"id":1,"parts":{"Text":{"words":"Not saved yet"}}}]}"#;
        let open = [(root.join("scenes/main.scene.json"), scene.to_owned())];
        let report = collect(&root, "ru", &open).unwrap();
        assert_eq!((report.fresh, report.all), (4, 4));
        let text = std::fs::read_to_string(root.join("assets/languages/ru.txt")).unwrap();
        assert!(text.contains("Not saved yet ="));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn languages_have_short_names() {
        assert!(["de", "pt-BR", "zh-Hant"].into_iter().all(is_language));
        assert!(
            ["", "German", "d", "../x", "de/x"]
                .into_iter()
                .all(|name| !is_language(name))
        );
    }
}

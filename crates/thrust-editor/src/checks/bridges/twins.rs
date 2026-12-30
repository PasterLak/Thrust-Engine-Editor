use super::owners::remark;
use super::{Bridges, Files, Spot};
use std::collections::BTreeMap;

type Columns = BTreeMap<(String, usize), Vec<(String, Spot)>>;

fn is_label(word: &str) -> bool {
    word.starts_with(char::is_lowercase) && word.chars().all(super::is_word)
}

fn fact(line: &str) -> Option<(&str, Vec<&str>)> {
    let line = line.split('%').next()?.trim().strip_suffix('.')?;
    let (name, rest) = line.split_once('(')?;
    let inside = rest.strip_suffix(')')?;
    let plain = is_label(name) && !inside.contains(['(', ')', '\'']);
    plain.then(|| (name, inside.split(',').map(str::trim).collect()))
}

fn columns(files: &Files) -> Columns {
    let mut found = Columns::new();
    for (file, text) in files {
        for (line, text) in (1..).zip(text.lines()) {
            let Some((name, words)) = fact(text) else {
                continue;
            };
            for (place, word) in words.into_iter().enumerate().filter(|(_, word)| is_label(word)) {
                let spot = Spot {
                    file: file.clone(),
                    line,
                    text: text.trim().to_owned(),
                };
                let column = found.entry((name.to_owned(), place)).or_default();
                column.push((word.to_owned(), spot));
            }
        }
    }
    found
}

impl Bridges {
    pub(super) fn twins(&mut self, rules: &Files) {
        for column in columns(rules).into_values() {
            let title = |word: &String| self.scenes.titles.get(word);
            let things = column.iter().filter(|(word, _)| title(word).is_some()).count();
            let labels = things * 2 <= column.len();
            let mut told: Vec<&String> = Vec::new();
            let mut found = Vec::new();
            for (word, spot) in &column {
                let Some((name, folder)) = title(word) else {
                    continue;
                };
                if name != word && (labels || *folder) && !told.contains(&word) {
                    told.push(word);
                    found.push(remark(spot, "check.word.thing", format!("{word} = \"{name}\"")));
                }
            }
            self.remarks.extend(found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fact;

    #[test]
    fn only_a_plain_fact_is_read() {
        let found = fact("unlocks(stick, forest). % opens").unwrap();
        assert_eq!(found, ("unlocks", vec!["stick", "forest"]));
        for line in ["a(X) :- b(X, forest).", "never a(X).", "% a(b).", "a('Big, b')."] {
            assert!(fact(line).is_none(), "{line}");
        }
    }
}

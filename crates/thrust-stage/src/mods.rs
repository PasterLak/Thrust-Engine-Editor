use std::path::{Path, PathBuf};
use thrust_play::rules::Wrong;

const FOLDER: &str = "mods";
const REPORT: &str = "log.txt";
const DEEPEST: usize = 6;
const MOST: usize = 256;
const LARGEST: u64 = 1 << 20;

type File = (String, String);
type Check = fn(&[&str]) -> Option<Wrong>;

fn listed(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all: Vec<_> = entries.map(|entry| entry.path()).collect();
    all.sort();
    all
}

fn gather(folder: &Path, end: &str, deep: usize, found: &mut Vec<PathBuf>) {
    for path in listed(folder) {
        if path.is_dir() {
            if deep < DEEPEST {
                gather(&path, end, deep + 1, found);
            }
        } else if found.len() < MOST
            && path.extension().is_some_and(|own| own == end)
            && path.metadata().is_ok_and(|about| about.len() <= LARGEST)
        {
            found.push(path);
        }
    }
}

fn name(path: &Path, from: &Path) -> String {
    let short = path.strip_prefix(from).unwrap_or(path);
    short.to_string_lossy().replace('\\', "/")
}

fn sources(root: &Path, end: &str) -> Vec<(PathBuf, PathBuf)> {
    let mut all = Vec::new();
    for own in listed(root) {
        let mut found = Vec::new();
        let from = if own.is_dir() {
            gather(&own, end, 0, &mut found);
            own
        } else {
            found.extend(own.extension().is_some_and(|own| own == end).then(|| own.clone()));
            root.to_owned()
        };
        all.extend(found.into_iter().map(|path| (from.clone(), path)));
    }
    all
}

fn add(files: &mut Vec<File>, root: &Path, end: &str, check: Check) -> (Vec<String>, Vec<String>) {
    let (mut told, mut wrong) = (Vec::new(), Vec::new());
    for (from, path) in sources(root, end) {
        let (own, shown) = (name(&path, &from), format!("{FOLDER}/{}", name(&path, root)));
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text.trim_start_matches('\u{feff}').to_owned(),
            Err(error) => {
                wrong.push(format!("{shown}: {error}"));
                continue;
            }
        };
        let old = files.iter().position(|(known, _)| *known == own);
        let mut new = files.clone();
        let place = old.unwrap_or(new.len());
        if old.is_some() {
            new[place].1 = text;
        } else {
            new.push((shown.clone(), text));
        }
        let texts: Vec<_> = new.iter().map(|(_, text)| text.as_str()).collect();
        match check(&texts) {
            Some(mistake) => {
                let own = new.get(mistake.file).filter(|_| mistake.file != place);
                let file = own.map_or(shown.as_str(), |(name, _)| name.as_str());
                wrong.push(format!(
                    "{shown} is left out: {file}:{}: {}",
                    mistake.line, mistake.text
                ));
            }
            None => {
                let does = if old.is_some() { "replaces" } else { "adds to" };
                let what = if old.is_some() { own.as_str() } else { "the game" };
                told.push(format!("{shown} {does} {what}"));
                *files = new;
            }
        }
    }
    (told, wrong)
}

fn are_wanted(root: &Path) -> bool {
    let settings = std::fs::read(root.join("thrust.json")).unwrap_or_default();
    let settings: serde_json::Value = serde_json::from_slice(&settings).unwrap_or_default();
    settings.get(FOLDER).and_then(serde_json::Value::as_bool) != Some(false)
}

pub fn take(data: &Path, kinds: [(&mut Vec<File>, &str, Check); 2]) -> Vec<String> {
    let root = data.with_file_name(FOLDER);
    if !root.is_dir() || !are_wanted(data) {
        return Vec::new();
    }
    let (mut report, mut troubles) = (Vec::new(), Vec::new());
    for (files, end, check) in kinds {
        let (told, wrong) = add(files, &root, end, check);
        report.extend(told);
        report.extend(wrong.iter().cloned());
        troubles.extend(wrong);
    }
    let _ = std::fs::write(root.join(REPORT), report.join("\n") + "\n");
    troubles
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use thrust_play::{minds, rules};

    #[test]
    fn a_mod_adds_replaces_and_never_breaks_the_game() {
        let own = std::env::temp_dir().join(format!("thrust-mods-{}", std::process::id()));
        let write = |name: &str, text: &str| {
            let path = own.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("data/thrust.json", "{}");
        write("mods/one.rules", "gives(stone, hat).");
        write("mods/big/rules/recipes.rules", "gives(stick, \"Two Hats\").");
        write("mods/broken/rules/new.rules", "fine(a).\ngives(X :-");
        write("mods/broken/notes.txt", "hello");
        let game = vec![
            ("rules/base.rules".to_owned(), "is(X) :- gives(X, _).".to_owned()),
            ("rules/recipes.rules".to_owned(), "gives(stick, hat).".to_owned()),
        ];
        let (mut files, mut plans) = (game.clone(), Vec::new());
        let mut run = |files: &mut Vec<File>| {
            let kinds = [
                (files, "rules", rules::check as Check),
                (&mut plans, "mind", minds::check as Check),
            ];
            take(&own.join("data"), kinds)
        };
        let wrong = run(&mut files);
        let report = std::fs::read_to_string(own.join("mods/log.txt")).unwrap();
        write("data/thrust.json", "{ \"mods\": false }");
        let mut closed = game.clone();
        let none = run(&mut closed);
        std::fs::remove_dir_all(&own).unwrap();
        assert!(none.is_empty() && closed == game);
        assert_eq!(wrong.len(), 1);
        let text = "mods/broken/rules/new.rules is left out: mods/broken/rules/new.rules:2: ";
        assert!(wrong[0].starts_with(text), "{wrong:?}");
        let told: Vec<_> = report.lines().take(2).collect();
        assert_eq!(
            told,
            [
                "mods/big/rules/recipes.rules replaces rules/recipes.rules",
                "mods/one.rules adds to the game",
            ]
        );
        assert_eq!(files.len(), 3);
        assert!(files[1].1.contains("Two Hats") && files[2].1.contains("stone"));
    }
}

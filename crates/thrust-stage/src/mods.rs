use serde_json::Value;
use std::path::{Path, PathBuf};
use thrust_play::rules::Wrong;

const FOLDER: &str = "mods";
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

fn fits(path: &Path, end: &str) -> bool {
    path.extension().is_some_and(|own| own == end)
        && path.metadata().is_ok_and(|about| about.len() <= LARGEST)
}

fn gather(folder: &Path, end: &str, deep: usize, found: &mut Vec<PathBuf>) {
    for path in listed(folder) {
        if path.is_dir() {
            if deep < DEEPEST {
                gather(&path, end, deep + 1, found);
            }
        } else if found.len() < MOST && fits(&path, end) {
            found.push(path);
        }
    }
}

fn name(path: &Path, from: &Path) -> String {
    let short = path.strip_prefix(from).unwrap_or(path);
    short.to_string_lossy().replace('\\', "/")
}

fn sources(place: &Path, end: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    if place.is_dir() {
        gather(place, end, 0, &mut found);
    } else if fits(place, end) {
        found.push(place.to_owned());
    }
    found
}

fn add(
    files: &mut Vec<File>,
    [beside, place]: [&Path; 2],
    end: &str,
    check: Check,
) -> (Vec<String>, Vec<String>) {
    let (mut told, mut wrong) = (Vec::new(), Vec::new());
    for path in sources(place, end) {
        let shown = name(&path, beside);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text.trim_start_matches('\u{feff}').to_owned(),
            Err(error) => {
                wrong.push(format!("{shown}: {error}"));
                continue;
            }
        };
        let same = files.iter().enumerate();
        let same = same.filter(|(_, (known, _))| path.ends_with(known));
        let old = same.max_by_key(|(_, (known, _))| known.len()).map(|(at, _)| at);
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
                let what = old.map_or("the game", |at| files[at].0.as_str());
                told.push(format!("{shown} {does} {what}"));
                *files = new;
            }
        }
    }
    (told, wrong)
}

fn wanted(data: &Path, given: Vec<PathBuf>) -> Vec<(PathBuf, bool)> {
    let settings = std::fs::read(data.join("thrust.json")).unwrap_or_default();
    let settings: Value = serde_json::from_slice(&settings).unwrap_or_default();
    let beside = data.with_file_name("");
    let path = |own: &Value| own.as_str().map(|own| (beside.join(own), true));
    let mut places: Vec<_> = match settings.get(FOLDER) {
        Some(Value::Bool(false)) => return Vec::new(),
        Some(Value::String(own)) => vec![(beside.join(own), true)],
        Some(Value::Array(all)) => all.iter().filter_map(path).collect(),
        _ => vec![(beside.join(FOLDER), false)],
    };
    places.extend(given.into_iter().map(|own| {
        let near = beside.join(&own);
        (if own.exists() { own } else { near }, true)
    }));
    places
}

#[cfg(not(feature = "live"))]
pub fn given() -> Vec<PathBuf> {
    let words: Vec<_> = std::env::args_os().collect();
    let pairs = words.windows(2).filter(|pair| pair[0] == "--mods");
    pairs.map(|pair| PathBuf::from(&pair[1])).collect()
}

pub fn take(data: &Path, given: Vec<PathBuf>, kinds: [(&mut Vec<File>, &str, Check); 2]) -> Vec<String> {
    let beside = data.with_file_name("");
    let (mut report, mut troubles) = (Vec::new(), Vec::new());
    let mut places = wanted(data, given);
    places.retain(|(place, named)| {
        if !place.exists() && *named {
            troubles.push(format!(
                "{}: there is no such file or folder",
                name(place, &beside)
            ));
        }
        place.exists()
    });
    report.extend(troubles.iter().cloned());
    for (files, end, check) in kinds {
        for (place, _) in &places {
            let (told, wrong) = add(files, [&beside, place], end, check);
            report.extend(told);
            report.extend(wrong.iter().cloned());
            troubles.extend(wrong);
        }
    }
    let folder = beside.join(FOLDER);
    let log = if folder.is_dir() {
        folder.join("log.txt")
    } else {
        beside.join("mods.txt")
    };
    if !places.is_empty() || !report.is_empty() {
        let _ = std::fs::write(log, report.join("\n") + "\n");
    }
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
            take(&own.join("data"), Vec::new(), kinds)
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

    #[test]
    fn a_game_reads_the_files_and_folders_it_is_told() {
        let own = std::env::temp_dir().join(format!("thrust-paths-{}", std::process::id()));
        let write = |name: &str, text: &str| {
            let path = own.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("game/mods/one.rules", "a(usual).");
        write("game/extra/two.rules", "a(two).");
        write("game/extra/three.rules", "a(three).");
        write("far/rules/base.rules", "a(far).");
        let run = |settings: &str, given: &[&str]| {
            write("game/data/thrust.json", settings);
            let mut files = vec![("rules/base.rules".to_owned(), "a(own).".to_owned())];
            let mut plans = Vec::new();
            let kinds = [
                (&mut files, "rules", rules::check as Check),
                (&mut plans, "mind", minds::check as Check),
            ];
            let given = given.iter().map(|path| own.join("game").join(path)).collect();
            let wrong = take(&own.join("game/data"), given, kinds);
            let texts: Vec<_> = files.into_iter().map(|(_, text)| text).collect();
            (texts.join(" "), wrong)
        };
        let usual = run("{}", &[]);
        let file = run(r#"{ "mods": "extra/two.rules" }"#, &[]);
        let several = run(r#"{ "mods": ["extra", "../far"] }"#, &[]);
        let added = run("{}", &["../far", "extra/two.rules"]);
        let missing = run(r#"{ "mods": "nowhere" }"#, &[]);
        let off = run(r#"{ "mods": false }"#, &["extra"]);
        std::fs::remove_dir_all(&own).unwrap();
        assert_eq!(usual, ("a(own). a(usual).".into(), vec![]));
        assert_eq!(file, ("a(own). a(two).".into(), vec![]));
        assert_eq!(several, ("a(far). a(three). a(two).".into(), vec![]));
        assert_eq!(added, ("a(far). a(usual). a(two).".into(), vec![]));
        assert_eq!(missing.1, ["nowhere: there is no such file or folder"]);
        assert_eq!(off, ("a(own).".into(), vec![]));
    }
}

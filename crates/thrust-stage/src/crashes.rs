use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use thrust_core::Error;
use thrust_platform::{CrashDesc, Crashes, trail};

const KEPT: usize = 10;
const FOLDER: &str = "crashes";

static WATCH: OnceLock<(Crashes, PathBuf)> = OnceLock::new();

pub fn watch(saves: &Path, game: &str, version: &str) {
    let folder = saves.with_file_name(FOLDER);
    let desc = CrashDesc {
        game,
        version,
        keep: KEPT,
    };
    match Crashes::watch_at(&folder, desc) {
        Ok(crashes) => {
            let _ = WATCH.set((crashes, folder));
        }
        Err(error) => eprintln!("{error}"),
    }
}

pub fn fact(name: &str, value: &str) {
    if let Some((crashes, _)) = WATCH.get() {
        crashes.fact(name, value);
    }
}

pub fn tell(text: impl std::fmt::Display) {
    let text = text.to_string();
    eprintln!("{text}");
    trail(&text);
}

pub fn failed(error: &Error) -> Option<&'static Path> {
    let (crashes, folder) = WATCH.get()?;
    crashes.failed(error);
    Some(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_game_leaves_its_last_words_beside_the_saves() {
        let home = std::env::temp_dir().join(format!("thrust-crashes-{}", std::process::id()));
        watch(&home.join("saves"), "Isle", "1.2");
        fact("scene", "harbour");
        tell("the boat has no model");
        let folder = failed(&Error::new("game.boat", "sunk")).unwrap();
        assert_eq!(folder, home.join(FOLDER));
        let files: Vec<_> = std::fs::read_dir(folder).unwrap().flatten().collect();
        let texts = files
            .iter()
            .map(|file| std::fs::read_to_string(file.path()).unwrap());
        let text = texts.into_iter().find(|text| text.contains("sunk")).unwrap();
        for word in ["Isle 1.2", "harbour", "the boat has no model"] {
            assert!(text.contains(word), "{text}");
        }
        std::fs::remove_dir_all(home).unwrap();
    }
}

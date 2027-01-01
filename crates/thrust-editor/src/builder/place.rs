use super::copy_folder;
use serde_json::{Value, json};
use std::io::{ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;

const TRIES: u32 = 30;
const PAUSE: Duration = Duration::from_millis(100);
const DROPPED: [&str; 5] = ["cache", "assets.pack", "packed.txt", "light.pack", "thrust.json"];

pub fn work(root: &Path) -> PathBuf {
    root.join(".thrust").join("export")
}

fn note(root: &Path) -> PathBuf {
    root.join(".thrust").join("export.json")
}

pub fn chosen(root: &Path) -> Option<PathBuf> {
    let saved = crate::home::read(&note(root)).ok()?;
    let folder = saved.get("folder").and_then(Value::as_str)?;
    (!folder.is_empty()).then(|| root.join(folder))
}

pub fn choose(root: &Path, folder: Option<&Path>) -> thrust_core::Result<()> {
    let usual = folder.is_none_or(|folder| folder == root.join("dist"));
    let folder = folder.filter(|_| !usual).map(Path::to_string_lossy);
    let text = json!({ "folder": folder.unwrap_or_default() }).to_string();
    crate::home::write(&note(root), text.as_bytes())
}

pub fn base(root: &Path, name: &str) -> PathBuf {
    chosen(root).map_or_else(
        || root.join("dist"),
        |folder| folder.join(crate::project::game_file(name)),
    )
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    let mut tries = TRIES;
    loop {
        match std::fs::rename(from, to) {
            Err(error) if tries > 0 && error.kind() == ErrorKind::PermissionDenied => {
                tries -= 1;
                std::thread::sleep(PAUSE);
            }
            done => return done,
        }
    }
}

fn clear(path: &Path) -> Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else if path.exists() {
        std::fs::remove_file(path)
    } else {
        Ok(())
    }
}

fn keep_others(old: &Path, new: &Path, known: &[String]) -> Result<()> {
    for entry in std::fs::read_dir(old)? {
        let name = entry?.file_name();
        let own = name.to_string_lossy();
        let is_ours = DROPPED.contains(&&*own) || known.iter().any(|known| *known == own);
        if !is_ours && !new.join(&name).exists() {
            std::fs::rename(old.join(&name), new.join(&name))?;
        }
    }
    Ok(())
}

pub fn settle(stage: &Path, place: &Path, known: &[String]) -> Result<()> {
    std::fs::create_dir_all(place)?;
    let near = place.join(".new");
    clear(&near)?;
    if rename(stage, &near).is_err() {
        copy_folder(stage, &near)?;
        let _ = clear(stage);
    }
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&near)? {
        names.push(entry?.file_name());
    }
    names.sort_by_key(|name| name != "data");
    for name in &names {
        let (new, own) = (near.join(name), place.join(name));
        let old = place.join(format!(".old-{}", name.to_string_lossy()));
        let _ = clear(&old);
        if own.exists() {
            rename(&own, &old)?;
            if name == "data" {
                keep_others(&old, &new, known)?;
            }
        }
        rename(&new, &own)?;
        let _ = clear(&old);
    }
    clear(&near)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_game_takes_the_place_of_the_old_one_whole() {
        let root = std::env::temp_dir().join(format!("thrust-place-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let has = |path: &str| std::fs::read_to_string(root.join(path)).ok();
        for (path, text) in [
            ("out/game.exe", "old"),
            ("out/notes.txt", "mine"),
            ("out/data/rules/a.rules", "old"),
            ("out/data/mods/one.rules", "mod"),
            ("out/data/cache/a", "old"),
            ("stage/game.exe", "new"),
            ("stage/data/assets.pack", "new"),
        ] {
            put(path, text);
        }
        settle(&root.join("stage"), &root.join("out"), &["rules".into()]).unwrap();
        assert_eq!(has("out/game.exe").as_deref(), Some("new"));
        assert_eq!(has("out/data/assets.pack").as_deref(), Some("new"));
        assert_eq!(has("out/notes.txt").as_deref(), Some("mine"));
        assert_eq!(has("out/data/mods/one.rules").as_deref(), Some("mod"));
        assert!(has("out/data/rules/a.rules").is_none() && has("out/data/cache/a").is_none());
        let left = std::fs::read_dir(root.join("out")).unwrap().count();
        assert_eq!((left, root.join("stage").exists()), (3, false));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn a_folder_held_for_a_moment_does_not_stop_the_export() {
        let root = std::env::temp_dir().join(format!("thrust-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (path, text) in [("out/game.exe", "old"), ("stage/game.exe", "new")] {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let mut holder = std::process::Command::new("ping")
            .args(["-n", "2", "127.0.0.1"])
            .current_dir(root.join("stage"))
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        settle(&root.join("stage"), &root.join("out"), &[]).unwrap();
        holder.wait().unwrap();
        assert_eq!(std::fs::read_to_string(root.join("out/game.exe")).unwrap(), "new");
        assert!(!root.join("out/.new").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_folder_for_games_can_be_chosen_and_taken_back() {
        let root = std::env::temp_dir().join(format!("thrust-chosen-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(base(&root, "Game"), root.join("dist"));
        let games = std::env::temp_dir().join("games");
        choose(&root, Some(&games)).unwrap();
        assert_eq!(base(&root, "Game"), games.join("Game"));
        choose(&root, None).unwrap();
        assert_eq!(base(&root, "Game"), root.join("dist"));
        std::fs::remove_dir_all(root).unwrap();
    }
}

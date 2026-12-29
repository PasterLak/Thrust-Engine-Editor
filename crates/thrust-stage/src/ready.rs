pub mod pack;

use crate::eye::Eye;
use crate::screen::Screen;
use crate::session::Session;
use crate::settings::{read, scene};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};
use thrust_asset::AssetStore;
use thrust_core::math::Vec3;
use thrust_core::{Error, Result};
use thrust_platform::{GlConfig, GlContext, GlFlavor};

const SIZE: [u32; 2] = [64, 64];
const PAUSE: Duration = Duration::from_millis(5);
const PATIENCE: Duration = Duration::from_secs(180);
const TIMES: &str = "times.txt";

fn below(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            below(&path, found);
        } else {
            found.push(path);
        }
    }
}

fn models(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(own) => {
            if let Some(model) = own.get("model").and_then(Value::as_str)
                && !model.is_empty()
            {
                found.push(model.to_owned());
            }
            own.values().for_each(|value| models(value, found));
        }
        Value::Array(own) => own.iter().for_each(|value| models(value, found)),
        _ => {}
    }
}

fn settle(session: &mut Session, show: &mut Screen) -> Result<()> {
    let eye = Eye {
        from: Vec3::ZERO,
        forward: Vec3::NEG_Z,
        angle: 1.0,
    };
    let begun = Instant::now();
    while begun.elapsed() < PATIENCE {
        let waits = session.waits(show)?;
        show.draw(&mut session.world, eye, [true, false], 0.0, [0.0; 2])?;
        for problem in show.problems.drain(..) {
            eprintln!("{problem}");
        }
        if !waits && !show.is_loading() && !show.is_restless() && !show.collect() {
            break;
        }
        std::thread::sleep(PAUSE);
    }
    Ok(())
}

pub fn make(folder: &Path, session: Session) -> Result<()> {
    load(folder, session)?;
    note_times(folder)
}

fn load(folder: &Path, mut session: Session) -> Result<Arc<AssetStore>> {
    let context = GlContext::offscreen(GlConfig {
        flavor: GlFlavor::Desktop,
        debug: false,
        vertical_sync: false,
    })?;
    let cache = folder.join("cache");
    let mut show = Screen::new(context, None, SIZE, folder, &cache)?;
    show.load_first(true);
    let [mut scenes, mut prefabs] = [Vec::new(), Vec::new()];
    below(&folder.join("scenes"), &mut scenes);
    below(&folder.join("prefabs"), &mut prefabs);
    scenes.retain(|path| path.to_string_lossy().ends_with(".scene.json"));
    for path in &scenes {
        let loaded = scene(path).and_then(|value| session.load(&value));
        if let Err(error) = loaded {
            eprintln!("{}: {error}", path.display());
            continue;
        }
        settle(&mut session, &mut show)?;
    }
    let mut names = Vec::new();
    for value in prefabs.iter().filter_map(|path| read(path).ok()) {
        models(&value, &mut names);
    }
    show.fetch(&names);
    settle(&mut session, &mut show)?;
    show.store()
}

fn note_times(folder: &Path) -> Result<()> {
    let assets = folder.join("assets");
    let mut files = Vec::new();
    below(&assets, &mut files);
    files.sort();
    let mut text = String::new();
    for file in &files {
        let time = file.metadata().and_then(|about| about.modified()).ok();
        let time = time.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
        if let (Some(time), Ok(name)) = (time, file.strip_prefix(&assets)) {
            let name = name.to_string_lossy().replace('\\', "/");
            text += &format!("{} {name}\n", time.as_nanos());
        }
    }
    let place = folder.join("cache").join(TIMES);
    std::fs::write(&place, text).map_err(Error::wrap("stage.ready", place.display()))
}

fn set_time(file: &Path, nanos: u64) -> bool {
    let time = UNIX_EPOCH + Duration::from_nanos(nanos);
    let known = file.metadata().and_then(|about| about.modified());
    if known.is_ok_and(|known| known == time) {
        return true;
    }
    let file = std::fs::File::options().write(true).open(file);
    let _ = file.and_then(|file| file.set_modified(time));
    false
}

pub fn keep_times(folder: &Path) {
    let Ok(text) = std::fs::read_to_string(folder.join("cache").join(TIMES)) else {
        return;
    };
    let assets = folder.join("assets");
    let lines: Vec<_> = text
        .lines()
        .filter_map(|line| {
            let (time, name) = line.split_once(' ')?;
            Some((assets.join(name), time.parse::<u64>().ok()?))
        })
        .collect();
    let ends = [lines.first(), lines.get(lines.len() / 2), lines.last()];
    let is_set = |(file, time): &(PathBuf, u64)| set_time(file, *time);
    if !ends.into_iter().flatten().all(is_set) {
        for line in &lines {
            is_set(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_get_their_own_times_back_after_a_copy() {
        let folder = std::env::temp_dir().join(format!("thrust-ready-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("assets/deep")).unwrap();
        std::fs::create_dir_all(folder.join("cache")).unwrap();
        let files = ["assets/a.png", "assets/deep/b c.png", "assets/z.png"].map(|name| folder.join(name));
        for (index, file) in files.iter().enumerate() {
            std::fs::write(file, "x").unwrap();
            set_time(file, 1_700_000_000_123_456_700 + index as u64 * 1000);
        }
        let times = || {
            files
                .each_ref()
                .map(|file| file.metadata().unwrap().modified().unwrap())
        };
        let before = times();
        note_times(&folder).unwrap();
        for file in &files {
            set_time(file, 1_600_000_000_000_000_000);
        }
        keep_times(&folder);
        assert_eq!(times(), before);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn models_are_found_inside_a_prefab() {
        let mut found = Vec::new();
        models(
            &serde_json::json!({ "things": [{ "Look": { "model": "a.glb" } }, { "Look": { "model": "" } }] }),
            &mut found,
        );
        assert_eq!(found, ["a.glb"]);
    }
}

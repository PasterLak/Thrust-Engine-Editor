use serde_json::Value;
use std::path::{Path, PathBuf};
use thrust_core::{Error, Result};
use thrust_gl::Quality;

pub const SCENE_END: &str = ".scene.json";

pub fn read(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path).map_err(Error::wrap("game.file", path.display()))?;
    serde_json::from_str(&text).map_err(Error::wrap("game.file", path.display()))
}

pub fn scene_path(root: &Path, name: &str) -> PathBuf {
    root.join("scenes").join(format!("{name}{SCENE_END}"))
}

#[cfg(feature = "live")]
pub fn usual_quality() -> Quality {
    Quality::desktop()
}

pub fn quality(root: &Path) -> Quality {
    let settings = read(&root.join("thrust.json")).unwrap_or_default();
    match settings.get("quality").and_then(Value::as_str) {
        Some("low") => Quality::phone(),
        Some("medium") => Quality {
            render_scale: 0.85,
            shadow_side: 1024,
            shadow_taps: 4,
            samples: 2,
            texture_side: 1024,
            ..Quality::desktop()
        },
        Some("ultra") => Quality {
            shadow_side: 4096,
            shadow_cascades: 4,
            shadow_taps: 16,
            anisotropy: 16.0,
            ..Quality::desktop()
        },
        _ => Quality::desktop(),
    }
}

pub fn materials(root: &Path) -> Vec<(String, Value)> {
    let files = std::fs::read_dir(root.join("materials"))
        .into_iter()
        .flatten()
        .flatten();
    let read = |path: PathBuf| {
        let name = path.file_name()?.to_str()?.strip_suffix(".json")?.to_owned();
        Some((name, read(&path).ok()?))
    };
    files.filter_map(|file| read(file.path())).collect()
}

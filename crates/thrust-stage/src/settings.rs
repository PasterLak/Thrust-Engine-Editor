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

fn mirrored(quality: Quality, wanted: &str) -> Quality {
    let flat = match quality.shadow_side {
        4096.. => 1.0,
        2048.. => 0.7,
        _ => 0.5,
    };
    let (reflections, mirror_scale) = match wanted {
        _ if !quality.occlusion => (0, 0.0),
        "off" => (0, 0.0),
        "all" => (if flat > 0.9 { 256 } else { 128 }, flat),
        _ => (0, flat),
    };
    Quality {
        reflections,
        mirror_scale,
        ..quality
    }
}

pub fn quality(root: &Path) -> Quality {
    let settings = read(&root.join("thrust.json")).unwrap_or_default();
    let wanted = settings.get("reflections").and_then(Value::as_str);
    mirrored(level(&settings), wanted.unwrap_or_default())
}

fn level(settings: &Value) -> Quality {
    let rich = |shafts, motion_blur| Quality {
        occlusion: true,
        soft_shadows: true,
        shafts,
        motion_blur,
        ..Quality::desktop()
    };
    match settings.get("quality").and_then(Value::as_str) {
        Some("low") => Quality::phone(),
        Some("medium") => Quality {
            render_scale: 0.85,
            shadow_side: 1024,
            shadow_taps: 4,
            samples: 2,
            texture_side: 1024,
            ..rich(8, 6)
        },
        Some("ultra") => Quality {
            shadow_side: 4096,
            shadow_cascades: 4,
            shadow_taps: 16,
            anisotropy: 16.0,
            ..rich(24, 16)
        },
        _ => rich(12, 10),
    }
}

#[cfg(feature = "live")]
pub fn traced(root: &Path) -> Option<f32> {
    let settings = read(&root.join("thrust.json")).unwrap_or_default();
    let text = |name: &str| settings.get(name).and_then(Value::as_str);
    (text("light") == Some("traced")).then(|| match text("quality") {
        Some("low") => 0.5,
        Some("medium") => 0.6,
        Some("ultra") => 1.0,
        _ => 0.75,
    })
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

pub fn shaders(root: &Path) -> Vec<(String, String)> {
    let files = std::fs::read_dir(root.join("shaders"))
        .into_iter()
        .flatten()
        .flatten();
    let read = |path: PathBuf| {
        let name = path.file_name()?.to_str()?.strip_suffix(".glsl")?.to_owned();
        Some((name, std::fs::read_to_string(&path).ok()?))
    };
    files.filter_map(|file| read(file.path())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mirrors_and_effects_follow_the_quality() {
        let of = |quality: &str, mirrors: &str| {
            let quality = level(&json!({ "quality": quality }));
            mirrored(quality, mirrors)
        };
        let low = of("low", "all");
        assert_eq!(
            (low.occlusion, low.shafts, low.reflections, low.mirror_scale),
            (false, 0, 0, 0.0)
        );
        let high = of("high", "");
        assert!(high.occlusion && high.soft_shadows && high.shafts > 0 && high.motion_blur > 0);
        assert!(high.reflections == 0 && high.mirror_scale > 0.0);
        assert_eq!(of("high", "off").mirror_scale, 0.0);
        assert_eq!(of("ultra", "all").mirror_scale, 1.0);
        assert!(of("high", "all").reflections > 0 && of("medium", "").mirror_scale > 0.0);
    }
}

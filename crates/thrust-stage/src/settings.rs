use serde_json::Value;
use std::path::{Path, PathBuf};
use thrust_core::{Error, Result};
use thrust_gl::Quality;
#[cfg(feature = "rays")]
use thrust_render::Upscaler;

const SHARE: f32 = 0.9;
pub const SCENE_END: &str = ".scene.json";

pub fn read(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path).map_err(Error::wrap("game.file", path.display()))?;
    serde_json::from_str(&text).map_err(Error::wrap("game.file", path.display()))
}

pub fn scene(path: &Path) -> Result<Value> {
    Ok(thrust_play::copies::unfolded(path, read(path)?))
}

fn files(folder: &Path, end: &str, found: &mut Vec<(String, PathBuf)>) {
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = file.path();
        if path.is_dir() {
            files(&path, end, found);
        } else if let Some(name) = file.file_name().to_str().and_then(|name| name.strip_suffix(end)) {
            found.push((name.to_owned(), path));
        }
    }
}

fn files_of(folder: &Path, end: &str) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    files(folder, end, &mut found);
    found.sort();
    found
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
    quality_as(root, None, 0.0)
}

pub fn quality_as(root: &Path, grade: Option<&str>, scale: f32) -> Quality {
    let mut settings = read(&root.join("thrust.json")).unwrap_or_default();
    if let (Some(grade), Some(fields)) = (grade, settings.as_object_mut()) {
        fields.insert("quality".into(), grade.into());
    }
    let quality = wished(&settings);
    if scale > 0.0 {
        return Quality {
            render_scale: scale,
            frame_budget: 0.0,
            ..quality
        };
    }
    quality
}

fn wished(settings: &Value) -> Quality {
    let wanted = settings.get("reflections").and_then(Value::as_str);
    Quality {
        frame_budget: budget(settings),
        ..mirrored(level(settings), wanted.unwrap_or_default())
    }
}

fn budget(settings: &Value) -> f32 {
    let wanted = settings.get("smooth").and_then(Value::as_str);
    let frames = match wanted {
        Some("off") => return 0.0,
        Some(own) => own.parse().map_or(60.0, |frames: f32| frames.clamp(20.0, 240.0)),
        None => 60.0,
    };
    1000.0 / frames * SHARE
}

#[cfg(feature = "rays")]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fineness {
    pub scale: f32,
    pub budget: f32,
}

#[cfg(feature = "rays")]
impl Default for Fineness {
    fn default() -> Self {
        Self {
            scale: 1.0,
            budget: 0.0,
        }
    }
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

#[cfg(feature = "rays")]
pub fn traced_scale(grade: &str) -> f32 {
    match grade {
        "low" => 0.5,
        "medium" => 0.6,
        "ultra" => 1.0,
        _ => 0.75,
    }
}

#[cfg(feature = "rays")]
pub fn traced(root: &Path) -> Option<Fineness> {
    let settings = read(&root.join("thrust.json")).unwrap_or_default();
    let text = |name: &str| settings.get(name).and_then(Value::as_str);
    let scale = traced_scale(text("quality").unwrap_or_default());
    let budget = budget(&settings);
    (text("light") == Some("traced")).then_some(Fineness { scale, budget })
}

#[cfg(feature = "rays")]
pub fn upscaler(root: &Path) -> Option<Upscaler> {
    let settings = read(&root.join("thrust.json")).unwrap_or_default();
    let text = |name: &str| settings.get(name).and_then(Value::as_str);
    let level = match text("quality") {
        Some("low") => 0,
        Some("medium") => 1,
        Some("ultra") => 3,
        _ => 2,
    };
    let modes = match text("upscaler")? {
        "dlss" => [
            Upscaler::DlssPerformance,
            Upscaler::DlssBalanced,
            Upscaler::DlssQuality,
            Upscaler::DlssNative,
        ],
        "fsr" => [
            Upscaler::FsrPerformance,
            Upscaler::FsrBalanced,
            Upscaler::FsrQuality,
            Upscaler::FsrNative,
        ],
        "xess" => [
            Upscaler::XessPerformance,
            Upscaler::XessBalanced,
            Upscaler::XessQuality,
            Upscaler::XessNative,
        ],
        _ => return None,
    };
    Some(modes[level])
}

pub fn materials(root: &Path) -> Vec<(String, Value)> {
    let files = files_of(&root.join("materials"), ".json").into_iter();
    files
        .filter_map(|(name, path)| Some((name, read(&path).ok()?)))
        .collect()
}

pub fn shaders(root: &Path) -> Vec<(String, String)> {
    let files = files_of(&root.join("shaders"), ".glsl").into_iter();
    files
        .filter_map(|(name, path)| Some((name, std::fs::read_to_string(path).ok()?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_frame_gets_less_time_than_the_wanted_rate_allows() {
        let of = |wanted: &str| budget(&json!({ "smooth": wanted }));
        assert_eq!(of("off"), 0.0);
        assert!((of("30") - 30.0).abs() < 0.01 && (of("120") - 7.5).abs() < 0.01);
        assert!((budget(&json!({})) - 15.0).abs() < 0.01);
    }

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

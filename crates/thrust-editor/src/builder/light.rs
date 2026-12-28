use super::{copy_folder, quiet};
use crate::sdk;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use thrust_core::{Error, Result};

const PACK: &str = "data/light.pack";
const VENDORS: [&str; 3] = ["dlss", "fsr", "xess"];
const DLSS: [&str; 2] = ["bin/nvngx_dlss.dll", "LICENSE.txt"];

pub fn is_traced(settings: &Value) -> bool {
    settings.get("light").and_then(Value::as_str) == Some("traced")
}

pub fn clear(place: &Path) -> std::io::Result<()> {
    if place.join(PACK).is_file() {
        std::fs::remove_file(place.join(PACK))?;
    }
    for name in VENDORS {
        if place.join(name).is_dir() {
            std::fs::remove_dir_all(place.join(name))?;
        }
    }
    Ok(())
}

fn vendor(place: &Path, settings: &Value) -> Result<()> {
    let wanted = settings.get("upscaler").and_then(Value::as_str);
    let Some(name) = VENDORS.into_iter().find(|name| Some(*name) == wanted) else {
        return Ok(());
    };
    let from: PathBuf = sdk::editor_root()
        .with_file_name("ThrustEngine/third_party/sdk")
        .join(name);
    let to = place.join(name);
    let wrap = || Error::wrap::<std::io::Error>("editor.upscaler", name);
    if name != "dlss" {
        return copy_folder(&from, &to).map_err(wrap());
    }
    std::fs::create_dir_all(&to).map_err(wrap())?;
    for file in DLSS.map(|file| from.join(file)) {
        std::fs::copy(&file, to.join(file.file_name().unwrap_or_default())).map_err(wrap())?;
    }
    Ok(())
}

pub fn pack(program: &Path, settings: &Value) -> Result<()> {
    let place = program.parent().unwrap_or(Path::new("."));
    let mut command = Command::new(program);
    command.arg("--pack-light").current_dir(place);
    if let Some(tools) = sdk::shader_tools() {
        command.env("VULKAN_SDK", tools);
    }
    let done = quiet(&mut command)
        .output()
        .map_err(Error::wrap("editor.light", program.display()))?;
    if !done.status.success() {
        let text = String::from_utf8_lossy(&done.stderr);
        return Err(Error::new("editor.light", text.trim().to_owned()));
    }
    vendor(place, settings)
}

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use thrust_core::{Error, Result};

const SMALLER: &str = "scale='min(1280,iw)':-2";

fn tool(film: &Path) -> Command {
    let mut command = Command::new("ffmpeg");
    command
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i"])
        .arg(film)
        .stdout(Stdio::null());
    command
}

fn run(command: &mut Command, to: &Path, name: &str) -> Result<()> {
    let part = to.with_extension(format!("{}.part", std::process::id()));
    let outcome = command.arg(&part).output();
    let outcome = outcome.map_err(|_| {
        let text = format!("{name}: install FFmpeg to bring films into the project");
        Error::new("editor.film", text)
    })?;
    let moved = outcome.status.success() && std::fs::rename(&part, to).is_ok();
    if !moved {
        let _ = std::fs::remove_file(&part);
        let said = String::from_utf8_lossy(&outcome.stderr);
        let line = said.lines().last().unwrap_or("FFmpeg failed").trim().to_owned();
        return Err(Error::new("editor.film", format!("{name}: {line}")));
    }
    Ok(())
}

pub fn sound_of(film: &str) -> PathBuf {
    Path::new(film).with_extension("ogg")
}

pub fn convert(film: &Path, folder: &Path, stem: &str) -> Result<()> {
    let film = std::path::absolute(film).map_err(Error::wrap("editor.film", film.display()))?;
    let picture = folder.join(format!("{stem}.ivf"));
    let mut command = tool(&film);
    command
        .args(["-map", "0:v:0", "-an", "-vf", SMALLER, "-pix_fmt", "yuv420p"])
        .args(["-c:v", "libsvtav1", "-preset", "8", "-crf", "34", "-g", "60"])
        .args(["-svtav1-params", "fast-decode=1", "-f", "ivf"]);
    run(&mut command, &picture, stem)?;
    let sound = sound_of(&picture.to_string_lossy());
    let mut command = tool(&film);
    command.args([
        "-map",
        "0:a:0",
        "-vn",
        "-ac",
        "2",
        "-c:a",
        "libvorbis",
        "-q:a",
        "5",
        "-f",
        "ogg",
    ]);
    if run(&mut command, &sound, stem).is_err() {
        let _ = std::fs::remove_file(&sound);
    }
    Ok(())
}

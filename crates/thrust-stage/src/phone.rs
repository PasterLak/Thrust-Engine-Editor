use crate::session::Session;
use crate::thumbs::Finger;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use thrust_asset::TextureCoding;
use thrust_core::{Error, Result};
use thrust_platform::{GlFlavor, Orientation, set_orientation};
use thrust_play::{Phone, Turned};

#[cfg(any(target_os = "android", test))]
const LIST: &str = "files.txt";

static HERE: LazyLock<bool> =
    LazyLock::new(|| cfg!(target_os = "android") || std::env::args().any(|word| word == "--phone"));

pub fn is_here() -> bool {
    *HERE
}

pub fn flavor() -> GlFlavor {
    if is_here() {
        GlFlavor::Embedded
    } else {
        GlFlavor::Desktop
    }
}

pub fn coding() -> TextureCoding {
    if is_here() {
        TextureCoding::Etc2
    } else {
        TextureCoding::Bc
    }
}

pub fn turned(settings: &Value) -> Turned {
    match settings.get("screen").and_then(Value::as_str) {
        Some("landscape") => Turned::Landscape,
        Some("portrait") => Turned::Portrait,
        _ => Turned::Free,
    }
}

#[derive(Default)]
pub struct Log {
    frames: u32,
    passed: f32,
    down: Vec<u64>,
    pub problems: u32,
}

impl Log {
    pub fn frame(&mut self, delta: f32) {
        if !is_here() {
            return;
        }
        (self.frames, self.passed) = (self.frames + 1, self.passed + delta);
        if self.passed >= 1.0 {
            let long = self.passed * 1000.0 / self.frames as f32;
            println!("frame {long:.1} ms, problems {}", self.problems);
            (self.frames, self.passed) = (0, 0.0);
        }
    }

    pub fn fingers(&mut self, fingers: &[Finger]) {
        if !is_here() {
            return;
        }
        for finger in fingers.iter().filter(|finger| !self.down.contains(&finger.id)) {
            println!("finger {} at {:.2?}", finger.id, finger.at);
        }
        self.down.clear();
        let held = fingers.iter().filter(|finger| !finger.ended);
        self.down.extend(held.map(|finger| finger.id));
    }
}

impl Session {
    pub fn on_phone(&mut self, settings: &Value) {
        self.touched();
        self.world.insert_resource(Phone {
            here: true,
            turned: turned(settings),
        });
    }

    pub fn turn(&self, last: &mut Option<Turned>) {
        let wanted = self.world.resource::<Phone>().filter(|phone| phone.here);
        let Some(wanted) = wanted.map(|phone| phone.turned) else {
            return;
        };
        if last.replace(wanted) != Some(wanted) {
            set_orientation(match wanted {
                Turned::Free => Orientation::Free,
                Turned::Landscape => Orientation::Landscape,
                Turned::Portrait => Orientation::Portrait,
            });
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn data() -> Result<PathBuf> {
    let program = std::env::current_exe().map_err(Error::wrap("game.path", "program"))?;
    Ok(program.parent().unwrap_or(Path::new(".")).join("data"))
}

#[cfg(target_os = "android")]
pub fn data() -> Result<PathBuf> {
    use std::io::{Read, Seek, SeekFrom};
    let own = thrust_platform::data_folder();
    let own = own.ok_or_else(|| Error::new("game.path", "the phone names no folder"))?;
    let folder = own.join("game");
    let read = |name: &str| -> Result<Vec<u8>> {
        let missing = || Error::new("game.file", format!("{name} is not in the package"));
        let found = thrust_platform::packaged_file(name).ok_or_else(missing)?;
        let wrap = || Error::wrap("game.file", name.to_owned());
        let mut file = std::fs::File::open(&found.path).map_err(wrap())?;
        file.seek(SeekFrom::Start(found.part.start)).map_err(wrap())?;
        let mut bytes = Vec::new();
        file.take(found.part.end - found.part.start)
            .read_to_end(&mut bytes)
            .map_err(wrap())?;
        Ok(bytes)
    };
    lay_out(&folder, &read)?;
    Ok(folder)
}

#[cfg(any(target_os = "android", test))]
fn name_of(line: &str) -> Option<&str> {
    let name = line.split_once(' ')?.1;
    let is_plain = |part: &str| !matches!(part, "" | "." | "..");
    name.split('/').all(is_plain).then_some(name)
}

#[cfg(any(target_os = "android", test))]
fn lay_out(folder: &Path, read: &dyn Fn(&str) -> Result<Vec<u8>>) -> Result<()> {
    let wrap = |path: &Path| Error::wrap::<std::io::Error>("game.file", path.display().to_string());
    let list = folder.join(LIST);
    let known = std::fs::read_to_string(&list).unwrap_or_default();
    let given = String::from_utf8_lossy(&read(LIST)?).into_owned();
    if known == given {
        return Ok(());
    }
    std::fs::create_dir_all(folder).map_err(wrap(folder))?;
    if list.is_file() {
        std::fs::remove_file(&list).map_err(wrap(&list))?;
    }
    let old: std::collections::HashSet<_> = known.lines().collect();
    let names: std::collections::HashSet<_> = given.lines().filter_map(name_of).collect();
    for name in known.lines().filter_map(name_of) {
        let path = folder.join(name);
        if !names.contains(name) && path.is_file() {
            std::fs::remove_file(&path).map_err(wrap(&path))?;
        }
    }
    for line in given.lines() {
        let Some(name) = name_of(line) else { continue };
        let path = folder.join(name);
        if old.contains(line) && path.is_file() {
            continue;
        }
        if let Some(home) = path.parent() {
            std::fs::create_dir_all(home).map_err(wrap(home))?;
        }
        std::fs::write(&path, read(name)?).map_err(wrap(&path))?;
    }
    std::fs::write(&list, given).map_err(wrap(&list))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn a_new_version_brings_only_what_changed_and_takes_away_what_is_gone() {
        let folder = std::env::temp_dir().join(format!("thrust-phone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let taken = RefCell::new(Vec::new());
        let bring = |list: &'static str| {
            taken.borrow_mut().clear();
            let read = |name: &str| -> Result<Vec<u8>> {
                if name == LIST {
                    return Ok(list.into());
                }
                taken.borrow_mut().push(name.to_owned());
                Ok(name.into())
            };
            lay_out(&folder, &read).unwrap();
            taken.borrow().clone()
        };
        let first = "a1 thrust.json\nb1 scenes/main.scene.json\nc1 assets/a b.png\nd1 ../out.txt\n";
        assert_eq!(bring(first).len(), 3);
        assert!(!folder.with_file_name("out.txt").exists());
        assert!(bring(first).is_empty());
        std::fs::write(folder.join("own.txt"), "kept").unwrap();
        assert_eq!(
            bring("a1 thrust.json\nb2 scenes/main.scene.json\n"),
            ["scenes/main.scene.json"]
        );
        assert!(!folder.join("assets/a b.png").exists());
        assert!(folder.join("own.txt").exists() && folder.join("thrust.json").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_settings_choose_how_the_screen_is_held() {
        let read = |text: &str| turned(&serde_json::json!({ "screen": text }));
        assert_eq!(read("portrait"), Turned::Portrait);
        assert_eq!(read("landscape"), Turned::Landscape);
        assert_eq!(turned(&Value::Null), Turned::Free);
    }
}

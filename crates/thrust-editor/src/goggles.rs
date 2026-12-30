use crate::builder::quiet;
use crate::document::Thing;
use crate::settings::Form;
use crate::work::{Act, Mood, Work};
use crate::{home, sdk};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use thrust_core::{Error, Result};
use thrust_ui::{Icon, Tone};

pub const MODELS: [&str; 6] = ["Quest 3", "Quest 2", "Index", "Vive", "Reverb G2", "Pico 4"];
const FRAMES: u32 = 120;
const PAUSE: Duration = Duration::from_millis(60);
const KNOWN: [&str; 3] = [
    "C:/Program Files/Oculus/Support/oculus-runtime/oculus_openxr_64.json",
    "C:/Program Files (x86)/Steam/steamapps/common/SteamVR/steamxr_win64.json",
    "C:/WINDOWS/system32/MixedRealityRuntime.json",
];

pub struct Told {
    good: bool,
    words: String,
    file: Option<PathBuf>,
}

#[derive(Default)]
struct Leash {
    enough: AtomicBool,
    child: Mutex<Option<Child>>,
}

impl Leash {
    fn pull(&self) {
        self.enough.store(true, Ordering::Relaxed);
        if let Ok(mut child) = self.child.lock()
            && let Some(child) = child.as_mut()
        {
            let _ = child.kill();
        }
    }

    fn hold(&self, child: Child) {
        if let Ok(mut place) = self.child.lock() {
            *place = Some(child);
        }
        if self.enough.load(Ordering::Relaxed) {
            self.pull();
        }
    }

    fn outcome(&self) -> std::io::Result<Option<bool>> {
        let Ok(mut child) = self.child.lock() else {
            return Ok(Some(false));
        };
        let Some(child) = child.as_mut() else {
            return Ok(Some(false));
        };
        let ended = child.try_wait()?;
        Ok(ended.map(|status| status.success() || self.enough.load(Ordering::Relaxed)))
    }
}

#[derive(Default)]
pub struct Goggles {
    running: Option<(Receiver<Told>, Arc<Leash>)>,
    alone: bool,
    search: Option<Receiver<Vec<(String, String)>>>,
    pub runtimes: Vec<(String, String)>,
    pub file: Option<PathBuf>,
    pub last: String,
}

impl Goggles {
    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    pub fn needs_the_card(&self) -> bool {
        self.alone && self.is_busy()
    }

    fn stop(&self) {
        if let Some((_, leash)) = &self.running {
            leash.pull();
        }
    }
}

impl Drop for Goggles {
    fn drop(&mut self) {
        self.stop();
    }
}

fn manifests(listed: &str) -> Vec<String> {
    let lines = listed.lines().filter_map(|line| line.split_once("REG_DWORD"));
    let mut found: Vec<String> = lines
        .map(|(path, _)| path.trim().replace('\\', "/"))
        .filter(|path| path.ends_with(".json"))
        .collect();
    for known in KNOWN {
        let new = !found.iter().any(|path| path.eq_ignore_ascii_case(known));
        if new && Path::new(known).is_file() {
            found.push(known.into());
        }
    }
    found
}

fn name_of(manifest: &str) -> String {
    let told = home::read(Path::new(manifest)).ok();
    let told = told.and_then(|value| Some(value.get("runtime")?.get("name")?.as_str()?.to_owned()));
    let small = manifest.to_lowercase();
    let known = [
        ("oculus", "Meta Quest Link"),
        ("steamvr", "SteamVR"),
        ("mixedreality", "Windows Mixed Reality"),
        ("virtualdesktop", "Virtual Desktop"),
        ("pico", "Pico"),
        ("varjo", "Varjo"),
    ];
    let known = known.iter().find(|(part, _)| small.contains(part));
    let file = manifest.rsplit('/').next().unwrap_or(manifest);
    known.map_or_else(
        || told.unwrap_or_else(|| file.to_owned()),
        |(_, name)| (*name).to_owned(),
    )
}

fn installed() -> Vec<(String, String)> {
    if !cfg!(windows) {
        return Vec::new();
    }
    let place = r"HKLM\SOFTWARE\Khronos\OpenXR\1\AvailableRuntimes";
    let mut command = Command::new("reg");
    command.args(["query", place, "/reg:64"]);
    let listed = quiet(&mut command).stdin(Stdio::null()).output();
    let listed = listed.map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
    manifests(&listed.unwrap_or_default())
        .into_iter()
        .map(|path| (name_of(&path), path))
        .collect()
}

struct Visit {
    root: PathBuf,
    slug: String,
    scene: String,
    things: Value,
    runtime: String,
    model: Option<(&'static str, PathBuf)>,
}

impl Visit {
    fn wear(&self, leash: &Leash) -> Result<(bool, String, String)> {
        let failed = |what: &'static str| Error::wrap::<std::io::Error>("editor.headset", what);
        let folder = self.root.join(".thrust").join("headset");
        std::fs::create_dir_all(&folder).map_err(failed("folder"))?;
        let scene = folder.join(format!("{}.scene.json", self.scene));
        home::write(&scene, self.things.to_string().as_bytes())?;
        let program = sdk::stage_copy()?;
        let mut command = Command::new(&program);
        command
            .arg("--headset")
            .args([
                &self.root,
                &sdk::library_of(&self.root, &self.slug),
                &scene,
                &sdk::cache(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if !self.runtime.is_empty() {
            command.env("XR_RUNTIME_JSON", &self.runtime);
        }
        if let Some((model, file)) = &self.model {
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder).map_err(failed("pictures"))?;
            }
            command.env("THRUST_HEADSET", format!("{FRAMES}:{model}:{}", file.display()));
        }
        let mut child = quiet(&mut command).spawn().map_err(failed("start"))?;
        let read = |pipe: Option<Box<dyn std::io::Read + Send>>| {
            thread::spawn(move || {
                let mut text = Vec::new();
                if let Some(mut pipe) = pipe {
                    let _ = pipe.read_to_end(&mut text);
                }
                String::from_utf8_lossy(&text).trim().to_owned()
            })
        };
        let said = read(child.stdout.take().map(|pipe| Box::new(pipe) as _));
        let complained = read(child.stderr.take().map(|pipe| Box::new(pipe) as _));
        leash.hold(child);
        let good = loop {
            if let Some(good) = leash.outcome().map_err(failed("wait"))? {
                break good;
            }
            thread::sleep(PAUSE);
        };
        let _ = std::fs::remove_file(&program);
        let said = said.join().unwrap_or_default();
        Ok((good, said, complained.join().unwrap_or_default()))
    }
}

fn reason(complaint: &str) -> Option<&'static str> {
    let codes = [
        ("[xr.no_runtime]", "vr.no_runtime"),
        ("[xr.no_headset]", "vr.no_headset"),
        ("[xr.opengl]", "vr.opengl"),
        ("[xr.lost]", "vr.lost"),
        ("[xr.flat]", "vr.flat"),
        ("[xr.light]", "vr.light"),
    ];
    let known = codes.iter().find(|(code, _)| complaint.contains(code));
    known.map(|(_, key)| *key)
}

impl Work {
    pub(crate) fn add_hands(&mut self) {
        let things = &self.document.state.things;
        let seeing = things.iter().any(|thing| thing.parts.contains_key("Camera"));
        let from = self.spot();
        let mut fresh = Vec::new();
        for (follows, aside) in [("LeftHand", -0.2), ("RightHand", 0.2)] {
            let (mut place, mut look) = (self.blank("Place"), self.blank("Look"));
            place["position"] = json!([from.x + aside, from.y + 1.2, from.z]);
            place["scale"] = json!([0.08, 0.05, 0.16]);
            look["color"] = json!([0.12, 0.13, 0.15]);
            let mut tracked = self.blank("Tracked");
            tracked["follows"] = follows.into();
            fresh.push(json!({ "Name": { "text": self.word("add", follows) }, "Place": place, "Look": look, "Tracked": tracked }));
        }
        if !seeing {
            let mut place = self.blank("Place");
            place["position"] = json!([from.x, from.y + 1.7, from.z + 0.4]);
            let name = self.word("add", "camera");
            fresh.push(json!({ "Name": { "text": name }, "Place": place, "Camera": self.blank("Camera") }));
        }
        let first = self.document.fresh_id();
        let title = self.t("add.hands").to_owned();
        self.edit(&title, |state| {
            for (id, parts) in (first..).zip(fresh) {
                state.things.push(Arc::new(Thing {
                    id,
                    parent: 0,
                    parts: parts.as_object().cloned().unwrap_or_default(),
                    link: None,
                    order: Vec::new(),
                }));
            }
        });
        self.select(first);
    }

    pub(crate) fn wear(&mut self, model: Option<usize>) {
        if self.goggles.is_busy() {
            return;
        }
        if self.flat {
            let words = self.t("vr.flat");
            return self.tell(words, Mood::Bad);
        }
        if self.stage.is_none() {
            let words = self.t("render.wait");
            return self.tell(words, Mood::Bad);
        }
        self.stop();
        let model = model.and_then(|index| MODELS.get(index)).map(|model| {
            let file = crate::rendering::free_name(&self.render_folder(), &format!("{} {model}", self.scene));
            (*model, file)
        });
        let visit = Visit {
            root: self.project.root.clone(),
            slug: self.project.slug.clone(),
            scene: self.scene.clone(),
            things: self.document.state.show(),
            runtime: self.prefs.runtime.clone(),
            model,
        };
        self.goggles.alone = visit.model.is_none();
        if self.goggles.alone {
            self.stage = None;
            let words = self.t("vr.loading");
            self.tell(words, Mood::Good);
        }
        let leash = Arc::new(Leash::default());
        let (deliver, running) = channel();
        self.goggles.running = Some((running, leash.clone()));
        thread::spawn(move || {
            let (good, said, complaint) = match visit.wear(&leash) {
                Ok(outcome) => outcome,
                Err(error) => (false, String::new(), error.to_string()),
            };
            let file = visit
                .model
                .map(|(_, file)| file)
                .filter(|file| good && file.is_file());
            let words = if good && file.is_some() { said } else { complaint };
            let _ = deliver.send(Told { good, words, file });
        });
    }

    pub(crate) fn take_off(&mut self) {
        self.goggles.stop();
    }

    pub(crate) fn poll_goggles(&mut self) -> bool {
        if let Some(search) = &self.goggles.search
            && let Ok(found) = search.try_recv()
        {
            self.goggles.runtimes = found;
        }
        let Some((running, _)) = &self.goggles.running else {
            return false;
        };
        let told = match running.try_recv() {
            Ok(told) => told,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.goggles.running = None;
                self.revive();
                return true;
            }
        };
        self.goggles.running = None;
        self.revive();
        if let Some(file) = told.file {
            let spent: Value = serde_json::from_str(&told.words).unwrap_or_default();
            let [card, limit] = ["gpu", "limit"].map(|name| thrust_wire::number(&spent, name));
            let verdict = self.t(if card <= limit { "vr.fits" } else { "vr.slow" });
            self.goggles.last = format!("{verdict}: {card:.1} / {limit:.1} ms");
            self.goggles.file = Some(file);
            let words = self.goggles.last.clone();
            self.tell(words, if card <= limit { Mood::Good } else { Mood::Bad });
            return true;
        }
        for line in told.words.lines() {
            self.event(!told.good, line.to_owned());
        }
        if !told.good {
            let words = reason(&told.words).map_or("vr.failed", |key| key);
            let words = self.t(words);
            self.tell(words, Mood::Bad);
        }
        true
    }
}

fn runtimes(form: &mut Form, work: &mut Work) {
    if work.goggles.search.is_none() {
        let (deliver, search) = channel();
        thread::spawn(move || {
            let _ = deliver.send(installed());
        });
        work.goggles.search = Some(search);
    }
    let known = &work.goggles.runtimes;
    let mut names = vec![work.t("vr.usual").to_owned()];
    names.extend(known.iter().map(|(name, _)| name.clone()));
    let own = known.iter().position(|(_, path)| *path == work.prefs.runtime);
    let chosen = own.map_or(0, |index| index + 1);
    if let Some(index) = form.pick("vr.runtime", &names, chosen) {
        let path = index.checked_sub(1).and_then(|index| known.get(index));
        work.prefs.runtime = path.map(|(_, path)| path.clone()).unwrap_or_default();
    }
    form.note(work.t("vr.runtime.hint"));
}

pub(crate) fn page(form: &mut Form, work: &mut Work) {
    form.head(Icon::Goggles, work.t("vr.game"));
    let on = work.project.settings.get("vr").and_then(Value::as_bool) == Some(true);
    if form.toggle("vr.on", on) {
        work.set_project("vr", json!(!on));
    }
    form.note(work.t("vr.on.hint"));
    form.head(Icon::Play, work.t("vr.try"));
    runtimes(form, work);
    form.rest.take_top(4.0);
    let mut row = form.rest.take_top(34.0);
    let busy = work.goggles.is_busy();
    let (key, icon, act) = if busy {
        ("act.unwear", Icon::Stop, Act::TakeOff)
    } else {
        ("act.wear", Icon::Goggles, Act::Wear)
    };
    let title = work.t(key);
    let place = row.take_left(form.ui.sign_width(title) + 12.0);
    if form.ui.sign_button("vr-wear", place, icon, title, Tone::Main) {
        work.act(act);
    }
    form.rest.take_top(8.0);
    form.head(Icon::Eye, work.t("vr.peek"));
    let names = MODELS.map(str::to_owned);
    if let Some(index) = form.pick("vr.model", &names, MODELS.len())
        && !busy
    {
        work.act(Act::Peek(index));
    }
    form.note(work.t("vr.peek.hint"));
    let Some(file) = work.goggles.file.clone() else {
        return;
    };
    let last = work.goggles.last.clone();
    form.note(&last);
    let high = form.rest.h.min(130.0);
    let place = form.rest.take_top(high).take_left(high);
    if let Some(cell) = work.thumbs.get(&file) {
        form.ui.draw.thumb(place, cell);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtimes_are_read_from_the_registry_and_get_plain_names() {
        let listed = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Khronos\\OpenXR\\1\\AvailableRuntimes\r\n    \
                      D:\\Games\\SteamVR\\steamxr_win64.json    REG_DWORD    0x0\r\n";
        let found = manifests(listed);
        assert_eq!(found[0], "D:/Games/SteamVR/steamxr_win64.json");
        assert_eq!(name_of(&found[0]), "SteamVR");
        assert_eq!(name_of("/none/own.json"), "own.json");
    }

    #[test]
    fn usual_troubles_have_words() {
        assert_eq!(reason("[xr.no_headset] SteamVR runs"), Some("vr.no_headset"));
        assert_eq!(reason("[ecs.other] odd"), None);
    }
}

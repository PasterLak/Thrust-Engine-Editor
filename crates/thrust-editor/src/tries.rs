use crate::builder::quiet;
use crate::project::{Project, SCENE_END};
use crate::{home, sdk};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use thrust_core::{Error, Result};
use thrust_wire::{number, text};

const PAUSE: Duration = Duration::from_millis(100);
const MOST_PLAYERS: usize = 4;
pub const USUAL_SECONDS: u64 = 20;
const LONGEST: u64 = 600;
const SEEDS: u64 = 1_000_000;
const KEPT: &str = ".thrust/tries.json";

pub struct Plan {
    pub root: PathBuf,
    pub slug: String,
    pub scene: String,
    pub things: Value,
    pub seconds: u64,
    pub seed: u64,
}

#[derive(Default)]
pub struct Outcome {
    pub rounds: u64,
    pub played: f64,
    pub found: Vec<Value>,
}

struct Players {
    list: Vec<Child>,
    program: PathBuf,
}

impl Drop for Players {
    fn drop(&mut self) {
        for child in &mut self.list {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(&self.program);
    }
}

fn failed(what: &'static str) -> impl FnOnce(std::io::Error) -> Error {
    Error::wrap("editor.try", what)
}

pub fn any_seed() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    now.as_millis() as u64 % SEEDS
}

pub fn kept(root: &Path) -> Vec<Value> {
    let words = std::fs::read(root.join(KEPT)).unwrap_or_default();
    serde_json::from_slice(&words).unwrap_or_default()
}

fn count_players() -> usize {
    let cores = thread::available_parallelism().map_or(1, usize::from);
    (cores / 4).clamp(1, MOST_PLAYERS)
}

fn listen(pipe: impl Read, player: usize, news: &Sender<(usize, Value)>) {
    for line in BufReader::new(pipe).lines().map_while(std::io::Result::ok) {
        if let Ok(value) = serde_json::from_str(&line) {
            let _ = news.send((player, value));
        }
    }
}

impl Plan {
    fn start(&self, program: &Path, file: &Path, player: usize) -> Result<Child> {
        let mut command = Command::new(program);
        command
            .arg("--try")
            .args([&self.root, &sdk::library_of(&self.root, &self.slug)])
            .arg(file)
            .arg(self.seconds.to_string())
            .arg((self.seed + player as u64).to_string())
            .env("THRUST_EDITOR_SILENT", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        quiet(&mut command).spawn().map_err(failed("start"))
    }

    pub fn run(&self, enough: &AtomicBool, mut hear: impl FnMut(&Value)) -> Result<Outcome> {
        let library = sdk::library_of(&self.root, &self.slug);
        let is_built = library.as_os_str().is_empty() || library.is_file();
        if !sdk::has_stage() || !is_built {
            let text = "the game is not built yet, open it in the editor once";
            return Err(Error::new("editor.try", text));
        }
        let folder = self.root.join(".thrust").join("try");
        std::fs::create_dir_all(&folder).map_err(failed("folder"))?;
        let file = folder.join(format!("{}{SCENE_END}", self.scene));
        home::write(&file, self.things.to_string().as_bytes())?;
        let mut players = Players {
            list: Vec::new(),
            program: sdk::stage_copy()?,
        };
        let (deliver, news) = channel();
        let mut complaints = Vec::new();
        for player in 0..count_players() {
            let mut child = self.start(&players.program, &file, player)?;
            if let Some(pipe) = child.stdout.take() {
                let deliver = deliver.clone();
                thread::spawn(move || listen(pipe, player, &deliver));
            }
            if let Some(mut pipe) = child.stderr.take() {
                complaints.push(thread::spawn(move || {
                    let mut words = Vec::new();
                    let _ = pipe.read_to_end(&mut words);
                    String::from_utf8_lossy(&words).trim().to_owned()
                }));
            }
            players.list.push(child);
        }
        drop(deliver);
        let (mut own, mut known) = (Outcome::default(), HashSet::new());
        let mut rounds = vec![(0, 0.0); players.list.len()];
        loop {
            if enough.load(Ordering::Relaxed) {
                break;
            }
            match news.recv_timeout(PAUSE) {
                Ok((_, mut found)) if text(&found, "say") == "found" => {
                    if known.insert(text(&found, "key").to_owned()) {
                        found["scene"] = json!(self.scene);
                        hear(&found);
                        own.found.push(found);
                    }
                }
                Ok((player, told)) => {
                    rounds[player] = (number(&told, "rounds") as u64, number(&told, "played"));
                    hear(&told);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        own.rounds = rounds.iter().map(|(count, _)| count).sum();
        own.played = rounds.iter().map(|(_, played)| played).sum();
        let mut bad = false;
        if !enough.load(Ordering::Relaxed) {
            for child in &mut players.list {
                bad |= !child.wait().map_err(failed("wait"))?.success();
            }
        }
        drop(players);
        if bad {
            let mut said = complaints.into_iter().filter_map(|words| words.join().ok());
            let words = said.rfind(|words| !words.is_empty());
            return Err(Error::new(
                "editor.try",
                words.unwrap_or_else(|| "a player ended".into()),
            ));
        }
        let words = Value::Array(own.found.clone()).to_string();
        home::write(&self.root.join(KEPT), words.as_bytes())?;
        Ok(own)
    }
}

fn way(found: &Value) -> String {
    let moves = found.get("moves").and_then(Value::as_array);
    let told = moves.into_iter().flatten().map(|own| {
        let keys = own.get("keys").and_then(Value::as_array);
        let keys: Vec<_> = keys.into_iter().flatten().filter_map(Value::as_str).collect();
        let keys = if keys.is_empty() {
            "nothing".to_owned()
        } else {
            keys.join(" + ")
        };
        format!("{keys} for {:.1} s", number(own, "steps") / 60.0)
    });
    told.collect::<Vec<_>>().join(", then ")
}

pub fn report(root: &Path, scene: Option<&str>, seconds: Option<u64>, seed: Option<u64>) -> Result<String> {
    let project = Project::open(root)?;
    let scene = scene.map_or_else(|| project.scene_name(), str::to_owned);
    let path = project.scene_path(&scene);
    let words = std::fs::read(&path).map_err(Error::wrap("editor.scene", &scene))?;
    let things = serde_json::from_slice(&words).map_err(Error::wrap("editor.scene", &scene))?;
    let plan = Plan {
        root: project.root,
        slug: project.slug,
        scene,
        things,
        seconds: seconds.unwrap_or(USUAL_SECONDS).clamp(1, LONGEST),
        seed: seed.unwrap_or_else(any_seed),
    };
    let own = plan.run(&AtomicBool::new(false), |_| ())?;
    let mut out = format!(
        "{} mistakes in {} games, {:.0} minutes of play, scene {}, seed {}\n",
        own.found.len(),
        own.rounds,
        own.played / 60.0,
        plan.scene,
        plan.seed
    );
    for found in &own.found {
        out.push_str(&format!("{}\n    how: {}\n", text(found, "text"), way(found)));
        if found.get("sure") != Some(&json!(true)) {
            out.push_str("    this way did not lead to it a second time\n");
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_to_a_mistake_is_told_in_words() {
        let moves = json!([{ "steps": 90, "keys": ["Right", "D"] }, { "steps": 6, "keys": [] }]);
        let told = way(&json!({ "moves": moves }));
        assert_eq!(told, "Right + D for 1.5 s, then nothing for 0.1 s");
        assert!((1..=MOST_PLAYERS).contains(&count_players()));
    }
}

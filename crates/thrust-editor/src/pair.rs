use crate::builder::quiet;
use crate::work::{Mood, Work};
use crate::{home, sdk};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use thrust_core::{Error, Result};

const SEATS: [&str; 2] = ["host", "guest"];

enum News {
    Said(usize, String),
    Complained(String),
    Ended,
}

struct Game {
    child: Child,
    program: PathBuf,
    told: Value,
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.program);
    }
}

#[derive(Default)]
pub struct Pair {
    games: [Option<Game>; 2],
    visit: Option<Visit>,
    hear: Option<Receiver<News>>,
    warned: bool,
    met: bool,
}

struct Visit {
    root: PathBuf,
    library: PathBuf,
    file: PathBuf,
    scene: String,
    tell: Sender<News>,
}

fn listen(
    pipe: impl Read + Send + 'static,
    tell: Sender<News>,
    news: impl Fn(String) -> News + Send + 'static,
) {
    thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(std::result::Result::ok) {
            if tell.send(news(line)).is_err() {
                break;
            }
        }
    });
}

impl Visit {
    fn open(&self, seat: usize) -> Result<Game> {
        let failed = Error::wrap::<std::io::Error>("editor.pair", "start");
        let program = sdk::stage_copy()?;
        let mut command = Command::new(&program);
        command
            .args(["--together", SEATS[seat]])
            .args([&self.root, &self.library, &self.file])
            .arg(&self.scene)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = quiet(&mut command).spawn().map_err(failed)?;
        if let Some(pipe) = child.stderr.take() {
            listen(pipe, self.tell.clone(), News::Complained);
        }
        if let Some(pipe) = child.stdout.take() {
            let (tell, last) = (self.tell.clone(), self.tell.clone());
            thread::spawn(move || {
                let lines = BufReader::new(pipe).lines().map_while(std::result::Result::ok);
                for line in lines {
                    if tell.send(News::Said(seat, line)).is_err() {
                        return;
                    }
                }
                let _ = last.send(News::Ended);
            });
        }
        Ok(Game {
            child,
            program,
            told: Value::Null,
        })
    }
}

impl Pair {
    pub fn is_busy(&self) -> bool {
        self.hear.is_some()
    }

    pub fn describe(&self) -> Value {
        let told = |seat: usize| self.games[seat].as_ref().map(|game| game.told.clone());
        json!({ "busy": self.is_busy(), "host": told(0), "guest": told(1) })
    }
}

impl Work {
    pub(crate) fn play_together(&mut self) {
        if self.pair.is_busy() {
            return self.close_pair();
        }
        if self.stage.is_none() {
            let words = self.t("render.wait");
            return self.tell(words, Mood::Bad);
        }
        let mut things = self.document.state.things.iter();
        if !things.any(|thing| thing.parts.contains_key("Synced")) {
            let words = self.t("pair.none");
            return self.tell(words, Mood::Bad);
        }
        self.stop();
        let root = self.project.root.clone();
        let file = root.join(".thrust").join("together.scene.json");
        let (tell, hear) = channel();
        let visit = Visit {
            library: sdk::library_of(&root, &self.project.slug),
            scene: self.scene.clone(),
            root,
            file,
            tell,
        };
        let shown = self.document.state.show().to_string();
        let opened = home::write(&visit.file, shown.as_bytes()).and_then(|()| visit.open(0));
        match opened {
            Ok(game) => {
                self.pair = Pair {
                    games: [Some(game), None],
                    visit: Some(visit),
                    hear: Some(hear),
                    warned: false,
                    met: false,
                };
                let words = self.t("pair.opening");
                self.tell(words, Mood::Good);
            }
            Err(error) => self.event(true, error.to_string()),
        }
    }

    fn close_pair(&mut self) {
        self.pair = Pair::default();
    }

    pub(crate) fn poll_pair(&mut self) -> bool {
        let Some(hear) = &self.pair.hear else {
            return false;
        };
        let news: Vec<_> = hear.try_iter().collect();
        let any = !news.is_empty();
        for news in news {
            match news {
                News::Complained(line) => self.event(true, line),
                News::Ended => {
                    if !self.pair.met && !self.pair.warned {
                        let words = self.t("pair.trouble");
                        self.tell(words, Mood::Bad);
                    }
                    self.close_pair();
                    return true;
                }
                News::Said(seat, line) => match serde_json::from_str::<Value>(&line) {
                    Ok(told) if told.get("pair").is_some() => self.hear_pair(seat, told),
                    _ => self.event(false, line),
                },
            }
        }
        any
    }

    fn hear_pair(&mut self, seat: usize, told: Value) {
        let trouble = told["trouble"].as_str().unwrap_or_default().to_owned();
        let hosts = told["pair"] == "hosting";
        self.pair.met |= told["pair"] == "playing";
        if let Some(game) = &mut self.pair.games[seat] {
            game.told = told;
        }
        if !trouble.is_empty() && !self.pair.warned {
            self.pair.warned = true;
            let words = format!("{}: {trouble}", self.t("pair.trouble"));
            self.event(true, words.clone());
            self.tell(words, Mood::Bad);
        }
        if hosts && self.pair.games[1].is_none() {
            let opened = self.pair.visit.as_ref().map(|visit| visit.open(1));
            match opened {
                Some(Ok(game)) => self.pair.games[1] = Some(game),
                Some(Err(error)) => {
                    self.close_pair();
                    self.event(true, error.to_string());
                }
                None => {}
            }
        }
    }
}

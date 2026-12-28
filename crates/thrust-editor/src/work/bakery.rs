use super::*;
use crate::builder::quiet;
use crate::{home, sdk};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};
use thrust_core::{Error, Result};

const PAUSE: Duration = Duration::from_millis(60);
const ALMOST: f32 = 0.99;

enum News {
    Told(Value),
    Ended(std::result::Result<(), String>),
}

#[derive(Default)]
pub struct Bakery {
    running: Option<(Receiver<News>, Arc<AtomicBool>)>,
    begun: Option<Instant>,
    seconds: f32,
}

struct Batch {
    root: PathBuf,
    slug: String,
    scene: String,
    things: Value,
}

impl Bakery {
    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    pub fn share(&self) -> Option<f32> {
        let passed = self.begun?.elapsed().as_secs_f32();
        Some((passed / self.seconds.max(0.01)).min(ALMOST))
    }

    pub fn stop(&mut self) {
        if let Some((_, enough)) = self.running.take() {
            enough.store(true, Ordering::Relaxed);
        }
        self.begun = None;
    }
}

impl Drop for Bakery {
    fn drop(&mut self) {
        self.stop();
    }
}

fn listen(pipe: impl Read, news: &Sender<News>) {
    for line in BufReader::new(pipe).lines().map_while(std::io::Result::ok) {
        if let Ok(value) = serde_json::from_str(&line) {
            let _ = news.send(News::Told(value));
        }
    }
}

impl Batch {
    fn light(&self) -> PathBuf {
        self.root.join("scenes").join(format!("{}.light", self.scene))
    }

    fn bake(&self, enough: &AtomicBool, news: &Sender<News>) -> Result<()> {
        let failed = |what: &'static str| Error::wrap::<std::io::Error>("editor.bake", what);
        let folder = self.root.join(".thrust").join("bake");
        std::fs::create_dir_all(&folder).map_err(failed("folder"))?;
        let scene = folder.join(format!("{}.scene.json", self.scene));
        home::write(&scene, self.things.to_string().as_bytes())?;
        let program = sdk::stage_copy()?;
        let library = sdk::library_of(&self.root, &self.slug);
        let done = self.run(&program, [&library, &scene], (enough, news));
        let _ = std::fs::remove_file(&program);
        done
    }

    fn run(
        &self,
        program: &Path,
        [library, scene]: [&PathBuf; 2],
        (enough, news): (&AtomicBool, &Sender<News>),
    ) -> Result<()> {
        let failed = |what: &'static str| Error::wrap::<std::io::Error>("editor.bake", what);
        let mut command = Command::new(program);
        command
            .arg("--bake")
            .args([&self.root, library, scene, &sdk::cache(), &self.light()])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = quiet(&mut command).spawn().map_err(failed("start"))?;
        let told = child.stdout.take().map(|pipe| {
            let news = news.clone();
            thread::spawn(move || listen(pipe, &news))
        });
        let complained = child.stderr.take().map(|mut pipe| {
            thread::spawn(move || {
                let mut text = Vec::new();
                let _ = pipe.read_to_end(&mut text);
                String::from_utf8_lossy(&text).trim().to_owned()
            })
        });
        let status = loop {
            if enough.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(());
            }
            if let Some(status) = child.try_wait().map_err(failed("wait"))? {
                break status;
            }
            thread::sleep(PAUSE);
        };
        let _ = told.map(thread::JoinHandle::join);
        let text = complained.and_then(|text| text.join().ok()).unwrap_or_default();
        if status.success() {
            return Ok(());
        }
        let text = if text.is_empty() { status.to_string() } else { text };
        Err(Error::new("editor.bake", text))
    }
}

impl Work {
    pub(super) fn bake(&mut self) {
        if self.flat {
            let text = self.t("light.flat");
            return self.tell(text, Mood::Bad);
        }
        if self.bakery.is_busy() {
            return;
        }
        if self.running {
            self.stop();
        }
        self.note_warmth();
        let batch = Batch {
            root: self.project.root.clone(),
            slug: self.project.slug.clone(),
            scene: self.scene.clone(),
            things: self.document.state.show(),
        };
        let enough = Arc::new(AtomicBool::new(false));
        let (deliver, running) = channel();
        self.bakery.running = Some((running, enough.clone()));
        self.baked = "baking".into();
        thread::spawn(move || {
            let done = batch.bake(&enough, &deliver).map_err(|error| error.message);
            let _ = deliver.send(News::Ended(done));
        });
    }

    pub(super) fn stop_baking(&mut self) {
        self.bakery.stop();
        self.say(json!({ "do": "rebaked" }));
        self.baked.clear();
    }

    pub fn baking_now(&self) -> String {
        let words = self.t("state.baking");
        match self.bakery.share() {
            Some(share) => format!("{words} {:.0}%", share * 100.0),
            None => format!("{words}…"),
        }
    }

    pub(super) fn unbake(&mut self) {
        self.say(json!({ "do": "unbake" }));
    }

    pub(super) fn poll_bakery(&mut self) -> bool {
        let mut done = None;
        while let Some((running, _)) = &self.bakery.running {
            match running.try_recv() {
                Ok(News::Told(news)) if text(&news, "state") == "baking" => {
                    self.bakery.seconds = number(&news, "seconds") as f32;
                    self.bakery.begun = Some(Instant::now());
                }
                Ok(News::Told(news)) => done = Some(news),
                Ok(News::Ended(outcome)) => {
                    self.bakery.stop();
                    self.end_baking(outcome, done.take());
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.bakery.stop();
                    self.end_baking(Err("the process of baking has ended".into()), None);
                }
            }
        }
        if let Some(news) = done {
            self.cool(&news);
        }
        self.bakery.is_busy()
    }

    fn cool(&mut self, news: &Value) {
        self.keep_warmth();
        let words = format!(
            "{}: {:.0} s, {:.0} KB",
            self.t("light.done"),
            number(news, "seconds"),
            number(news, "bytes") / 1024.0
        );
        self.tell(words, Mood::Good);
    }

    fn end_baking(&mut self, outcome: std::result::Result<(), String>, done: Option<Value>) {
        if let Some(news) = done {
            self.cool(&news);
        }
        if let Err(problem) = outcome {
            for line in problem.lines() {
                self.event(true, line.to_owned());
            }
            let words = self.t("light.failed");
            self.tell(words, Mood::Bad);
        }
        self.baked.clear();
        self.say(json!({ "do": "rebaked" }));
    }
}

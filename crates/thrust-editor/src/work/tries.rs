use super::*;
use crate::tries::{Plan, USUAL_SECONDS, any_seed, kept};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

type Ended = std::result::Result<(u64, f64), String>;

enum News {
    Told(Value),
    Ended(Ended),
}

#[derive(Default)]
pub struct Tries {
    running: Option<(Receiver<News>, Arc<AtomicBool>)>,
    pub share: f32,
    pub found: Vec<Value>,
}

impl Tries {
    pub fn open(root: &std::path::Path) -> Self {
        Self {
            running: None,
            share: 0.0,
            found: kept(root),
        }
    }

    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    pub fn describe(&self) -> Value {
        let texts = self.found.iter().map(|own| text(own, "text"));
        json!({ "busy": self.is_busy(), "found": texts.collect::<Vec<_>>() })
    }
}

impl Drop for Tries {
    fn drop(&mut self) {
        if let Some((_, enough)) = self.running.take() {
            enough.store(true, Ordering::Relaxed);
        }
    }
}

impl Work {
    pub(super) fn try_out(&mut self) {
        if let Some((_, enough)) = &self.tries.running {
            return enough.store(true, Ordering::Relaxed);
        }
        if self.running {
            self.stop();
        }
        let plan = Plan {
            root: self.project.root.clone(),
            slug: self.project.slug.clone(),
            scene: self.scene.clone(),
            things: self.document.state.show(),
            seconds: USUAL_SECONDS,
            seed: any_seed(),
        };
        let enough = Arc::new(AtomicBool::new(false));
        let (deliver, running) = channel();
        self.tries.running = Some((running, enough.clone()));
        self.tries.share = 0.0;
        self.tries.found.clear();
        self.tell(self.t("try.begun"), Mood::Good);
        thread::spawn(move || {
            let done = plan.run(&enough, |news| {
                let _ = deliver.send(News::Told(news.clone()));
            });
            let done = done
                .map(|own| (own.rounds, own.played))
                .map_err(|error| error.message);
            let _ = deliver.send(News::Ended(done));
        });
    }

    pub(super) fn poll_tries(&mut self) -> bool {
        while let Some((running, _)) = &self.tries.running {
            match running.try_recv() {
                Ok(News::Told(news)) if text(&news, "say") == "found" => {
                    self.hear_line(Voice::Game, true, text(&news, "text"), 1);
                    self.tries.found.push(news);
                }
                Ok(News::Told(news)) => {
                    self.tries.share = self.tries.share.max(number(&news, "share") as f32);
                }
                Ok(News::Ended(done)) => self.end_tries(done),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.end_tries(Err("the players have ended".into())),
            }
        }
        self.tries.is_busy()
    }

    fn end_tries(&mut self, done: Ended) {
        self.tries.running = None;
        let (rounds, played) = match done {
            Ok(done) => done,
            Err(error) => {
                self.hear_line(Voice::Editor, true, &error, 1);
                return self.tell(error, Mood::Bad);
            }
        };
        let count = self.tries.found.len();
        let words = self
            .t("try.done")
            .replace("#g", &rounds.to_string())
            .replace("#m", &format!("{:.0}", played / 60.0))
            .replace("#f", &count.to_string());
        self.hear_line(Voice::Editor, false, &words, 1);
        if count == 0 {
            return self.tell(words, Mood::Good);
        }
        self.tell(format!("{words} {}", self.t("try.look")), Mood::Bad);
        self.act(Act::Log);
    }

    pub(super) fn replay(&mut self, index: usize) {
        let Some(own) = self.tries.found.get(index).cloned() else {
            return;
        };
        if self.stage.is_none() {
            return self.revive();
        }
        if text(&own, "scene") != self.scene {
            let words = format!("{} {}", self.t("try.scene"), text(&own, "scene"));
            return self.tell(words, Mood::Bad);
        }
        self.stop();
        self.send_scene();
        self.running = true;
        self.playing = true;
        self.through_game = true;
        self.say(json!({ "do": "replay", "moves": own.get("moves") }));
        self.tell(text(&own, "text"), Mood::Good);
    }
}

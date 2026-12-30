use crate::builder::quiet;
use crate::sdk;
use serde_json::{Value, json};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

const FRESH: Duration = Duration::from_secs(120);
use thrust_core::{Error, Result};
use thrust_wire::{ADDRESS, Link, Making, Message, TOKEN, listen};

pub struct Spare {
    coming: Receiver<Result<Stage>>,
    stage: Option<Stage>,
    doing: Option<String>,
}

impl Spare {
    pub fn poll(&mut self) -> bool {
        if self.stage.is_none() {
            self.stage = self.coming.try_recv().ok().and_then(Result::ok);
        }
        let messages = self.stage.as_mut().map(Stage::poll).unwrap_or_default();
        let mut news = false;
        for message in messages {
            if let Message::Text(message) = message
                && thrust_wire::text(&message, "say") == "doing"
            {
                self.doing = Some(thrust_wire::text(&message, "what").to_owned());
                news = true;
            }
        }
        news
    }

    pub fn is_warm(&self) -> bool {
        self.doing.as_deref() == Some("")
    }

    pub fn take(self, wait: Option<Duration>) -> Option<Stage> {
        self.stage.or_else(|| match wait {
            Some(wait) => self.coming.recv_timeout(wait).ok()?.ok(),
            None => self.coming.recv().ok()?.ok(),
        })
    }
}

pub struct Stage {
    child: Option<Child>,
    ready: bool,
    pub loose: bool,
    links: Receiver<Link>,
    link: Option<Link>,
    waiting: Vec<Making>,
    pub complaints: Receiver<(bool, String)>,
    pub started: Instant,
}

fn token() -> String {
    let part = || RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", part(), part())
}

fn is_used(program: &str) -> bool {
    let editor = program
        .split('-')
        .nth(1)
        .and_then(|word| word.parse::<u32>().ok());
    editor.is_some_and(runs)
}

#[cfg(target_os = "macos")]
fn runs(process: u32) -> bool {
    let mut asked = Command::new("/bin/kill");
    asked.args(["-0", &process.to_string()]);
    asked.stdout(Stdio::null()).stderr(Stdio::null());
    asked.status().is_ok_and(|status| status.success())
}

#[cfg(not(target_os = "macos"))]
fn runs(process: u32) -> bool {
    Path::new(&format!("/proc/{process}")).exists()
}

fn listen_to(pipe: impl Read + Send + 'static, bad: bool, tell: Sender<(bool, String)>) {
    thread::spawn(move || {
        let mut pipe = BufReader::new(pipe);
        let mut bytes = Vec::new();
        while matches!(pipe.read_until(b'\n', &mut bytes), Ok(count) if count > 0) {
            let line = String::from_utf8_lossy(&bytes).trim_end().to_owned();
            bytes.clear();
            if tell.send((bad, line)).is_err() {
                break;
            }
        }
    });
}

impl Stage {
    pub fn warm() -> Result<Self> {
        let wrap = |what: &'static str| Error::wrap::<std::io::Error>("editor.stage", what);
        let ready = !sdk::is_ready();
        let source = if ready {
            sdk::ready_stage()
        } else {
            sdk::stage_program()
        };
        let program = sdk::lasting_copy(&source).map_err(wrap("copy the stage"))?;
        for old in std::fs::read_dir(sdk::stages()).into_iter().flatten().flatten() {
            let made = old.metadata().and_then(|about| about.modified());
            let is_fresh = made.is_ok_and(|made| made.elapsed().is_ok_and(|age| age < FRESH));
            if old.path() != program && !is_fresh && !is_used(&old.file_name().to_string_lossy()) {
                let _ = std::fs::remove_file(old.path());
            }
        }
        let (listener, address) = listen()?;
        let secret = token();
        let mut command = Command::new(&program);
        command
            .arg(sdk::cache())
            .env(ADDRESS, address.to_string())
            .env(TOKEN, &secret)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(tools) = sdk::shader_tools() {
            command.env("VULKAN_SDK", tools);
        }
        let mut child = quiet(&mut command).spawn().map_err(wrap("start"))?;
        let (complain, complaints) = channel();
        if let Some(pipe) = child.stderr.take() {
            listen_to(pipe, true, complain.clone());
        }
        if let Some(pipe) = child.stdout.take() {
            listen_to(pipe, false, complain);
        }
        let (deliver, links) = channel();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                match Link::meet(stream, &secret) {
                    Ok(link) => {
                        let _ = deliver.send(link);
                        break;
                    }
                    Err(error) => eprintln!("{error}"),
                }
            }
        });
        Ok(Self {
            child: Some(child),
            ready,
            loose: false,
            links,
            link: None,
            waiting: Vec::new(),
            complaints,
            started: Instant::now(),
        })
    }

    pub fn warm_aside() -> Spare {
        let (deliver, spare) = channel();
        thread::spawn(move || {
            let _ = deliver.send(Self::warm());
        });
        Spare {
            coming: spare,
            stage: None,
            doing: None,
        }
    }

    pub fn start(spare: Option<Spare>, root: &Path, slug: &str) -> Result<Self> {
        let loose = sdk::is_loose(root);
        let ready = spare.and_then(|spare| spare.take(None));
        let ready = ready.filter(|stage| loose || !stage.ready);
        let mut stage = match ready.map(|mut stage| (stage.ended(), stage)) {
            Some((false, stage)) => stage,
            _ => Self::warm()?,
        };
        stage.started = Instant::now();
        stage.loose = loose;
        let library = if loose { PathBuf::new() } else { sdk::library(slug) };
        stage.say(json!({ "do": "open", "root": root, "library": library }));
        Ok(stage)
    }

    pub fn say(&mut self, message: Value) {
        match &self.link {
            Some(link) => link.say(message),
            None => self.waiting.push(Box::new(move || message)),
        }
    }

    pub fn say_later(&mut self, making: Making) {
        match &self.link {
            Some(link) => link.say_later(making),
            None => self.waiting.push(making),
        }
    }

    pub fn poll(&mut self) -> Vec<Message> {
        if self.link.is_none()
            && let Ok(link) = self.links.try_recv()
        {
            self.waiting.drain(..).for_each(|making| link.say_later(making));
            self.link = Some(link);
        }
        let link = self.link.iter();
        link.flat_map(|link| link.incoming.try_iter()).collect()
    }

    pub fn give_back(&self, buffer: Vec<u8>) {
        if let Some(link) = &self.link {
            link.give_back(buffer);
        }
    }

    pub fn ended(&mut self) -> bool {
        let child = self.child.as_mut();
        !child.is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    pub fn pid(&self) -> u32 {
        self.child.as_ref().map_or(0, Child::id)
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        let _ = child.kill();
        thread::spawn(move || child.wait());
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn stages_of_open_editors_are_kept() {
        assert!(is_used(&format!("stage-{}-0123abcd", std::process::id())));
        assert!(!is_used("stage-4294967295-0123abcd"));
        assert!(!is_used("notes"));
    }
}

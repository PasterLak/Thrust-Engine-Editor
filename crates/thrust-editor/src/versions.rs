mod git;
mod panel;

use crate::question::Matter;
use crate::work::{Act, Mood, Work};
pub use git::{Change, State, Version};
use git::{Git, Report};
pub use panel::show;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use thrust_core::{Error, Result};

const FRESH: f64 = 3.0;

#[derive(Clone, PartialEq, Debug)]
pub enum Sight {
    File(String),
    Version(String),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Deed {
    Look,
    Show(Sight),
    Start,
    Keep(String),
    Name(String, String),
    Restore(String),
    Discard(String),
    Branch(String),
    Go(String),
    Home(String),
    Push,
    Pull,
    Ask(Box<Deed>),
    AskBranch,
    AskHome,
    Trust,
}

#[derive(Default)]
pub struct Forms {
    pub message: String,
    pub person: [String; 2],
    pub branch: Option<String>,
    pub home: Option<String>,
}

pub struct Versions {
    orders: Sender<Deed>,
    reports: Receiver<Report>,
    pub state: Option<State>,
    pub sight: Option<Sight>,
    pub lines: Vec<String>,
    pub busy: usize,
    pub forms: Forms,
    pub seen: f64,
    looked: f64,
}

impl Versions {
    pub fn new(root: &Path) -> Result<Self> {
        let (orders, waiting) = channel::<Deed>();
        let (tell, reports) = channel();
        let git = Git::new(root);
        let work = move || {
            while let Ok(deed) = waiting.recv() {
                if tell.send(git.act(deed)).is_err() {
                    break;
                }
            }
        };
        thread::Builder::new()
            .name("versions".into())
            .spawn(work)
            .map_err(Error::wrap("editor.thread", "versions"))?;
        Ok(Self {
            orders,
            reports,
            state: None,
            sight: None,
            lines: Vec::new(),
            busy: 0,
            forms: Forms::default(),
            seen: -FRESH,
            looked: 0.0,
        })
    }

    fn order(&mut self, deed: Deed) {
        self.busy += 1;
        if self.orders.send(deed).is_err() {
            self.busy = 0;
        }
    }

    pub fn describe(&self) -> Value {
        let state = self.state.as_ref();
        json!({
            "here": state.is_some_and(|state| state.here), "busy": self.busy, "lines": self.lines.len(),
            "changes": state.map(|state| state.changes.len()), "branch": state.map(|state| &state.branch),
            "list": state.map(|state| state.versions.iter().map(|version| &version.text).collect::<Vec<_>>()),
        })
    }

    pub fn look(&mut self) {
        if self.state.is_some() {
            self.looked = 0.0;
        }
    }
}

impl Work {
    pub(crate) fn poll_versions(&mut self) {
        while let Ok(report) = self.versions.reports.try_recv() {
            self.versions.busy = self.versions.busy.saturating_sub(1);
            if let Some(state) = report.state {
                self.versions.state = Some(state);
                self.versions.looked = self.now;
            }
            if let Some(lines) = report.lines {
                self.versions.lines = lines;
            }
            match report.outcome {
                Ok(Some(key)) => {
                    let text = self.t(key);
                    self.tell(text, Mood::Good);
                    self.event(false, text.to_owned());
                }
                Ok(None) => {}
                Err(error) => {
                    let text = if error.code == git::MERGING {
                        self.t(git::MERGING).to_owned()
                    } else {
                        error.message
                    };
                    self.tell(text.clone(), Mood::Bad);
                    self.event(true, text);
                }
            }
        }
        let shown = self.now - self.versions.seen < 0.5;
        let old = self.now - self.versions.looked > FRESH;
        if self.trusted && shown && old && self.versions.busy == 0 {
            self.versions.looked = self.now;
            self.versions.order(Deed::Look);
        }
    }

    pub fn version(&mut self, deed: Deed) {
        match deed {
            Deed::Trust => {
                self.trusted = true;
                self.looking = false;
            }
            Deed::AskBranch => self.versions.forms.branch = Some(String::new()),
            Deed::AskHome => {
                let home = self.versions.state.as_ref().map(|state| state.home.clone());
                self.versions.forms.home = Some(home.unwrap_or_default());
            }
            Deed::Ask(deed) => {
                let words = if matches!(*deed, Deed::Discard(_)) {
                    ["versions.discard", "versions.discard.text"]
                } else {
                    ["versions.restore", "versions.restore.text"]
                };
                let answers = vec![
                    (self.t(words[0]).to_owned(), Some(Act::Versions(*deed))),
                    (self.t("versions.cancel").to_owned(), None),
                ];
                self.ask(Matter::Version, words, answers);
            }
            Deed::Show(sight) => {
                self.versions.sight = Some(sight.clone());
                self.versions.lines.clear();
                self.versions.order(Deed::Show(sight));
            }
            deed => {
                let writes = matches!(
                    deed,
                    Deed::Keep(_) | Deed::Restore(_) | Deed::Go(_) | Deed::Pull | Deed::Discard(_)
                );
                if writes && let Err(error) = self.calm() {
                    return self.tell(error.message, Mood::Bad);
                }
                if matches!(deed, Deed::Keep(_)) {
                    self.versions.forms.message.clear();
                }
                self.versions.order(deed);
            }
        }
    }
}

use super::*;
use crate::desk::disk::Pick;
use crate::home::{read, write_through};
use crate::project::scene_name;
use crate::question::{Answer, Matter, Question};
use crate::saver::{Outcome, alike, print_of};
use std::path::Path;
use thrust_core::Error;

const SILENT: f64 = 6.0;
const SILENT_AT_REST: f64 = 20.0;
const PATIENCE: f64 = 30.0;

#[derive(Default)]
pub struct Pulse {
    beat: u64,
    since: f64,
}

impl Work {
    pub(super) fn save_now(&mut self) {
        if self.clash && self.question.is_none() {
            self.ask_clash();
        }
        if self.ordered != self.document.changes && !self.clash {
            self.ordered = self.document.changes;
            self.saver.save(self.ordered, &self.document.state, false);
        }
    }

    pub(super) fn poll_saver(&mut self) -> Option<Error> {
        let mut failure = None;
        while let Ok(outcome) = self.saver.done.try_recv() {
            match outcome {
                Outcome::Kept(number) => {
                    self.saved = number;
                    failure = None;
                }
                Outcome::Failed(error) => {
                    self.ordered = self.saved;
                    self.changed_at = self.now + SAVE_AGAIN;
                    self.tell(error.message.clone(), Mood::Bad);
                    failure = Some(error);
                }
                Outcome::Outside => {
                    self.ordered = self.saved;
                    self.ask_clash();
                    failure = Some(Error::new("editor.clash", self.t("clash.title")));
                }
            }
        }
        failure
    }

    pub(crate) fn is_kept(&mut self) -> bool {
        self.save_now();
        self.saver.settle();
        self.poll_saver();
        !self.unsaved()
    }

    pub fn unsaved(&self) -> bool {
        self.saved != self.document.changes
    }

    fn answer(&self, key: &'static str, answer: Answer) -> (String, Option<Act>) {
        (self.t(key).to_owned(), Some(Act::Answer(answer)))
    }

    pub(crate) fn ask(
        &mut self,
        matter: Matter,
        [title, text]: [&'static str; 2],
        answers: Vec<(String, Option<Act>)>,
    ) {
        self.question = Some(Question {
            matter,
            title: self.t(title).to_owned(),
            text: self.t(text).to_owned(),
            answers,
            forced: matches!(matter, Matter::Clash | Matter::Trust),
        });
    }

    fn ask_clash(&mut self) {
        self.clash = true;
        let answers = vec![
            self.answer("clash.both", Answer::Both),
            self.answer("clash.theirs", Answer::Theirs),
            self.answer("clash.mine", Answer::Mine),
        ];
        self.ask(Matter::Clash, ["clash.title", "clash.text"], answers);
    }

    pub fn may_close(&mut self) -> bool {
        if self.abandoned {
            return true;
        }
        self.save_code();
        if !self.may_leave() || self.ask_page() {
            return false;
        }
        if self.desk.unsaved().next().is_some() {
            let words = ["unsaved.code.title", "unsaved.code.text"];
            self.question = Some(Question::of_closing(self.language, words));
            return false;
        }
        true
    }

    pub fn may_leave(&mut self) -> bool {
        if self.abandoned || self.is_kept() {
            return true;
        }
        if !self.clash {
            let words = ["unsaved.title", "unsaved.text"];
            self.question = Some(Question::of_closing(self.language, words));
        }
        false
    }

    pub(super) fn ask_page(&mut self) -> bool {
        if self.question.is_none()
            && let Some(path) = self.desk.clashed()
        {
            self.question = Some(Question::of_page(self.language, path));
            return true;
        }
        false
    }

    fn settle_page(&mut self, pick: Pick, path: &Path) {
        match self.desk.settle(path, pick, self.now) {
            Ok(Some(copy)) => {
                let name = copy.file_name().unwrap_or_default().to_string_lossy();
                let text = format!("{}: {name}", self.t("clash.code.copied"));
                self.tell(text, Mood::Good);
            }
            Ok(None) if pick != Pick::Mine => self.tell(self.t("clash.code.taken"), Mood::Good),
            Ok(None) => {}
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    fn take_theirs(&mut self) {
        if let Err(error) = self.read_theirs() {
            let text = format!("{}: {}", self.t("clash.none"), error.message);
            self.tell(text, Mood::Bad);
            if self.unsaved() {
                self.ask_clash();
            }
        }
    }

    fn read_theirs(&mut self) -> Result<()> {
        let path = self.project.scene_path(&self.scene);
        let seen = print_of(&path);
        let state = Document::open(&path)?.state;
        let (materials, _) = Self::materials_of(&self.project.root);
        self.saver = Saver::new(path, seen, &self.project.root, materials.clone())?;
        self.clash = false;
        self.edit("", |own| {
            own.things = state.things;
            own.world = state.world;
            own.materials = materials;
        });
        self.saved = self.document.changes;
        self.ordered = self.saved;
        self.check_selection();
        let text = self.t("clash.taken");
        self.tell(text, Mood::Good);
        Ok(())
    }

    fn keep_both(&mut self) {
        let free = |number: &u32| {
            let name = format!("{}_{number}", self.scene);
            !self.project.scene_path(&name).exists()
        };
        let Some(number) = (2..1000).find(free) else {
            return;
        };
        if let Err(error) = Document::open(&self.project.scene_path(&self.scene)) {
            let text = format!("{}: {}", self.t("clash.none"), error.message);
            self.tell(text, Mood::Bad);
            return self.ask_clash();
        }
        let path = self.project.scene_path(&format!("{}_{number}", self.scene));
        let text = crate::document::text_of(&path, &self.document.state);
        match write_through(&path, text.as_bytes()) {
            Ok(()) => {
                if !self.is_prefab_open() {
                    self.scenes.push(scene_name(&path));
                    self.scenes.sort();
                }
                self.take_theirs();
                let words = format!("{}: {}", self.t("clash.copied"), scene_name(&path));
                self.tell(words, Mood::Good);
            }
            Err(error) => {
                self.tell(error.message, Mood::Bad);
                self.ask_clash();
            }
        }
    }

    pub(super) fn meet_outside(&mut self, (materials, broken): Materials) {
        self.flag_materials(broken);
        if self.clash || self.unsaved() {
            return;
        }
        let own = &self.document.state.materials;
        let differs = !alike(&materials, own) && !alike(&Self::materials_of(&self.project.root).0, own);
        if differs || self.saver.is_outside() {
            self.take_theirs();
        }
    }

    pub(super) fn meet_settings(&mut self) {
        let Ok(settings) = read(&self.project.root.join("thrust.json")) else {
            return;
        };
        if settings == self.project.settings || settings.get("name").is_none() {
            return;
        }
        let differs = |name: &str| settings.get(name) != self.project.settings.get(name);
        let quality = ["quality", "reflections", "smooth"].into_iter().any(differs);
        let keys = settings.get("keys").cloned();
        text(&settings, "name").clone_into(&mut self.project.name);
        self.project.accept(settings);
        self.say(json!({ "do": "keys", "value": keys }));
        if quality && self.stage.is_some() {
            self.start_stage();
        }
    }

    pub(super) fn flag_materials(&mut self, broken: Vec<String>) {
        for name in broken {
            self.event(true, format!("{}: {name}", self.t("material.broken")));
        }
    }

    pub(super) fn hear_pulse(&mut self, message: &Value) {
        let beat = number(message, "beat") as u64;
        if beat != self.pulse.beat {
            self.pulse = Pulse {
                beat,
                since: self.now,
            };
            let hung = |question: &Question| question.matter == Matter::Hung;
            if self.question.as_ref().is_some_and(hung) {
                self.question = None;
            }
        }
    }

    pub(super) fn check_pulse(&mut self) {
        if self.stage.is_none() || self.pulse.beat == 0 {
            self.pulse = Pulse {
                beat: 0,
                since: self.now,
            };
            return;
        }
        let limit = if self.playing { SILENT } else { SILENT_AT_REST };
        if self.question.is_none() && self.now - self.pulse.since > limit {
            let answers = vec![
                self.answer("hung.restart", Answer::Restart),
                self.answer("hung.wait", Answer::Wait),
            ];
            self.ask(Matter::Hung, ["hung.title", "hung.text"], answers);
        }
    }

    pub fn is_foreign(&self) -> bool {
        !self.trusted && !crate::sdk::is_loose(&self.project.root)
    }

    pub(super) fn order(&mut self, job: Job) {
        let runs = matches!(job, Job::Export(_)) && !self.trusted;
        if runs || self.is_foreign() {
            self.building.job = None;
            if !self.looking || runs {
                self.ask_trust();
            }
            return;
        }
        self.builder.order(job);
    }

    pub(super) fn is_foreign_now(&self) -> bool {
        !self.trusted && self.looking
    }

    pub(super) fn ask_trust(&mut self) {
        let answers = vec![
            self.answer("trust.look", Answer::Look),
            self.answer("trust.open", Answer::Trust),
        ];
        self.ask(Matter::Trust, ["trust.title", "trust.text"], answers);
    }

    pub(super) fn answered(&mut self, answer: Answer) {
        match answer {
            Answer::Mine => {
                self.clash = false;
                self.ordered = self.document.changes;
                self.saver.save(self.ordered, &self.document.state, true);
            }
            Answer::Theirs => self.take_theirs(),
            Answer::Both => self.keep_both(),
            Answer::Leave => (self.abandoned, self.closing) = (true, true),
            Answer::Restart => {
                self.through_game = false;
                self.start_stage();
            }
            Answer::Wait => self.pulse.since = self.now + PATIENCE,
            Answer::Trust => {
                (self.trusted, self.looking) = (true, false);
                self.order(Job::Live);
            }
            Answer::Look => self.looking = true,
            Answer::Recover(wanted) => self.recover(wanted),
            Answer::Page(pick, path) => self.settle_page(pick, &path),
        }
    }
}

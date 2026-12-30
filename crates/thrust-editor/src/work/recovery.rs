use super::*;
use crate::journal::{Draft, Kept};
use crate::question::Question;

impl Work {
    fn draft(&self) -> Draft {
        let path = self.project.scene_path(&self.scene);
        let scene = || (self.scene.clone(), path, self.document.state.clone());
        Draft {
            scene: self.unsaved().then(scene),
            pages: self.desk.drafts(),
        }
    }

    pub(super) fn poll_journal(&mut self) -> bool {
        if let Some(trouble) = self.journal.poll() {
            let text = format!("{}: {trouble}", self.t("journal.failed"));
            self.event(true, text);
        }
        if let Some(kept) = self.journal.found() {
            if self.question.is_none() {
                self.question = Some(Question::of_journal(self.language, kept));
                return true;
            }
            return false;
        }
        let scene = if self.unsaved() { self.document.edition } else { 0 };
        if self.journal.is_due(self.now, self.desk.mark(scene)) {
            self.journal.write(self.draft());
        }
        false
    }

    pub(super) fn end_journal(&mut self) {
        let left = self.unsaved() || self.desk.unsaved().next().is_some();
        let draft = (left && !self.abandoned).then(|| self.draft());
        self.journal.finish(draft);
    }

    pub(super) fn recover(&mut self, wanted: bool) {
        if !wanted {
            return self.journal.forget();
        }
        let Some(kept) = self.journal.take() else {
            return;
        };
        if self.put_back(kept) {
            self.tell(self.t("journal.restored"), Mood::Good);
        } else {
            self.journal.put_aside();
            let folder = crate::journal::folder().join("old");
            let text = format!("{} {}", self.t("journal.kept"), folder.display());
            self.event(true, text.clone());
            self.tell(text, Mood::Bad);
        }
    }

    fn put_back(&mut self, kept: Kept) -> bool {
        let mut whole = true;
        let mut state = None;
        if let Some((name, own)) = kept.scene {
            self.open_scene(&name);
            whole = self.scene == name;
            state = Some(own).filter(|_| whole);
        }
        let (materials, bare) = (kept.materials, self.is_prefab_open());
        self.edit("", |own| {
            if let Some(state) = state {
                own.things = state.things;
                if !bare {
                    own.world = state.world;
                }
            }
            Arc::make_mut(&mut own.materials).extend(materials);
        });
        self.check_selection();
        self.desk.bring_back(kept.pages, self.now) && whole
    }

    pub(super) fn check_selection(&mut self) {
        let found = |id: &u32| self.document.state.find(*id).is_some();
        self.also = self.also.iter().copied().filter(found).collect();
        if !found(&self.selection) {
            self.select(0);
        }
    }
}

use crate::Ui;
use crate::ui::{Typing, id};
use engine_ui::Draft;
use std::hash::Hash;

impl Ui {
    pub fn retype(&mut self, name: impl Hash, text: &str, caret: usize) {
        let own = id(name);
        let mut letters = text.char_indices().map(|(place, _)| place);
        let place = letters.nth(caret).unwrap_or(text.len());
        let mut typing = match self.typing.take().filter(|typing| typing.id == own) {
            Some(typing) => typing,
            None => Typing {
                id: own,
                draft: Draft::default(),
            },
        };
        typing.draft.rewrite(text, place);
        self.typing = Some(typing);
    }

    pub fn caret_in(&self, name: impl Hash) -> Option<usize> {
        let typing = self.typing.as_ref().filter(|typing| typing.id == id(name))?;
        let draft = &typing.draft;
        Some(draft.text()[..draft.caret()].chars().count())
    }
}

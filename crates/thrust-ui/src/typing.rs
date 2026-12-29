use crate::Ui;
use crate::ui::{Typing, id};
use std::hash::Hash;

impl Ui {
    pub fn retype(&mut self, name: impl Hash, text: &str, caret: usize) {
        let own = id(name);
        let (mut past, mut ahead) = (Vec::new(), Vec::new());
        if let Some(typing) = self.typing.take().filter(|typing| typing.id == own) {
            (past, ahead) = (typing.past, typing.ahead);
            past.push((typing.text, typing.caret));
        }
        self.typing = Some(Typing {
            id: own,
            caret: caret.min(text.chars().count()),
            text: text.to_owned(),
            all: false,
            past,
            ahead,
        });
    }

    pub fn caret_in(&self, name: impl Hash) -> Option<usize> {
        let typing = self.typing.as_ref()?;
        (typing.id == id(name)).then_some(typing.caret)
    }
}

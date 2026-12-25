use crate::{Icon, Rect, Tone, Typed, Ui};
use std::hash::Hash;

impl Ui {
    pub fn search_field(
        &mut self,
        name: impl Hash + Copy,
        mut rect: Rect,
        text: &mut String,
        hint: &str,
        clear: &str,
    ) -> String {
        let leaves = self.typed_in(name).is_some()
            && self
                .pointer
                .typed
                .iter()
                .any(|stroke| stroke.typed == Typed::Escape);
        let filled = !self.typed_in(name).unwrap_or(text).is_empty();
        let cross = if filled {
            Some(rect.take_right(rect.h))
        } else {
            None
        };
        if let Some(done) = self.text_field(name, rect, text, hint) {
            *text = done;
        }
        let cleared = cross
            .is_some_and(|cross| self.icon_button((name, "clear"), cross, Icon::Cross, Tone::Plain, clear));
        if cleared || leaves {
            self.stop_typing();
            text.clear();
        }
        self.typed_in(name).unwrap_or(text).to_owned()
    }
}

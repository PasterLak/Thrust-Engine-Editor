use super::super::tree::Read;
use super::guards::{Sure, sure_all};
use super::speak::{Speaker, function};
use super::syntax::{Given, Page};
use super::words::trouble;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub part: String,
    pub name: String,
    pub count: usize,
    pub given: Vec<Option<Sure>>,
    pub line: usize,
}

pub fn key(name: &str) -> String {
    let plain = name.chars().filter(|letter| letter.is_alphanumeric());
    plain.flat_map(char::to_lowercase).collect()
}

pub(super) fn is_only_common(page: &Page) -> bool {
    page.events.is_empty()
        && page.values.iter().all(|own| own.shared)
        && !page.functions.is_empty()
        && page.functions.iter().all(|own| own.shared)
}

impl<'p> Speaker<'p> {
    pub(super) fn common(&mut self, own: &'p super::syntax::Own) -> Read<()> {
        if self.is_waiting(&own.name) {
            let text = "a shared function cannot wait, it answers at once";
            return trouble(own.line, text);
        }
        let fields = std::mem::take(&mut self.fields);
        self.hidden = fields.keys().copied().collect::<BTreeSet<_>>();
        self.in_common = true;
        let head = format!("function common.{}", function(&own.name));
        let done = self.written(own, &head, "self");
        self.hidden.clear();
        self.in_common = false;
        self.fields = fields;
        done
    }

    pub(super) fn is_free(&self, name: &str, line: usize) -> Read<()> {
        if !self.hidden.contains(name) {
            return Ok(());
        }
        let text = format!("`{name}` belongs to one thing, a shared function gets it in its brackets");
        trouble(line, text)
    }

    pub(super) fn foreign(&self, part: &str, name: &str, given: &[Given], line: usize) -> Read<String> {
        if given.iter().any(|own| own.label.is_some()) {
            let text = "write the values of a shared function in their order, without names";
            return trouble(line, text);
        }
        let mut text = format!("kit.common(\"{}\", \"{}\")(self", key(part), function(name));
        for own in given {
            text.push_str(", ");
            text.push_str(&self.expr(&own.value)?.0);
        }
        text.push(')');
        self.asked.borrow_mut().push(Asked {
            part: part.to_owned(),
            name: name.to_owned(),
            count: given.len(),
            given: sure_all(&given.iter().map(|own| &own.value).collect::<Vec<_>>()),
            line,
        });
        Ok(text)
    }
}

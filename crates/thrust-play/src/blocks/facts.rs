use super::Me;
use crate::{Name, Rulebook};
use thrust_core::{Error, EventLog, Result};

impl Me<'_> {
    pub(crate) fn book<R>(&mut self, work: impl FnOnce(&mut Rulebook, &str) -> Result<R>) -> Result<R> {
        let name = self.world.get::<Name>(self.own).map(|name| name.text.as_str());
        let mut kept = [0; 64];
        let name = name.unwrap_or_default();
        let owned;
        let name = match kept.get_mut(..name.len()) {
            Some(place) => {
                place.copy_from_slice(name.as_bytes());
                std::str::from_utf8(place).unwrap_or_default()
            }
            None => {
                owned = name.to_owned();
                &owned
            }
        };
        let book = self.world.resource_mut::<Rulebook>();
        let mut book = book.ok_or_else(|| Error::new("rules.engine", "this game has no rules"))?;
        work(&mut book, name)
    }

    fn asked<R: Default>(&mut self, work: impl FnOnce(&mut Rulebook, &str) -> Result<R>) -> R {
        self.book(work).unwrap_or_else(|error| {
            if let Some(mut log) = self.world.resource_mut::<EventLog>() {
                log.push("rules.error", error.message.to_string());
            }
            R::default()
        })
    }

    pub fn know(&mut self, fact: &str) {
        self.asked(|book, me| book.know_as(me, fact));
    }

    pub fn forget(&mut self, fact: &str) {
        self.asked(|book, me| book.forget_as(me, fact));
    }

    pub fn change_fact(&mut self, fact: &str) {
        self.asked(|book, me| book.change_as(me, fact));
    }

    pub fn is_true(&mut self, question: &str) -> bool {
        self.asked(|book, me| book.is_true_as(me, question))
    }

    pub fn count_facts(&mut self, question: &str) -> f32 {
        self.asked(|book, me| book.count_as(me, question)) as f32
    }

    pub fn find_fact(&mut self, question: &str) -> String {
        self.asked(|book, me| book.first_as(me, question))
    }

    pub fn find_facts(&mut self, question: &str) -> Vec<String> {
        self.asked(|book, me| book.find_as(me, question))
    }

    pub fn nearest_fact(&mut self, question: &str) -> String {
        let found = self.find_facts(question);
        self.nearest_of(found)
    }

    pub(crate) fn nearest_of(&self, names: Vec<String>) -> String {
        let away = |name: &String| self.away(name).filter(|away| away.is_finite());
        let nearest = names.into_iter().filter_map(|name| Some((away(&name)?, name)));
        let nearest = nearest.min_by(|one, two| one.0.total_cmp(&two.0));
        nearest.map(|(_, name)| name).unwrap_or_default()
    }

    pub fn why(&mut self, question: &str) -> String {
        self.asked(|book, me| book.why_as(me, question))
    }
}

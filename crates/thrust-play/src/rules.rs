mod doubt;
pub mod labels;
pub mod laws;
mod machine;
mod pace;
mod say;
mod scene;
mod ways;

pub use doubt::words_of;
pub use machine::{Wrong, check, placed};
pub use say::{is_plain, plain, plain_into, snake, word};
pub use ways::Related;

use crate::resource;
use machine::Machine;
use thrust_core::{Error, EventLog, Result};
use thrust_ecs::World;
use thrust_reflect::{Reflect, Registry, Value};

#[derive(Default)]
pub struct Engine(Option<Box<Machine>>);

impl Reflect for Engine {
    fn kind() -> String {
        "null".into()
    }

    fn show(&self) -> Value {
        Value::Null
    }

    fn parse(_: &Value) -> Result<Self> {
        Ok(Self::default())
    }

    fn encode(&self, _: &mut Vec<u8>) {}

    fn decode(_: &mut &[u8]) -> Result<Self> {
        Ok(Self::default())
    }

    fn adapt(_: Option<&Value>) -> Result<Self> {
        Ok(Self::default())
    }
}

pub struct Rulebook {
    pub known: Vec<String>,
    pub gone: Vec<String>,
    engine: Engine,
}
resource!(Rulebook {
    known: Vec::new(),
    gone: Vec::new(),
    engine: Engine::default(),
});

impl Rulebook {
    fn machine(&mut self) -> Result<&mut Machine> {
        if self.engine.0.is_none() {
            self.engine.0 = Some(Box::new(Machine::new("", 0, &self.known, &self.gone)?));
        }
        let machine = self.engine.0.as_deref_mut();
        machine.ok_or_else(|| Error::new("rules.engine", "the rules are not ready"))
    }

    pub fn know(&mut self, fact: &str) -> Result<()> {
        self.know_as("", fact)
    }

    pub fn know_as(&mut self, me: &str, fact: &str) -> Result<()> {
        if let Some(text) = self.machine()?.know(me, fact)? {
            self.gone.retain(|gone| *gone != text);
            self.known.push(text);
        }
        Ok(())
    }

    pub fn forget(&mut self, fact: &str) -> Result<()> {
        self.forget_as("", fact)
    }

    pub fn forget_as(&mut self, me: &str, fact: &str) -> Result<()> {
        let texts = self.machine()?.forget(me, fact)?;
        self.drop_all(texts);
        Ok(())
    }

    fn drop_all(&mut self, texts: Vec<String>) {
        for text in texts {
            match self.known.iter().position(|known| *known == text) {
                Some(at) => {
                    self.known.remove(at);
                }
                None => self.gone.push(text),
            }
        }
    }

    pub fn change(&mut self, fact: &str) -> Result<()> {
        self.change_as("", fact)
    }

    pub fn change_as(&mut self, me: &str, fact: &str) -> Result<()> {
        let texts = self.machine()?.forget_others(me, fact)?;
        self.drop_all(texts);
        self.know_as(me, fact)
    }

    pub fn is_true(&mut self, question: &str) -> Result<bool> {
        self.is_true_as("", question)
    }

    pub fn is_true_as(&mut self, me: &str, question: &str) -> Result<bool> {
        self.machine()?.is_true(me, question)
    }

    pub fn count(&mut self, question: &str) -> Result<usize> {
        self.count_as("", question)
    }

    pub fn count_as(&mut self, me: &str, question: &str) -> Result<usize> {
        self.machine()?.count(me, question)
    }

    pub fn find(&mut self, question: &str) -> Result<Vec<String>> {
        self.find_as("", question)
    }

    pub fn find_as(&mut self, me: &str, question: &str) -> Result<Vec<String>> {
        self.machine()?.find(me, question, usize::MAX)
    }

    pub fn first_as(&mut self, me: &str, question: &str) -> Result<String> {
        let found = self.machine()?.find(me, question, 1)?;
        Ok(found.into_iter().next().unwrap_or_default())
    }

    pub fn why(&mut self, question: &str) -> Result<String> {
        self.why_as("", question)
    }

    pub fn why_as(&mut self, me: &str, question: &str) -> Result<String> {
        self.machine()?.why(me, question)
    }

    pub fn has_relation(&mut self, name: &str) -> bool {
        let machine = self.engine.0.as_deref_mut();
        machine.is_some_and(|machine| machine.is_relation(name.trim()))
    }

    pub fn graph(&mut self, name: &str) -> Result<Option<Related<'_>>> {
        if self.engine.0.is_none() && self.known.is_empty() {
            return Ok(None);
        }
        self.machine()?.graph(name.trim())
    }

    pub fn settle(&mut self) -> Result<()> {
        self.engine.0.as_deref_mut().map_or(Ok(()), Machine::solve)
    }

    fn refresh(&mut self, world: &World, registry: &Registry, text: &str, edition: u64) -> Result<()> {
        let stale = |machine: &Machine| machine.edition != edition;
        let mut wrong = None;
        if self.engine.0.as_deref().is_none_or(stale) {
            if text.is_empty() && self.known.is_empty() && self.engine.0.is_none() {
                return Ok(());
            }
            let machine = match Machine::new(text, edition, &self.known, &self.gone) {
                Ok(machine) => machine,
                Err(error) => {
                    wrong = Some(error);
                    Machine::new("", edition, &self.known, &[])?
                }
            };
            self.engine.0 = Some(Box::new(machine));
        }
        let machine = self.machine()?;
        machine.look(world, registry)?;
        machine.solve()?;
        wrong.map_or(Ok(()), Err)
    }
}

pub fn broken(world: &mut World) -> Vec<(usize, String)> {
    let book = world.resource_mut::<Rulebook>();
    let found = book.and_then(|mut book| Some(book.engine.0.as_deref_mut()?.broken()));
    found.unwrap_or_default()
}

pub fn refresh(world: &mut World, registry: &Registry, text: &str, edition: u64) -> Result<()> {
    let held = world.resource_mut::<Rulebook>();
    let Some(mut book) = held.map(|mut held| std::mem::take(&mut *held)) else {
        return Ok(());
    };
    let done = book.refresh(world, registry, text, edition);
    let hints = book.engine.0.as_mut().map(|machine| &mut machine.doubt.hints);
    if let Some(hints) = hints.filter(|hints| !hints.is_empty())
        && let Some(mut log) = world.resource_mut::<EventLog>()
    {
        for hint in hints.drain(..) {
            log.push("rules.hint", hint);
        }
    }
    world.insert_resource(book);
    done
}

#[cfg(test)]
mod tests;

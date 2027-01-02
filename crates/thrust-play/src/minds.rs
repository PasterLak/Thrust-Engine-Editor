mod actor;
mod cache;
#[cfg(test)]
mod tests;
mod uses;
mod words;

use crate::blocks::{Me, indexed};
use crate::{part, rules};
use actor::Actor;
pub(crate) use cache::Cache;
use thrust_core::{EventLog, QuickMap, QuickSet, Result};
use thrust_ecs::{Entity, World};
use thrust_minds::{Formula, LEVELS, Mind as Plan, State, read};
use thrust_reflect::Registry;
pub use uses::used;
pub use words::{DEEDS, Lines, QUESTIONS, Wanted, own_deeds};

pub struct Mind {
    pub plan: String,
    pub doing: String,
    pub given: Vec<String>,
    pub answer: u32,
    pub memory: Vec<u32>,
}
part!(Mind {
    plan: String::new(),
    doing: String::new(),
    given: Vec::new(),
    answer: 0,
    memory: Vec::new(),
});

pub const BUSY: u32 = 0;
pub const DONE: u32 = 1;
pub const FAILED: u32 = 2;

impl Mind {
    pub fn think(&mut self, mind: &str) {
        if self.plan != mind {
            *self = Self {
                plan: mind.to_owned(),
                ..Self::default()
            };
        }
    }

    pub fn is_doing(&self, deed: &str) -> bool {
        !deed.is_empty() && self.doing == deed
    }

    pub fn end(&mut self, good: bool) {
        self.answer = if good { DONE } else { FAILED };
    }

    fn state(&self) -> State {
        let mut state = State::default();
        if self.memory.len() == LEVELS + 2 {
            state.0.copy_from_slice(&self.memory);
        }
        state
    }
}

pub struct Formulas {
    pub values: Vec<String>,
}
part!(Formulas { values: Vec::new() });

pub fn check(texts: &[&str]) -> Option<rules::Wrong> {
    let mut known: QuickSet<String> = QuickSet::default();
    let texts = match uses::woven(texts) {
        Ok(texts) => texts,
        Err(wrong) => return Some(wrong),
    };
    for (file, text) in texts.iter().enumerate() {
        let found = match read(text) {
            Ok(found) => found,
            Err(error) => {
                let (line, text) = rules::placed(&error);
                return Some(rules::Wrong { file, line, text });
            }
        };
        for mind in found {
            if known.contains(&mind.name) {
                let text = format!("another file has a mind {} too", mind.name);
                return Some(rules::Wrong { file, line: 1, text });
            }
            known.insert(mind.name);
        }
    }
    None
}

#[derive(Default)]
pub struct Minds {
    plans: QuickMap<String, Plan>,
    links: QuickMap<String, Option<(String, Formula)>>,
    cache: Cache,
    told: QuickSet<String>,
}

fn link(text: &str) -> Result<(String, Formula)> {
    let wrong = || thrust_core::Error::new("minds.link", format!("write Part.value = formula, not `{text}`"));
    let (goal, formula) = text.split_once('=').ok_or_else(wrong)?;
    if goal.trim().is_empty() || goal.ends_with(['<', '>', '!']) || formula.starts_with('=') {
        return Err(wrong());
    }
    Ok((goal.trim().to_owned(), Formula::read(formula)?))
}

impl Minds {
    pub fn take(&mut self, texts: &[&str]) {
        let texts = uses::woven(texts).unwrap_or_default();
        let minds = texts.iter().filter_map(|text| read(text).ok()).flatten();
        self.plans = minds.map(|mind| (mind.name.clone(), mind)).collect();
        self.told.clear();
    }

    pub fn names_changed(&mut self) {
        self.cache.forget();
        self.told.clear();
    }

    fn tell(&mut self, world: &mut World, name: &str, text: &str) {
        let text = format!("{name}: {text}");
        if self.told.contains(&text) {
            return;
        }
        if let Some(mut log) = world.resource_mut::<EventLog>() {
            log.push("minds.error", text.clone());
        }
        self.told.insert(text);
    }

    pub fn think(&mut self, world: &mut World, registry: &Registry) -> Result<()> {
        let mut query = world.query::<(Entity, &Mind), thrust_ecs::Without<crate::Elsewhere>>()?;
        let mine = query.on(world)?;
        let mine: Vec<_> = mine.iter().map(|(entity, _)| entity).collect();
        if mine.is_empty() {
            return Ok(());
        }
        self.cache.begin();
        indexed(world, |world| {
            mine.into_iter()
                .for_each(|entity| self.decide(world, registry, entity));
        });
        Ok(())
    }

    fn decide(&mut self, world: &mut World, registry: &Registry, entity: Entity) {
        {
            let own = world.get_mut::<Mind>(entity);
            let Some(mut mind) = own.map(|mut own| std::mem::take(&mut *own)) else {
                return;
            };
            if mind.plan.is_empty() {
                if let Some(mut own) = world.get_mut::<Mind>(entity) {
                    *own = mind;
                }
                return;
            }
            let Some(plan) = self.plans.get(&mind.plan) else {
                let text = "there is no mind with this name in minds/";
                let name = mind.plan.clone();
                if let Some(mut own) = world.get_mut::<Mind>(entity) {
                    *own = mind;
                }
                self.tell(world, &name, text);
                return;
            };
            let mut state = mind.state();
            let me = Me::new(world, entity, &[], [false; 2]);
            let delta = me.delta;
            let mut actor = Actor {
                me,
                registry,
                cache: &mut self.cache,
                mind: &mut mind,
            };
            let done = plan.step(&mut state, delta, &mut actor);
            let gone = actor.me.gone;
            mind.memory.clear();
            mind.memory.extend_from_slice(&state.0);
            let name = done.is_err().then(|| mind.plan.clone());
            if gone {
                world.despawn(entity);
            } else if let Some(mut own) = world.get_mut::<Mind>(entity) {
                *own = mind;
            }
            if let (Err(error), Some(name)) = (done, name) {
                self.tell(world, &name, &error.message);
            }
        }
    }

    pub fn link(&mut self, world: &mut World, registry: &Registry) -> Result<()> {
        let mut query = world.query::<(Entity, &Formulas), thrust_ecs::Without<crate::Elsewhere>>()?;
        let mine = query.on(world)?;
        let mine: Vec<_> = mine
            .iter()
            .map(|(entity, own)| (entity, own.values.len()))
            .collect();
        if mine.is_empty() {
            return Ok(());
        }
        self.cache.begin();
        indexed(world, |world| self.link_all(world, registry, mine));
        Ok(())
    }

    fn link_all(&mut self, world: &mut World, registry: &Registry, mine: Vec<(Entity, usize)>) {
        let mut text = String::new();
        for (entity, count) in mine {
            for index in 0..count {
                let own = world.get::<Formulas>(entity);
                let Some(line) = own.and_then(|own| own.values.get(index)) else {
                    break;
                };
                line.clone_into(&mut text);
                if text.trim().is_empty() {
                    continue;
                }
                if !self.links.contains_key(&text) {
                    let found = link(&text);
                    if let Err(error) = &found {
                        self.tell(world, &text, &error.message);
                    }
                    self.links.insert(text.clone(), found.ok());
                }
                let Some(Some((goal, formula))) = self.links.get(&text) else {
                    continue;
                };
                let mut actor = Actor {
                    me: Me::new(world, entity, &[], [false; 2]),
                    registry,
                    cache: &mut self.cache,
                    mind: &mut Mind::default(),
                };
                let done = formula.value(&mut actor);
                let done = done.and_then(|value| actor.give(goal, value));
                if let Err(error) = done {
                    self.tell(world, &text, &error.message);
                }
            }
        }
    }
}

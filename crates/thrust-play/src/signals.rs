mod deeds;

use crate::blocks::Me;
use crate::{Controls, Name, Press, Radio, Touches, described, part};
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_reflect::{Registry, reflect};

pub const OTHER: &str = "@other";
pub const STAY: &str = "open";
const MOST_WAITING: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum When {
    Start,
    Click,
    Touch,
    Leave,
    Hear,
    Press,
    Every,
}
reflect!(
    enum When {
        Start,
        Click,
        Touch,
        Leave,
        Hear,
        Press,
        Every,
    }
);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Deed {
    Show,
    Hide,
    Switch,
    Remove,
    Copy,
    Animate,
    Gesture,
    Halt,
    Sound,
    Tell,
    Set,
    Push,
    Scene,
    Open,
    Close,
    Save,
    Load,
    Rebind,
    Quit,
}
reflect!(
    enum Deed {
        Show,
        Hide,
        Switch,
        Remove,
        Copy,
        Animate,
        Gesture,
        Halt,
        Sound,
        Tell,
        Set,
        Push,
        Scene,
        Open,
        Close,
        Save,
        Load,
        Rebind,
        Quit,
    }
);

#[derive(Clone, PartialEq, Debug)]
pub struct Signal {
    pub when: When,
    pub of: String,
    pub does: Deed,
    pub to: String,
    pub what: String,
    pub wait: f32,
    pub once: bool,
}
described!(Signal {
    when: When::Click,
    of: String::new(),
    does: Deed::Switch,
    to: String::new(),
    what: String::new(),
    wait: 0.0,
    once: false
});

#[derive(Clone, PartialEq, Debug)]
pub struct Due {
    pub index: u32,
    pub left: f32,
    pub other: Option<Entity>,
}
described!(Due {
    index: 0,
    left: 0.0,
    other: None
});

pub struct Signals {
    pub list: Vec<Signal>,
    pub begun: bool,
    pub due: Vec<Due>,
    pub ticks: Vec<f32>,
    pub spent: Vec<u32>,
}
part!(Signals {
    list: Vec::new(),
    begun: false,
    due: Vec::new(),
    ticks: Vec::new(),
    spent: Vec::new(),
});

fn name_of(world: &World, entity: Entity) -> &str {
    world.get::<Name>(entity).map_or("", |name| name.text.as_str())
}

impl Signal {
    fn heard(&self, world: &mut World, own: Entity, clicks: bool) -> Vec<Option<Entity>> {
        let once = |yes: bool| if yes { vec![None] } else { Vec::new() };
        match self.when {
            When::Click => match world.get::<Press>(own) {
                Some(press) => once(press.clicked),
                None => once(Me::new(world, own, &[], [false; 2]).clicked()),
            },
            _ if clicks => Vec::new(),
            When::Touch | When::Leave => {
                let Some(touches) = world.resource::<Touches>() else {
                    return Vec::new();
                };
                let list = if self.when == When::Touch {
                    &touches.list
                } else {
                    &touches.ended
                };
                let others = list.iter().filter_map(|touch| touch.other(own));
                let wanted = |other: &Entity| self.of.is_empty() || crate::is_meant(world, *other, &self.of);
                others.filter(wanted).map(Some).collect()
            }
            When::Hear => {
                let radio = world.resource::<Radio>();
                once(radio.is_some_and(|radio| radio.heard(&self.of)))
            }
            When::Press => {
                let controls = world.resource::<Controls>();
                once(controls.is_some_and(|controls| controls.did(&self.of)))
            }
            When::Start | When::Every => Vec::new(),
        }
    }

    fn pace(&self) -> f32 {
        self.of
            .trim()
            .replace(',', ".")
            .parse()
            .unwrap_or(1.0_f32)
            .max(0.02)
    }
}

fn own_step(world: &mut World, registry: &Registry, own: Entity, delta: f32, clicks: bool) -> Option<()> {
    let list = world.get::<Signals>(own)?.list.clone();
    let mut fresh = Vec::new();
    for (index, signal) in list.iter().enumerate() {
        let heard = signal.heard(world, own, clicks).into_iter();
        fresh.extend(heard.map(|other| (index, other)));
    }
    let mut ready = Vec::new();
    {
        let mut state = world.get_mut::<Signals>(own)?;
        if !clicks {
            state.ticks.resize(list.len(), 0.0);
            let begins = !std::mem::replace(&mut state.begun, true);
            for (index, signal) in list.iter().enumerate() {
                if signal.when == When::Every {
                    state.ticks[index] += delta;
                    if state.ticks[index] + 1e-4 >= signal.pace() {
                        state.ticks[index] = (state.ticks[index] - signal.pace()).clamp(0.0, delta);
                        fresh.push((index, None));
                    }
                }
                if begins && signal.when == When::Start {
                    fresh.push((index, None));
                }
            }
            for due in &mut state.due {
                due.left -= delta;
            }
            let over = state.due.extract_if(.., |due| due.left <= 1e-4);
            ready.extend(over.map(|due| (due.index as usize, due.other)));
        }
        for (index, other) in fresh {
            let signal = &list[index];
            if signal.once {
                if state.spent.contains(&(index as u32)) {
                    continue;
                }
                state.spent.push(index as u32);
            }
            if signal.wait <= 0.0 {
                ready.push((index, other));
            } else if state.due.len() < MOST_WAITING {
                state.due.push(Due {
                    index: index as u32,
                    left: signal.wait,
                    other,
                });
            }
        }
    }
    for (index, other) in ready {
        if let Some(signal) = list.get(index) {
            deeds::perform(world, registry, own, other, signal);
        }
    }
    Some(())
}

pub fn play_signals(world: &mut World, registry: &Registry, delta: f32, clicks: bool) -> Result<()> {
    let mut query = world.query::<(Entity, &Signals), ()>()?;
    let wired = query.on(world)?;
    let wired: Vec<_> = wired
        .iter()
        .filter(|(_, signals)| !signals.list.is_empty())
        .map(|(entity, _)| entity)
        .collect();
    for entity in wired {
        own_step(world, registry, entity, delta, clicks);
    }
    Ok(())
}

#[cfg(test)]
mod tests;

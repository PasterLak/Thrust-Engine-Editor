mod deeds;

use crate::blocks::{Me, indexed, look};
use crate::seek::{look_up, plain, recalled};
use crate::{
    Bar, Choice, Controls, Drag, Field, Holder, Name, Press, Radio, Tip, Toggle, Touches, described, part,
};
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
    Change,
    Over,
    Out,
    Drop,
    Becomes,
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
        Change,
        Over,
        Out,
        Drop,
        Becomes,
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
    Flip,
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
        Flip,
    }
);

#[derive(Clone, PartialEq, Debug)]
pub struct Signal {
    pub when: When,
    pub of: String,
    pub does: Deed,
    pub to: String,
    pub what: String,
    pub only: String,
    pub wait: f32,
    pub once: bool,
}
described!(Signal {
    when: When::Click,
    of: String::new(),
    does: Deed::Switch,
    to: String::new(),
    what: String::new(),
    only: String::new(),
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

fn filled(world: &World, registry: &Registry, words: &str) -> String {
    let mut out = words.to_owned();
    for name in crate::asked(words) {
        let value = look_up(world, registry, name).or_else(|| recalled(world, name));
        if let Some(value) = value {
            out = out.replace(&format!("{{{name}}}"), &plain(&value));
        }
    }
    out
}

impl Signal {
    fn heard(
        &self,
        world: &mut World,
        registry: &Registry,
        (own, was): (Entity, bool),
        clicks: bool,
    ) -> Vec<Option<Entity>> {
        let once = |yes: bool| if yes { vec![None] } else { Vec::new() };
        match self.when {
            When::Click => match world.get::<Press>(own) {
                Some(press) => once(press.clicked),
                None => once(Me::fresh(world, own).clicked()),
            },
            When::Change => once(has_changed(world, own)),
            When::Over => once(!was && is_over(world, own)),
            When::Out => once(was && !is_over(world, own)),
            When::Drop => {
                let got = world.get::<Holder>(own).and_then(|holder| holder.got);
                let wanted = |other: &Entity| {
                    let kind = world.get::<Drag>(*other).map_or("", |drag| drag.kind.as_str());
                    self.of.is_empty()
                        || crate::is_meant(world, *other, &self.of)
                        || kind.eq_ignore_ascii_case(self.of.trim())
                };
                got.filter(wanted).map(Some).into_iter().collect()
            }
            When::Becomes => once(!was && crate::seek::holds(world, registry, own, &self.of)),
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

fn has_changed(world: &World, own: Entity) -> bool {
    world.get::<Toggle>(own).is_some_and(|own| own.changed)
        || world.get::<Choice>(own).is_some_and(|own| own.changed)
        || world.get::<Bar>(own).is_some_and(|own| own.changed)
        || world.get::<Field>(own).is_some_and(|own| own.done)
}

fn is_over(world: &mut World, own: Entity) -> bool {
    let over = [
        world.get::<Press>(own).map(|own| own.over),
        world.get::<Bar>(own).filter(|own| own.slides).map(|own| own.over),
        world.get::<Field>(own).map(|own| own.over),
        world.get::<Holder>(own).map(|own| own.over),
        world.get::<Tip>(own).map(|own| own.over),
    ];
    if over.iter().any(Option::is_some) {
        return over.contains(&Some(true));
    }
    Me::fresh(world, own).mouse_on("pointed at")
}

fn own_step(world: &mut World, registry: &Registry, own: Entity, delta: f32, clicks: bool) -> Option<()> {
    let list = world.get::<Signals>(own)?.list.clone();
    let mut fresh = Vec::new();
    let ticks = world.get::<Signals>(own)?.ticks.clone();
    let mut states = Vec::new();
    for (index, signal) in list.iter().enumerate() {
        let was = ticks.get(index).is_some_and(|tick| *tick > 0.5);
        let heard = signal.heard(world, registry, (own, was), clicks).into_iter();
        fresh.extend(heard.map(|other| (index, other)));
        let state = match signal.when {
            When::Over | When::Out => is_over(world, own),
            When::Becomes => crate::seek::holds(world, registry, own, &signal.of),
            _ => continue,
        };
        states.push((index, state));
    }
    fresh.retain(|(index, _)| {
        let only = list[*index].only.trim();
        only.is_empty() || crate::seek::holds(world, registry, own, only)
    });
    let mut ready = Vec::new();
    {
        let mut state = world.get_mut::<Signals>(own)?;
        state.ticks.resize(list.len(), 0.0);
        for (index, yes) in states {
            state.ticks[index] = f32::from(u8::from(yes));
        }
        if !clicks {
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
            let mut signal = signal.clone();
            signal.what = filled(world, registry, &signal.what);
            let signal = &signal;
            deeds::perform(world, registry, own, other, signal);
            look(world);
        }
    }
    Some(())
}

pub fn play_signals(world: &mut World, registry: &Registry, delta: f32, clicks: bool) -> Result<()> {
    let mut query = world.query::<(Entity, &Signals), ()>()?;
    let wired = query.on(world)?;
    let mut wired: Vec<_> = wired
        .iter()
        .filter(|(_, signals)| !signals.list.is_empty())
        .map(|(entity, _)| entity)
        .collect();
    crate::multiplayer::here(world, &mut wired);
    if wired.is_empty() {
        return Ok(());
    }
    indexed(world, |world| {
        for entity in wired {
            own_step(world, registry, entity, delta, clicks);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests;

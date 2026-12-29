use super::{Deed, OTHER, STAY, Signal, Signals, name_of};
use crate::blocks::Me;
use crate::lua::slots::find_part;
use crate::seek::{alike, is_yes, look_up, value_of, variable, write_back};
use crate::{
    Binds, Body, Level, Look, Menu, Place, Screen, Sound, Sprite, Text, Thing, Toggle, Track, Walker,
};
use thrust_core::EventLog;
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
use thrust_reflect::{Registry, Value};

fn family(world: &World, top: Entity) -> Vec<Entity> {
    let mut found = vec![top];
    let mut next = 0;
    while let Some(entity) = found.get(next).copied() {
        next += 1;
        let id = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
        if id != 0 {
            let inside = |one: &Entity| world.get::<Thing>(*one).is_some_and(|thing| thing.parent == id);
            let children: Vec<_> = world.entities().filter(inside).collect();
            found.extend(children.into_iter().filter(|child| *child != entity));
        }
    }
    found
}

fn around(world: &World, own: Entity) -> Vec<Entity> {
    let mut path = vec![own];
    while let Some(Thing { parent, .. }) = path.last().and_then(|last| world.get::<Thing>(*last)) {
        let is_parent = |one: &Entity| world.get::<Thing>(*one).is_some_and(|thing| thing.id == *parent);
        let found = world.entities().find(is_parent).filter(|_| *parent != 0);
        match found.filter(|found| !path.contains(found)) {
            Some(found) => path.push(found),
            None => break,
        }
    }
    path
}

fn close(world: &mut World, list: Vec<Entity>) {
    for entity in list {
        if let Some(mut menu) = world.get_mut::<Menu>(entity) {
            menu.open = false;
        }
    }
}

fn hidden(world: &World, list: &[Entity]) -> Option<bool> {
    list.iter().find_map(|entity| {
        let look = world.get::<Look>(*entity).map(|look| look.hidden);
        let sprite = world.get::<Sprite>(*entity).map(|sprite| sprite.hidden);
        look.or(sprite)
            .or(world.get::<Text>(*entity).map(|text| text.hidden))
    })
}

fn complain(world: &mut World, own: Entity, words: &str) {
    let text = format!("{}: {words}", name_of(world, own));
    if let Some(mut log) = world.resource_mut::<EventLog>() {
        log.push("signal.fault", &text);
    }
}

fn next_value(old: Option<Value>, sign: char, words: &str) -> Option<Value> {
    let given = value_of(words);
    if sign == '=' {
        return Some(match (&old, given.as_f64()) {
            (Some(Value::String(_)), _) => words.trim().into(),
            (Some(Value::Number(old)), Some(number)) if !old.is_f64() => (number.round() as i64).into(),
            _ => given,
        });
    }
    let whole = old.as_ref().is_some_and(|old| old.is_i64() || old.is_u64());
    let (old, given) = (old?.as_f64()?, given.as_f64()?);
    let next = match sign {
        '+' => old + given,
        '-' => old - given,
        _ => old * given,
    };
    Some(if whole {
        (next.round() as i64).into()
    } else {
        next.into()
    })
}

pub(super) fn set(world: &mut World, registry: &Registry, target: Entity, what: &str) -> Option<()> {
    let place = what.find(['=', '+', '-', '*'])?;
    let (path, rest) = what.split_at(place);
    let sign = rest.chars().next()?;
    let words = rest[1..].trim_start_matches('=');
    let own = |name: &str, value: Value| Value::Object([(name.to_owned(), value)].into_iter().collect());
    match path.trim().split_once('.') {
        Some((part, field)) => {
            let kind = registry.find_component(part.trim()).ok()?;
            let field = field.trim();
            let old = (kind.pick)(world, target, &[field]);
            let value = next_value(Some(old?), sign, words)?;
            (kind.patch)(world, target, &own(field, value)).ok()
        }
        None => {
            let name = variable(path);
            let old = look_up(world, registry, &name);
            let old = old.or_else(|| (sign != '=').then(|| 0.0.into()));
            let value = next_value(old, sign, words)?;
            write_back(world, registry, &name, &value)
        }
    }
}

fn flip(world: &mut World, registry: &Registry, target: Entity, what: &str) -> Option<()> {
    if what.is_empty() {
        world.get_mut::<Toggle>(target)?.flip = true;
        return Some(());
    }
    let turned = |old: Option<Value>| Value::from(!old.as_ref().is_some_and(is_yes));
    let Some((part, field)) = what.split_once('.') else {
        let old = look_up(world, registry, what);
        return write_back(world, registry, what, &turned(old));
    };
    let kind = find_part(registry, part.trim()).ok()?;
    let field = field.trim();
    let old = (kind.pick)(world, target, &[field])?;
    let value = alike(Some(&old), &turned(Some(old.clone())));
    let own = Value::Object([(field.to_owned(), value)].into_iter().collect());
    (kind.patch)(world, target, &own).ok()
}

fn numbers(words: &str) -> Vec3 {
    let split = words.split(|letter: char| letter.is_whitespace() || letter == ';');
    let mut found = split.filter_map(|word| word.trim_matches(',').replace(',', ".").parse::<f32>().ok());
    let mut next = || found.next().unwrap_or(0.0);
    Vec3::new(next(), next(), next())
}

fn copy(world: &mut World, registry: &Registry, from: Entity, own: Entity) {
    let at = Me::new(world, own, &[], [false; 2]).spot();
    let Ok(twin) = world.spawn((Thing::default(),)) else {
        return;
    };
    for kind in registry.components().iter().filter(|kind| kind.name != "Thing") {
        if let Some(value) = (kind.pick)(world, from, &[]) {
            let _ = (kind.patch)(world, twin, &value);
        }
    }
    if let Some(mut signals) = world.get_mut::<Signals>(twin) {
        signals.due.clear();
    }
    if let Some(mut radio) = world.resource_mut::<crate::Radio>() {
        radio.copy(twin);
    }
    if let (Some(mut place), Some(at)) = (world.get_mut::<Place>(twin), at) {
        place.position = at;
    }
    if let Some(at) = at {
        if let Some(mut track) = world.get_mut::<Track>(twin)
            && let Some(home) = track.home.first_mut()
        {
            *home = at;
        }
        if let Some(mut walker) = world.get_mut::<Walker>(twin) {
            walker.home.clear();
        }
    }
    show(world, twin, false);
}

fn show(world: &mut World, entity: Entity, hidden: bool) {
    Me::new(world, entity, &[], [false; 2]).hide(hidden);
}

fn on_target(world: &mut World, registry: &Registry, own: Entity, target: Entity, signal: &Signal) {
    let what = signal.what.trim();
    let mut me = Me::new(world, target, &[], [false; 2]);
    match signal.does {
        Deed::Show | Deed::Hide | Deed::Switch => {
            let list = family(world, target);
            let hide = match signal.does {
                Deed::Show => false,
                Deed::Hide => true,
                _ => hidden(world, &list) == Some(false),
            };
            list.into_iter().for_each(|entity| show(world, entity, hide));
        }
        Deed::Remove => {
            for entity in family(world, target) {
                world.despawn(entity);
            }
        }
        Deed::Animate => {
            if let Some(mut track) = world.get_mut::<Track>(target) {
                track.start();
            } else if world.get::<Screen>(target).is_some() {
                Me::new(world, target, &[], [false; 2]).start_film();
            } else if !what.is_empty() {
                me = Me::new(world, target, &[], [false; 2]);
                me.act_once(what);
            }
        }
        Deed::Gesture => me.act_over_once(what),
        Deed::Halt => {
            me.stop_track();
            me.quiet();
            me.stop_film();
        }
        Deed::Sound if what.is_empty() => {
            if let Some(mut sound) = world.get_mut::<Sound>(target) {
                sound.start();
            }
        }
        Deed::Sound => me.sound(what),
        Deed::Set => {
            if set(world, registry, target, what).is_none() {
                complain(world, own, &format!("cannot set \"{what}\""));
            }
        }
        Deed::Push => {
            let push = numbers(what);
            if let Some(mut body) = world.get_mut::<Body>(target) {
                body.velocity += push;
            }
        }
        Deed::Flip => {
            if flip(world, registry, target, what).is_none() {
                complain(world, own, &format!("cannot turn over \"{what}\""));
            }
        }
        Deed::Copy => copy(world, registry, target, own),
        Deed::Open => {
            if let Some(mut menu) = world.get_mut::<Menu>(target) {
                menu.open = what == STAY || !menu.open;
            }
        }
        Deed::Close => close(world, vec![target]),
        Deed::Tell | Deed::Scene | Deed::Save | Deed::Load | Deed::Rebind | Deed::Quit => {}
    }
}

pub(super) fn perform(
    world: &mut World,
    registry: &Registry,
    own: Entity,
    other: Option<Entity>,
    signal: &Signal,
) {
    let what = signal.what.trim();
    match signal.does {
        Deed::Tell => return Me::new(world, own, &[], [false; 2]).send(what),
        Deed::Scene => {
            if let Some(mut level) = world.resource_mut::<Level>() {
                level.next = if what.is_empty() {
                    level.name.clone()
                } else {
                    what.to_owned()
                };
            }
            return;
        }
        Deed::Save => return Me::new(world, own, &[], [false; 2]).save_game(what),
        Deed::Load => return Me::new(world, own, &[], [false; 2]).load_game(what),
        Deed::Rebind => {
            if let Some(mut binds) = world.resource_mut::<Binds>().filter(|_| !what.is_empty()) {
                binds.wait_for(what);
            }
            return;
        }
        Deed::Close if signal.to.is_empty() => {
            let list = around(world, own);
            return close(world, list);
        }
        Deed::Quit => {
            if let Some(mut level) = world.resource_mut::<Level>() {
                level.quit = true;
            }
            return;
        }
        _ => {}
    }
    let targets: Vec<_> = match signal.to.as_str() {
        "" => vec![own],
        OTHER => other.into_iter().collect(),
        name => world
            .entities()
            .filter(|entity| crate::is_exactly(world, *entity, name))
            .collect(),
    };
    if targets.is_empty() && signal.to != OTHER {
        complain(world, own, &format!("there is no \"{}\"", signal.to));
    }
    for target in targets {
        if world.contains(target) {
            on_target(world, registry, own, target, signal);
        }
    }
}

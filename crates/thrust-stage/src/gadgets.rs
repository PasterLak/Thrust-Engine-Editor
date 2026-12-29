use crate::eye::Known;
use crate::session::Session;
use crate::widgets::{above, all};
use std::collections::HashMap;
use thrust_core::Result;
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::blocks::Me;
use thrust_play::seek::{is_yes, look_up, plain, write_back};
use thrust_play::{
    Bar, Button, Choice, Clock, Controls, Drag, Each, Feel, Holder, Place, Press, Rows, Sprite, Text, Thing,
    Tip, Toggle, Widgets,
};
use thrust_reflect::Value;

pub(crate) const COPIES: u32 = 0xC000_0000;
const TICK: f32 = 1.0 / 60.0;

pub fn is_copy(id: u32) -> bool {
    id >= COPIES
}

pub(crate) fn family(world: &World, top: Entity) -> Vec<Entity> {
    let mut inside: HashMap<u32, Vec<Entity>> = HashMap::new();
    for entity in world.entities() {
        if let Some(thing) = world.get::<Thing>(entity).filter(|thing| thing.parent != 0) {
            inside.entry(thing.parent).or_default().push(entity);
        }
    }
    let mut found = vec![top];
    let mut next = 0;
    while let Some(entity) = found.get(next).copied() {
        next += 1;
        let id = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
        found.extend(inside.remove(&id).filter(|_| id != 0).into_iter().flatten());
    }
    found
}

pub fn pattern_of(world: &World, list: Entity) -> Option<Entity> {
    let id = world.get::<Thing>(list)?.id;
    let inside = world.entities().filter_map(|entity| {
        let thing = world.get::<Thing>(entity)?;
        let own = thing.parent == id && id != 0 && !is_copy(thing.id);
        own.then_some((thing.id, entity))
    });
    inside.min_by_key(|(id, _)| *id).map(|(_, entity)| entity)
}

pub fn patterns(world: &mut World) -> Result<Vec<Entity>> {
    if world.resource::<Clock>().is_none_or(|clock| clock.step == 0) {
        return Ok(Vec::new());
    }
    let lists = all::<Each>(world)?;
    Ok(lists
        .into_iter()
        .filter_map(|list| pattern_of(world, list))
        .collect())
}

pub fn shut_pages(world: &mut World, seen: &[Entity]) -> Result<Vec<Entity>> {
    let mut pages: Vec<(Entity, String, bool)> = Vec::new();
    for entity in all::<Toggle>(world)? {
        let Some(toggle) = world
            .get::<Toggle>(entity)
            .filter(|toggle| !toggle.opens.is_empty())
        else {
            continue;
        };
        let (opens, group, on) = (toggle.opens.clone(), toggle.group.clone(), toggle.on);
        let named = |own: &Entity| thrust_play::is_exactly(world, *own, &opens);
        let found = world.entities().filter(named);
        pages.extend(found.map(|page| (page, group.clone(), on)));
    }
    let shown: Vec<_> = pages
        .iter()
        .filter(|(page, ..)| seen.contains(page))
        .cloned()
        .collect();
    let is_open = |page: Entity, group: &str| {
        if shown.iter().any(|(own, ..)| *own == page) {
            return true;
        }
        let beside = shown.iter().any(|(_, own, _)| !own.is_empty() && own == group);
        !beside && pages.iter().any(|(own, _, on)| *own == page && *on)
    };
    Ok(pages
        .iter()
        .filter(|(page, group, _)| !is_open(*page, group))
        .map(|(page, ..)| *page)
        .collect())
}

fn full_scale(world: &World, things: &Known, entity: Entity) -> Vec3 {
    let own = |entity: Entity| world.get::<Place>(entity).map_or(Vec3::ONE, |place| place.scale);
    let mut scale = own(entity);
    for parent in above(world, things, entity) {
        if world.get::<Rows>(parent).is_some() {
            break;
        }
        scale *= own(parent);
    }
    scale.abs().max(Vec3::splat(1e-4))
}

fn layer_of(world: &World, entity: Entity) -> Option<i32> {
    let sprite = world.get::<Sprite>(entity).map(|sprite| sprite.layer);
    sprite.or(world.get::<Text>(entity).map(|text| text.layer))
}

impl Session {
    pub(crate) fn rest_widgets(&mut self) -> Result<()> {
        for entity in std::mem::take(&mut self.pulled) {
            if let Some(mut bar) = self.world.get_mut::<Bar>(entity) {
                bar.changed = false;
            }
        }
        for entity in all::<Toggle>(&mut self.world)? {
            if let Some(mut toggle) = self.world.get_mut::<Toggle>(entity) {
                toggle.changed = false;
            }
            self.need_press(entity)?;
        }
        for entity in all::<Choice>(&mut self.world)? {
            if let Some(mut choice) = self.world.get_mut::<Choice>(entity) {
                choice.changed = false;
            }
            self.need_press(entity)?;
        }
        for entity in all::<Holder>(&mut self.world)? {
            if let Some(mut holder) = self.world.get_mut::<Holder>(entity) {
                (holder.got, holder.over) = (None, false);
            }
        }
        Ok(())
    }

    fn need_press(&mut self, entity: Entity) -> Result<()> {
        if self.world.get::<Press>(entity).is_none() {
            self.world.insert(entity, Press::default())?;
        }
        Ok(())
    }

    fn is_clicked(&self, entity: Entity) -> bool {
        self.world.get::<Press>(entity).is_some_and(|press| press.clicked)
    }

    pub(crate) fn toggle(&mut self) -> Result<()> {
        let toggles = all::<Toggle>(&mut self.world)?;
        let (mut told, mut written) = (Vec::new(), Vec::new());
        for entity in &toggles {
            let clicked = self.is_clicked(*entity);
            let Some(mut toggle) = self.world.get_mut::<Toggle>(*entity) else {
                continue;
            };
            let clicked = std::mem::take(&mut toggle.flip) || clicked;
            if clicked && (toggle.group.is_empty() || !toggle.on) {
                toggle.on = !toggle.on;
                toggle.changed = true;
            }
        }
        let mut turned = Vec::new();
        for entity in &toggles {
            let Some(toggle) = self.world.get::<Toggle>(*entity).filter(|toggle| toggle.changed) else {
                continue;
            };
            if !toggle.message.is_empty() {
                told.push(toggle.message.clone());
            }
            if !toggle.group.is_empty() && toggle.on {
                turned.push((toggle.group.clone(), *entity));
            }
            if !toggle.shows.is_empty() && (toggle.on || toggle.value.is_empty()) {
                let value = if toggle.value.is_empty() {
                    toggle.on.into()
                } else {
                    Value::from(toggle.value.as_str())
                };
                written.push((toggle.shows.clone(), value));
            }
        }
        for (group, chosen) in turned {
            for entity in toggles.iter().filter(|entity| **entity != chosen) {
                if let Some(mut toggle) = self.world.get_mut::<Toggle>(*entity)
                    && toggle.group == group
                    && toggle.on
                {
                    (toggle.on, toggle.changed) = (false, true);
                }
            }
        }
        let (world, registry) = self.parts();
        for (name, value) in written {
            let _ = write_back(world, registry, &name, &value);
        }
        for entity in toggles {
            let Some(toggle) = world.get::<Toggle>(entity) else {
                continue;
            };
            if toggle.changed || toggle.shows.is_empty() {
                continue;
            }
            let Some(value) = look_up(world, registry, &toggle.shows) else {
                continue;
            };
            let on = if toggle.value.is_empty() {
                is_yes(&value)
            } else {
                plain(&value).eq_ignore_ascii_case(toggle.value.trim())
            };
            if on != toggle.on
                && let Some(mut toggle) = world.get_mut::<Toggle>(entity)
            {
                toggle.on = on;
            }
        }
        self.hear(told);
        Ok(())
    }

    pub(crate) fn choose(&mut self, widgets: &Widgets) -> Result<()> {
        let mut told = Vec::new();
        for entity in all::<Choice>(&mut self.world)? {
            let clicked = self.is_clicked(entity);
            let spot = widgets.list.iter().find(|widget| widget.entity == entity);
            let back = !widgets.by_keys && spot.is_some_and(|spot| spot.share < 0.5);
            let (world, registry) = self.parts();
            let Some(mut choice) = world.get_mut::<Choice>(entity) else {
                continue;
            };
            if clicked {
                choice.turn(if back { -1 } else { 1 });
            }
            let (changed, shows) = (choice.changed, choice.shows.clone());
            if changed && !choice.message.is_empty() {
                told.push(choice.message.clone());
            }
            let (word, place) = (choice.own().to_owned(), choice.chosen);
            if !shows.is_empty() {
                let known = look_up(world, registry, &shows);
                if changed {
                    let value = match &known {
                        Some(Value::Number(_)) => Value::from(place),
                        _ => Value::from(word.as_str()),
                    };
                    let _ = write_back(world, registry, &shows, &value);
                } else if let Some(mut choice) = world.get_mut::<Choice>(entity)
                    && let Some(place) = known.and_then(|value| choice.find(&plain(&value)))
                    && place != choice.chosen
                {
                    choice.chosen = place;
                }
            }
            if let Some(mut choice) = world.get_mut::<Choice>(entity) {
                let word = choice.own().to_owned();
                if choice.word != word {
                    choice.word = word;
                }
            }
        }
        self.hear(told);
        Ok(())
    }

    pub(crate) fn drag(&mut self, widgets: &Widgets, controls: &Controls) -> Result<()> {
        let dragged = all::<Drag>(&mut self.world)?;
        if dragged.is_empty() {
            return Ok(());
        }
        let (pressed, held) = (controls.pressed(Button::Click), controls.held(Button::Click));
        let mut landed = None;
        for entity in dragged {
            let own = widgets.chosen == Some(entity) && !widgets.by_keys;
            let Some(mut drag) = self.world.get_mut::<Drag>(entity) else {
                continue;
            };
            drag.dropped = false;
            if pressed && own && !drag.held {
                (drag.held, drag.from, drag.shift) = (true, controls.point, Vec2::ZERO);
            }
            if drag.held {
                drag.shift = controls.point - drag.from;
                if !held {
                    drag.held = false;
                    landed = Some(entity);
                } else if let Some(mut holder) =
                    { widgets.holder }.and_then(|holder| self.world.get_mut::<Holder>(holder))
                {
                    holder.over = true;
                }
            }
        }
        if let Some(entity) = landed {
            self.land(entity, widgets)?;
        }
        Ok(())
    }

    fn land(&mut self, entity: Entity, widgets: &Widgets) -> Result<()> {
        let things = crate::eye::places(&mut self.world)?;
        let parent = self.world.get::<Thing>(entity).map_or(0, |thing| thing.parent);
        let origin = things.get(&parent).copied().filter(|_| parent != 0);
        let kind = self.world.get::<Drag>(entity).map(|drag| drag.kind.clone());
        let kind = kind.unwrap_or_default();
        let target = widgets.holder.filter(|holder| {
            let own = self.world.get::<Holder>(*holder);
            Some(*holder) != origin && own.is_some_and(|own| own.fits(&kind))
        });
        let mut put = false;
        if let Some(target) = target {
            let (most, swaps) = self
                .world
                .get::<Holder>(target)
                .map_or((0, false), |own| (own.room as usize, own.swaps));
            let id = self.world.get::<Thing>(target).map_or(0, |thing| thing.id);
            let world = &self.world;
            let inside = world.entities().filter(|own| {
                let within = world.get::<Thing>(*own).is_some_and(|thing| thing.parent == id);
                within && *own != entity && world.get::<Drag>(*own).is_some()
            });
            let inside: Vec<_> = inside.collect();
            if most == 0 || inside.len() < most {
                put = true;
            } else if let Some(origin) =
                origin.filter(|own| most == 1 && swaps && world.get::<Holder>(*own).is_some())
            {
                let other = inside[0];
                let kind = world.get::<Drag>(other).map(|drag| drag.kind.clone());
                let fits = world
                    .get::<Holder>(origin)
                    .is_some_and(|own| own.fits(&kind.unwrap_or_default()));
                if fits {
                    self.move_into(other, origin, &things);
                    put = true;
                }
            }
            if put {
                self.move_into(entity, target, &things);
                let mut told = Vec::new();
                if let Some(mut holder) = self.world.get_mut::<Holder>(target) {
                    holder.got = Some(entity);
                    told.extend(Some(holder.message.clone()).filter(|words| !words.is_empty()));
                }
                self.hear(told);
            }
        }
        let scale = origin.map_or(Vec3::ONE, |origin| full_scale(&self.world, &things, origin));
        let on_screen = self
            .world
            .get::<Sprite>(entity)
            .map(|sprite| sprite.on_screen)
            .or(self.world.get::<Text>(entity).map(|text| text.on_screen));
        let glass = if on_screen == Some(true) {
            widgets.glass.max(1e-4)
        } else {
            1.0
        };
        let mut away = Vec2::ZERO;
        if let Some(mut drag) = self.world.get_mut::<Drag>(entity) {
            drag.dropped = true;
            if !put && !drag.returns {
                away = drag.shift / glass / scale.truncate();
            }
            drag.shift = Vec2::ZERO;
        }
        if let Some(mut place) = self.world.get_mut::<Place>(entity) {
            place.position += away.extend(0.0);
        }
        Ok(())
    }

    fn move_into(&mut self, entity: Entity, holder: Entity, things: &Known) {
        let Some(id) = self.world.get::<Thing>(holder).map(|thing| thing.id) else {
            return;
        };
        let is_list = self.world.get::<Rows>(holder).is_some();
        let old = full_scale(&self.world, things, entity);
        let scale = if is_list {
            old
        } else {
            old / full_scale(&self.world, things, holder)
        };
        let world = &self.world;
        let last = world
            .entities()
            .filter(|own| world.get::<Thing>(*own).is_some_and(|thing| thing.parent == id));
        let last = last
            .filter_map(|own| Some(world.get::<Place>(own)?.position.x))
            .fold(-1.0, f32::max);
        let lift = layer_of(world, holder)
            .zip(layer_of(world, entity))
            .map_or(0, |(below, own)| (below + 1 - own).max(0));
        for own in family(world, entity) {
            if let Some(mut sprite) = self.world.get_mut::<Sprite>(own) {
                sprite.layer += lift;
            }
            if let Some(mut text) = self.world.get_mut::<Text>(own) {
                text.layer += lift;
            }
        }
        if let Some(mut thing) = self.world.get_mut::<Thing>(entity) {
            thing.parent = id;
        }
        if let Some(mut place) = self.world.get_mut::<Place>(entity) {
            let across = if is_list { last + 1.0 } else { 0.0 };
            place.position = Vec3::new(across, 0.0, place.position.z);
            place.scale = scale;
        }
    }

    pub(crate) fn feel(&mut self, widgets: &Widgets) -> Result<()> {
        for entity in all::<Feel>(&mut self.world)? {
            let press = self.world.get::<Press>(entity);
            let over = press.map_or(widgets.chosen == Some(entity), |press| press.over && !press.off);
            let clicked = press.is_some_and(|press| press.clicked);
            let Some(mut feel) = self.world.get_mut::<Feel>(entity) else {
                continue;
            };
            let entered = over && !feel.was_over;
            if feel.was_over != over {
                feel.was_over = over;
            }
            let file = match (clicked, entered) {
                (true, _) => feel.click_sound.clone(),
                (_, true) => feel.over_sound.clone(),
                _ => String::new(),
            };
            if !file.is_empty() {
                Me::outside(&mut self.world, entity).sound(&file);
            }
        }
        for entity in all::<Tip>(&mut self.world)? {
            if let Some(mut tip) = self.world.get_mut::<Tip>(entity) {
                tip.over = widgets.tipped == Some(entity);
                tip.time = if tip.over { tip.time + TICK } else { 0.0 };
            }
        }
        Ok(())
    }
}

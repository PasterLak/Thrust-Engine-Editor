use crate::screen::Screen;
use crate::session::Session;
use crate::widgets::all;
use thrust_core::Result;
use thrust_core::math::Vec2;
use thrust_ecs::{Entity, World};
use thrust_play::seek::{look_up, plain, write_back};
use thrust_play::{Button, Controls, Drag, Field, Press, Rows, Sprite, Text, Thing, Widgets};
use thrust_reflect::Value;

pub(crate) fn is_pulled(world: &World, entity: Entity) -> bool {
    world
        .get::<Rows>(entity)
        .is_some_and(|rows| rows.pulls && rows.shown > 0)
}

impl Session {
    pub fn wheel(&mut self, screen: &Screen, point: Vec2, lines: f32) -> Result<()> {
        if lines == 0.0 {
            return Ok(());
        }
        if let Some(mut controls) = self.world.resource_mut::<Controls>() {
            controls.wheel += lines;
        }
        let world = &self.world;
        let rolls = |entity| world.get::<Rows>(entity).is_some_and(|rows| rows.shown > 0);
        if let Some(list) = screen.widget(point, rolls) {
            self.roll(list, if lines > 0.0 { -1 } else { 1 })?;
        }
        Ok(())
    }

    pub(crate) fn roll(&mut self, list: Entity, by: i32) -> Result<bool> {
        let Some(id) = self.world.get::<Thing>(list).map(|thing| thing.id) else {
            return Ok(false);
        };
        let mut query = self
            .world
            .query::<(&Thing, Option<&Sprite>, Option<&Text>), ()>()?;
        let found = query.on(&mut self.world)?;
        let count = found.iter().filter(|(thing, sprite, text)| {
            let hidden = sprite.map_or(text.is_some_and(|text| text.hidden), |sprite| sprite.hidden);
            thing.parent == id && !hidden
        });
        let count = count.count();
        let Some(mut rows) = self.world.get_mut::<Rows>(list) else {
            return Ok(false);
        };
        let last = rows.last(count);
        let old = rows.first.min(last);
        rows.first = old.saturating_add_signed(by).min(last);
        Ok(rows.first != old)
    }

    pub(crate) fn pull_list(
        &mut self,
        widgets: &mut Widgets,
        held: u32,
        under: Option<Entity>,
        heights: &[(Entity, f32)],
    ) -> Result<()> {
        if held & (1 << Button::Click as u32) == 0 {
            widgets.pull = None;
            return Ok(());
        }
        let height = |list: Entity| {
            let own = heights.iter().find(|(entity, _)| *entity == list);
            own.map(|(_, height)| *height)
        };
        let was_held = self
            .world
            .resource::<Controls>()
            .is_some_and(|controls| controls.held(Button::Click));
        let carries = widgets
            .chosen
            .is_some_and(|own| self.world.get::<Drag>(own).is_some());
        if widgets.pull.is_none() && !was_held && !carries {
            widgets.pull = under.and_then(|list| {
                let first = self.world.get::<Rows>(list)?.first;
                Some((list, height(list)?, first))
            });
        }
        let Some((list, from, first)) = widgets.pull else {
            return Ok(());
        };
        let (Some(now), Some(rows)) = (height(list), self.world.get::<Rows>(list).copied()) else {
            return Ok(());
        };
        let wanted = first as i32 + ((now - from) * rows.shown as f32).round() as i32;
        let by = wanted.max(0) - rows.first as i32;
        if by != 0 && self.roll(list, by)? {
            for entity in all::<Press>(&mut self.world)? {
                if let Some(mut press) = self.world.get_mut::<Press>(entity) {
                    press.down = false;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn type_in(&mut self, widgets: &mut Widgets, pressed: bool) -> Result<()> {
        let typed = std::mem::take(&mut widgets.typed);
        let mut told = Vec::new();
        for entity in all::<Field>(&mut self.world)? {
            let (world, registry) = self.parts();
            let Some(known) = world.get::<Text>(entity).map(|text| text.words.clone()) else {
                continue;
            };
            let Some(field) = world.get::<Field>(entity) else {
                continue;
            };
            let (shows, resting) = (field.shows.clone(), !field.active);
            let shown = Some(&shows).filter(|shows| resting && !shows.is_empty());
            let shown = shown.and_then(|shows| look_up(world, registry, shows));
            let mut words = shown.map_or_else(|| known.clone(), |value| plain(&value));
            let before = words.clone();
            let Some(mut field) = world.get_mut::<Field>(entity) else {
                continue;
            };
            field.done = false;
            field.take(&mut words, &typed);
            if pressed && !field.done {
                match (field.active, field.over) {
                    (true, false) => field.leave(&mut words),
                    (_, over) => field.active = over,
                }
            }
            if field.done && !field.message.is_empty() {
                told.push(field.message.clone());
            }
            let written = !shows.is_empty()
                && if field.numbers {
                    field.done
                } else {
                    words != before
                };
            let number = field.numbers;
            if words != known
                && let Some(mut text) = world.get_mut::<Text>(entity)
            {
                text.words.clone_from(&words);
            }
            if written {
                let value = match words.parse::<f32>() {
                    Ok(value) if number => value.into(),
                    _ => Value::from(words.as_str()),
                };
                let _ = write_back(world, registry, &shows, &value);
            }
        }
        self.hear(told);
        Ok(())
    }
}

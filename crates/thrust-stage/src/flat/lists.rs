use super::Frame;
use crate::widgets::above;
use std::collections::HashMap;
use thrust_core::Result;
use thrust_core::math::{Affine3A, Vec2};
use thrust_ecs::{Entity, World};
use thrust_play::{
    Answers, Dock, Laid, Place, Rows, SCREEN, Slot, Sprite, Style, Text, Thing, lay, size_of_words,
};

fn has<T: thrust_ecs::Component>(world: &mut World) -> Result<bool> {
    Ok(!crate::widgets::all::<T>(world)?.is_empty())
}

pub(super) fn laid(
    world: &mut World,
    places: &HashMap<u32, Entity>,
    frame: &Frame,
) -> Result<HashMap<Entity, Laid>> {
    if !has::<Dock>(world)? && !has::<Rows>(world)? {
        return Ok(HashMap::new());
    }
    let mut query = world.query::<(Entity, &Thing), ()>()?;
    let things: Vec<_> = query
        .on(world)?
        .iter()
        .map(|(entity, thing)| (entity, thing.id, thing.parent))
        .collect();
    let index: HashMap<_, _> = things
        .iter()
        .enumerate()
        .map(|(index, (entity, ..))| (*entity, index))
        .collect();
    let answers = world.resource::<Answers>();
    let slots = things.iter().map(|(entity, id, parent)| {
        let sprite = world.get::<Sprite>(*entity);
        let text = world.get::<Text>(*entity);
        let words = text.map_or(Vec2::ZERO, |text| {
            let filled = answers.filter(|_| text.words.contains('{'));
            match filled {
                Some(answers) => size_of_words(&answers.fill(&text.words), text.size),
                None => size_of_words(&text.words, text.size),
            }
        });
        Slot {
            id: *id,
            parent: places
                .get(parent)
                .filter(|_| *parent != 0)
                .and_then(|parent| index.get(parent))
                .copied(),
            place: world
                .get::<Place>(*entity)
                .map_or(Affine3A::IDENTITY, Place::matrix),
            drawn: sprite.is_some(),
            words,
            fixed: sprite.map(|own| own.on_screen).or(text.map(|own| own.on_screen)),
            hidden: sprite.map_or(text.is_some_and(|own| own.hidden), |own| own.hidden),
            dock: world.get::<Dock>(*entity).copied(),
            rows: world.get::<Rows>(*entity).copied(),
        }
    });
    let slots: Vec<_> = slots.collect();
    let half = if frame.game {
        Vec2::new(frame.half.x / frame.half.y.max(1e-6), 1.0) * SCREEN * 0.5
    } else {
        Vec2::new(16.0 / 9.0, 1.0) * SCREEN * 0.5
    };
    let laid = lay(&slots, half);
    Ok(things.iter().map(|(entity, ..)| *entity).zip(laid).collect())
}

pub(super) fn styled(world: &mut World) -> Result<bool> {
    has::<Style>(world)
}

pub(super) fn style(world: &World, places: &HashMap<u32, Entity>, entity: Entity) -> Option<Style> {
    let own = std::iter::once(entity).chain(above(world, places, entity));
    let mut found = own.filter_map(|own| world.get::<Style>(own));
    found.next().copied()
}

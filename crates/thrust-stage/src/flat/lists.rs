use super::Frame;
use crate::widgets::above;
use thrust_core::math::{Affine3A, Vec2};
use thrust_core::{QuickMap, Result};
use thrust_ecs::{Entity, World};
use thrust_play::{
    Answers, Dock, Laid, Place, Rows, SCREEN, Slot, Sprite, Style, Text, Thing, lay, size_of_text,
};

fn has<T: thrust_ecs::Component>(world: &mut World) -> Result<bool> {
    Ok(!crate::widgets::all::<T>(world)?.is_empty())
}

fn top_of(world: &World, places: &crate::eye::Known, entity: Entity) -> Entity {
    above(world, places, entity).last().copied().unwrap_or(entity)
}

pub(super) fn laid(
    world: &mut World,
    places: &crate::eye::Known,
    frame: &Frame,
) -> Result<QuickMap<Entity, Laid>> {
    let mut asking = crate::widgets::all::<Dock>(world)?;
    asking.extend(crate::widgets::all::<Rows>(world)?);
    if asking.is_empty() {
        return Ok(QuickMap::default());
    }
    let tops = asking.into_iter().map(|own| top_of(world, places, own));
    let mut wanted: Vec<_> = tops.collect();
    wanted.sort_unstable();
    wanted.dedup();
    let mut known = QuickMap::default();
    let mut query = world.query::<(Entity, &Thing), ()>()?;
    let things = query.on(world)?;
    let things: Vec<_> = things
        .iter()
        .map(|(entity, thing)| (entity, thing.id, thing.parent))
        .collect();
    let things: Vec<_> = things
        .into_iter()
        .filter(|(entity, _, parent)| {
            let first = places.get(parent).filter(|_| *parent != 0);
            first.map_or_else(
                || wanted.contains(entity),
                |first| {
                    let inside = || wanted.contains(&top_of(world, places, *first));
                    *known.entry(*parent).or_insert_with(inside)
                },
            )
        })
        .collect();
    let index: QuickMap<_, _> = things
        .iter()
        .enumerate()
        .map(|(index, (entity, ..))| (*entity, index))
        .collect();
    let absent = crate::gadgets::patterns(world)?;
    let answers = world.resource::<Answers>();
    let slots = things.iter().map(|(entity, id, parent)| {
        let sprite = world.get::<Sprite>(*entity);
        let text = world.get::<Text>(*entity);
        let words = text.map_or(Vec2::ZERO, |text| {
            let filled = answers.filter(|_| text.words.contains('{'));
            match filled {
                Some(answers) => size_of_text(&answers.fill(&text.words), text.size, text.line),
                None => size_of_text(&text.words, text.size, text.line),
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
            align: text.map_or(0.0, |text| text.align.way()),
            fixed: sprite.map(|own| own.on_screen).or(text.map(|own| own.on_screen)),
            hidden: absent.contains(entity)
                || sprite.map_or(text.is_some_and(|own| own.hidden), |own| own.hidden),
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

pub(super) fn style(world: &World, places: &crate::eye::Known, entity: Entity) -> Option<Style> {
    let own = std::iter::once(entity).chain(above(world, places, entity));
    let mut found = own.filter_map(|own| world.get::<Style>(own));
    found.next().copied()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::eye::places;
    use thrust_ecs::WorldLimits;

    #[test]
    fn only_groups_with_a_dock_or_rows_are_laid_out() {
        let mut world = World::new(WorldLimits::default());
        let thing = |id, parent| Thing { id, parent };
        let mut put = |own: Thing| world.spawn((own, Place::default(), Sprite::default())).unwrap();
        let (group, docked, below) = (put(thing(1, 0)), put(thing(2, 1)), put(thing(3, 2)));
        let (beside, alone, far) = (put(thing(4, 1)), put(thing(5, 0)), put(thing(6, 5)));
        world.insert(docked, Dock::default()).unwrap();
        let known = places(&mut world).unwrap();
        let frame = Frame::screen([1600, 900]);
        let laid = laid(&mut world, &known, &frame).unwrap();
        assert!(
            [group, docked, below, beside]
                .iter()
                .all(|own| laid.contains_key(own))
        );
        assert!([alone, far].iter().all(|own| !laid.contains_key(own)));
        assert!(matches!(laid[&beside], Laid::Free));
    }
}

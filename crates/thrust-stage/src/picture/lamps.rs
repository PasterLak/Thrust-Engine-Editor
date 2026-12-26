use super::Show;
use crate::eye::matrix_of;
use crate::finish::linear;
use std::collections::HashMap;
use thrust_core::Result;
use thrust_core::math::Affine3A;
use thrust_ecs::{Entity, World};
use thrust_gl::{Lamp as Light, SceneDesc};
use thrust_play::Lamp;

#[derive(Default)]
pub struct Lamps {
    shown: Vec<Light>,
}

pub(super) fn light(lamp: &Lamp, place: &Affine3A) -> Light {
    Light {
        position: place.translation.into(),
        radius: lamp.reach.max(0.01),
        color: (linear(lamp.color) * lamp.power.max(0.0)).to_array().into(),
        night_only: !lamp.by_day,
        ..Light::default()
    }
}

impl Lamps {
    pub fn enter(&self, desc: &mut SceneDesc) {
        desc.lamps.clone_from(&self.shown);
    }

    fn change(&mut self, mut wanted: Vec<Light>) -> Option<Vec<usize>> {
        let grown = wanted.len() > self.shown.len();
        let room = if grown {
            wanted.len().next_power_of_two()
        } else {
            self.shown.len()
        };
        wanted.resize(room, Light::default());
        let changed = |index: &usize| self.shown.get(*index) != Some(&wanted[*index]);
        let changed = (0..room).filter(changed).collect();
        self.shown = wanted;
        (!grown).then_some(changed)
    }
}

impl Show {
    pub(super) fn update_lamps(&mut self, world: &mut World, places: &HashMap<u32, Entity>) -> Result<()> {
        let mut query = world.query::<(Entity, &Lamp), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        let lit = |entity: &Entity| {
            let lamp = world.get::<Lamp>(*entity)?;
            Some(light(lamp, &matrix_of(world, places, *entity)))
        };
        let wanted = entities.iter().filter_map(lit).collect();
        let Some(changed) = self.lamps.change(wanted) else {
            self.stale = true;
            return Ok(());
        };
        if self.stale {
            return Ok(());
        }
        let shown = &self.lamps.shown;
        changed
            .into_iter()
            .try_for_each(|index| self.renderer.set_lamp(index, &shown[index]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_more_lamps_than_ever_need_a_new_scene() {
        let mut lamps = Lamps::default();
        let one = |radius: f32| Light {
            radius,
            ..light(&Lamp::default(), &Affine3A::IDENTITY)
        };
        assert_eq!(lamps.change(Vec::new()), Some(Vec::new()));
        assert_eq!(lamps.change(vec![one(1.0), one(2.0), one(3.0)]), None);
        assert_eq!(lamps.change(vec![one(1.0), one(5.0), one(3.0)]), Some(vec![1]));
        assert_eq!(
            lamps.change(vec![one(1.0), one(5.0), one(3.0), one(4.0)]),
            Some(vec![3])
        );
        assert_eq!(lamps.change(vec![one(1.0)]), Some(vec![1, 2, 3]));
        assert!(lamps.shown[1].color == Light::default().color);
    }
}

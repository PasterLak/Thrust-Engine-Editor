use super::Show;
use crate::eye::matrix_of;
use crate::finish::linear;
use crate::loader::{Surfaces, Wanted};
use std::collections::{BTreeSet, HashMap};
use thrust_core::Result;
use thrust_core::math::{Affine3A, Vec3A};
use thrust_ecs::{Entity, World};
use thrust_gl::{Lamp as Light, SceneDesc};
use thrust_play::{Indoors, Lamp, Lens, Name, Profile};
use thrust_scene::LampId;
use thrust_scene::Spot;

#[derive(Default)]
pub struct Lamps {
    shown: Vec<Light>,
    pictures: Vec<String>,
    lenses: HashMap<String, usize>,
    pub(super) beam: Option<usize>,
}

fn glass(picture: &str) -> Surfaces {
    Surfaces {
        albedo: Some(picture.to_owned()),
        ..Surfaces::default()
    }
}

fn spot(lamp: &Lamp, place: &Affine3A) -> Spot {
    let way = |axis: Vec3A| place.matrix3 * axis;
    let outer = lamp.outer.clamp(0.1, 89.0);
    Spot {
        direction: way(Vec3A::NEG_Z).normalize_or(Vec3A::NEG_Z).into(),
        up: way(Vec3A::Y).normalize_or(Vec3A::Y).into(),
        inner: lamp.inner.clamp(0.0, outer - 0.05).to_radians(),
        outer: outer.to_radians(),
        cookie: None,
    }
}

pub(super) fn light(lamp: &Lamp, place: &Affine3A, profile: Option<usize>) -> Light {
    Light {
        position: place.translation.into(),
        radius: lamp.reach.max(0.01),
        color: (linear(lamp.color) * lamp.power.max(0.0)).to_array().into(),
        night_only: !lamp.by_day,
        bulb: lamp.bulb.max(0.0),
        clearance: lamp.clearance.max(0.0),
        profile,
        spot: (lamp.outer > 0.0).then(|| spot(lamp, place)),
        ..Light::default()
    }
}

impl Lamps {
    pub fn enter(&mut self, desc: &mut SceneDesc, known: &BTreeSet<Surfaces>) {
        let first = desc.materials.len() - known.len();
        let pictures = self.pictures.iter().filter(|picture| !picture.is_empty());
        let place = |picture: &String| {
            let own = glass(picture);
            let index = known.iter().position(|used| *used == own)?;
            Some((picture.clone(), first + index))
        };
        self.lenses = pictures.filter_map(place).collect();
        for (light, picture) in self.shown.iter_mut().zip(&self.pictures) {
            if let Some(spot) = &mut light.spot {
                spot.cookie = self.lenses.get(picture).copied();
            }
        }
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
    pub(super) fn update_lamps(&mut self, world: &mut World, places: &crate::eye::Known) -> Result<()> {
        let mut query = world.query::<(Entity, &Lamp), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        for file in entities
            .iter()
            .filter_map(|entity| Some(&world.get::<Profile>(*entity)?.file))
        {
            if !file.is_empty() {
                self.loader.ask(Wanted::Profile(file.clone()));
            }
        }
        let picture = |entity: &Entity| {
            let lens = world.get::<Lens>(*entity);
            lens.map(|lens| lens.picture.clone()).unwrap_or_default()
        };
        self.lamps.pictures = entities.iter().map(picture).collect();
        for picture in &self.lamps.pictures {
            if picture.is_empty() || self.lamps.lenses.contains_key(picture) {
                continue;
            }
            let own = glass(picture);
            if self.known.contains(&own) {
                self.stale = true;
            } else {
                self.loader.ask(Wanted::Surfaces(own));
            }
        }
        let lit = |entity: &Entity| {
            let lamp = world.get::<Lamp>(*entity)?;
            let profile = world.get::<Profile>(*entity);
            let profile = profile.and_then(|profile| self.wide.profile(&profile.file));
            let mut light = light(lamp, &matrix_of(world, places, *entity), profile);
            if let Some(spot) = &mut light.spot {
                spot.cookie = world
                    .get::<Lens>(*entity)
                    .and_then(|lens| self.lamps.lenses.get(&lens.picture))
                    .copied();
            }
            Some(light)
        };
        let wanted = entities.iter().filter_map(lit).collect();
        let beam = world.resource::<Indoors>().map(|own| own.beam.as_str());
        let is_beam = |entity: &Entity| world.get::<Name>(*entity).map(|name| name.text.as_str()) == beam;
        self.lamps.beam = beam
            .filter(|name| !name.is_empty())
            .and_then(|_| entities.iter().position(is_beam));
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
            .try_for_each(|index| self.renderer.set_lamp(LampId(index), &shown[index]))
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
            ..light(&Lamp::default(), &Affine3A::IDENTITY, None)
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

    #[test]
    fn a_lens_finds_its_picture_among_the_materials() {
        let own = Lamp {
            outer: 20.0,
            ..Lamp::default()
        };
        let mut lamps = Lamps {
            shown: vec![light(&own, &Affine3A::IDENTITY, None)],
            pictures: vec!["b.png".into()],
            ..Lamps::default()
        };
        let known: BTreeSet<_> = ["a.png", "b.png"].map(glass).into();
        let mut desc = SceneDesc {
            materials: vec![thrust_gl::Material::default(); 3],
            ..SceneDesc::default()
        };
        lamps.enter(&mut desc, &known);
        assert_eq!(desc.lamps[0].spot.map(|spot| spot.cookie), Some(Some(2)));
    }
}

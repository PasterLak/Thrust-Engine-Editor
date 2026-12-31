use super::Show;
use crate::eye::matrix_of;
use crate::loader::Wanted;
use crate::wide::{Field, Print};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use thrust_asset::LightProfile;
use thrust_core::math::{Affine3A, Vec3};
use thrust_core::{QuickMap, Result};
use thrust_ecs::{Entity, World};
use thrust_gl::{Decal, Material, Room, SceneDesc};
use thrust_play::{Decals, Picture, Rooms, Scatter};
use thrust_scene::MaterialId;

#[derive(Clone, Default, PartialEq)]
struct Shown {
    prints: Vec<(usize, Affine3A)>,
    rooms: Option<(usize, usize, Vec3)>,
    snow: Option<(String, u32)>,
    editions: u32,
}

#[derive(Default)]
pub(super) struct Wide {
    pub scatters: Vec<(Entity, String)>,
    pub fields: QuickMap<String, Arc<Field>>,
    pub sown: u32,
    pub prints: QuickMap<String, Arc<Vec<Print>>>,
    pub rooms: QuickMap<String, Arc<Vec<Room>>>,
    pub glimmers: QuickMap<String, Arc<Vec<u32>>>,
    pub profiles: BTreeMap<String, Arc<LightProfile>>,
    pub entered: usize,
    counted: u32,
    tally: u32,
    shown: Shown,
    wished: Shown,
}

fn mark<T>(shared: &Arc<T>) -> usize {
    Arc::as_ptr(shared) as usize
}

impl Wide {
    pub fn lose(&mut self, name: &str) {
        self.fields.remove(name);
        self.prints.remove(name);
        self.rooms.remove(name);
        self.glimmers.remove(name);
        self.profiles.remove(name);
    }

    pub fn snow(&self) -> Option<(String, u32)> {
        self.wished.snow.clone()
    }

    pub fn profile(&self, name: &str) -> Option<usize> {
        self.profiles.keys().position(|known| known == name)
    }

    pub fn enter_profiles(&self, desc: &mut SceneDesc) {
        let profiles = self.profiles.values();
        desc.profiles = profiles.map(|profile| LightProfile::clone(profile)).collect();
    }
}

impl Show {
    pub(super) fn survey(&mut self, world: &mut World, places: &crate::eye::Known) -> Result<()> {
        self.count_editions();
        let mut query = world.query::<(Entity, &Scatter), ()>()?;
        let scatters = query.on(world)?;
        let mut known = self.wide.scatters.iter();
        let same = scatters.iter().all(|(entity, scatter)| {
            known
                .next()
                .is_some_and(|(own, file)| *own == entity && *file == scatter.file)
        });
        if !same || known.next().is_some() {
            let found = scatters
                .iter()
                .map(|(entity, scatter)| (entity, scatter.file.clone()));
            self.wide.scatters = found.collect();
        }
        let wished = self.wishes(world, places)?;
        if wished != self.wide.shown && (wished != self.wide.wished || self.restless.is_none()) {
            self.stir();
        }
        self.wide.wished = wished;
        Ok(())
    }

    fn wishes(&mut self, world: &mut World, places: &crate::eye::Known) -> Result<Shown> {
        let mut shown = Shown::default();
        let mut query = world.query::<(Entity, &Decals), ()>()?;
        let found: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        for entity in found {
            let file = world.get::<Decals>(entity).map_or("", |decals| &decals.file);
            if let Some(prints) = self.wide.prints.get(file) {
                shown
                    .prints
                    .push((mark(prints), matrix_of(world, places, entity)));
            } else if !file.is_empty() {
                self.loader.ask(Wanted::Prints(file.to_owned()));
            }
        }
        let mut query = world.query::<(Entity, &Rooms), ()>()?;
        let found = query.on(world)?.iter().next().map(|(entity, _)| entity);
        if let Some((entity, own)) = found.and_then(|entity| Some((entity, world.get::<Rooms>(entity)?))) {
            for (file, wanted) in [
                (&own.file, Wanted::Rooms as fn(String) -> Wanted),
                (&own.light, Wanted::Glimmer),
            ] {
                if !file.is_empty() {
                    self.loader.ask(wanted(file.clone()));
                }
            }
            shown.rooms = self.wide.rooms.get(&own.file).map(|rooms| {
                let light = self.wide.glimmers.get(&own.light).map_or(0, mark);
                (
                    mark(rooms),
                    light,
                    matrix_of(world, places, entity).translation.into(),
                )
            });
        }
        let snow = world
            .resource::<Picture>()
            .map_or("", |picture| &picture.snow_material);
        shown.snow = self
            .finishes
            .get(snow)
            .map(|(edition, _)| (snow.to_owned(), *edition));
        if self.wide.counted != self.edition {
            self.wide.counted = self.edition;
            let prints = self.wide.prints.values().flat_map(|prints| prints.iter());
            let editions = prints.filter_map(|print| Some(self.finishes.get(&print.material)?.0));
            self.wide.tally = editions.fold(0u32, u32::wrapping_add);
        }
        shown.editions = self.wide.tally;
        Ok(shown)
    }

    pub(super) fn enter_wide(&mut self) -> Result<()> {
        let wished = self.wide.wished.clone();
        if let (Some((rooms, light, origin)), Some(batch)) = (wished.rooms, &mut self.batch) {
            let rooms = self.wide.rooms.values().find(|known| mark(known) == rooms);
            let moved = |room: &Room| Room {
                origin: (Vec3::from(room.origin) + origin).to_array(),
                ..*room
            };
            batch.desc.rooms = rooms
                .into_iter()
                .flat_map(|rooms| rooms.iter().map(moved))
                .collect();
            let light = self.wide.glimmers.values().find(|known| mark(known) == light);
            batch.desc.room_light = light.map(|light| light.to_vec()).unwrap_or_default();
        }
        self.wide.entered = self.batch.as_ref().map_or(0, |batch| batch.desc.rooms.len());
        if let Some((name, _)) = &wished.snow {
            let material = self.enter_finish(name, MaterialId(0))?;
            if let Some(batch) = &mut self.batch {
                batch.desc.snow = material;
            }
        }
        let mut known: HashMap<String, Option<MaterialId>> = HashMap::new();
        for (prints, matrix) in &wished.prints {
            let prints = self.wide.prints.values().find(|known| mark(known) == *prints);
            for print in prints.cloned().iter().flat_map(|prints| prints.iter()) {
                let material = match known.get(&print.material) {
                    Some(material) => *material,
                    None => {
                        let material = self.enter_finish(&print.material, MaterialId(0))?;
                        if material.is_none() {
                            let text = format!("decals: there is no material {}", print.material);
                            self.problems.push(text);
                        }
                        known.insert(print.material.clone(), material);
                        material
                    }
                };
                if let (Some(material), Some(batch)) = (material, &mut self.batch) {
                    batch.desc.decals.push(Decal {
                        transform: *matrix * print.transform,
                        material,
                        opacity: print.opacity,
                    });
                }
            }
        }
        self.wide.shown = wished;
        Ok(())
    }

    pub(super) fn enter_finish(&mut self, name: &str, base: MaterialId) -> Result<Option<MaterialId>> {
        let Some((_, finish)) = self.finishes.get(name).cloned() else {
            return Ok(None);
        };
        let used = finish.surfaces();
        let ready = self.known.contains(&used);
        if !used.plain() && !ready {
            self.loader.ask(Wanted::Surfaces(used));
        }
        let material = self.add_material(&Material {
            base,
            ..finish.material(ready)
        })?;
        self.dress(&finish, &[material])?;
        Ok(Some(material))
    }
}

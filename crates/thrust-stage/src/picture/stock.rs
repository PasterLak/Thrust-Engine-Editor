use super::things::is_short;
use super::{ROOM, Show};
use crate::loader::Surfaces;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_gl::{Instance, Material, MaterialFlags, SceneDesc, SceneMesh, SceneRoom};
use thrust_play::{Clock, Look, Shape};
use thrust_scene::{InstanceId, MaterialId, MeshId};

const PATIENCE: u32 = 6;
const DEEPEST: usize = 4;
const LONGEST: Duration = Duration::from_secs(5);
const FIXED: MaterialFlags = MaterialFlags(MaterialFlags::SEA.0 | MaterialFlags::WINDOW.0);

#[derive(Default)]
pub(super) struct Batch {
    pub desc: SceneDesc,
    dresses: Vec<(MaterialId, usize, [f32; 8])>,
}

#[derive(Default)]
pub(super) struct Rest {
    ended: Option<Instant>,
    cost: Duration,
    prepared: u64,
}

pub(super) struct Stand<'a> {
    pub world: &'a World,
    pub places: &'a crate::eye::Known,
    pub entities: &'a [Entity],
}

fn grown([own, upload]: [u32; 2]) -> [u32; 2] {
    let most = |now: u32, most: u32| (now * 2).min(most);
    [most(own, ROOM.megabytes), most(upload, ROOM.upload_megabytes)]
}

impl Show {
    pub(super) fn rested(&self) -> bool {
        let pause = (self.rest.cost * PATIENCE).min(LONGEST);
        self.rest.ended.is_none_or(|ended| ended.elapsed() >= pause)
    }

    pub(super) fn add_material(&mut self, material: &Material) -> Result<MaterialId> {
        let mut material = material.clone();
        if material.rooms.end > self.wide.entered {
            material.rooms = 0..0;
        }
        if let Some(batch) = &mut self.batch {
            batch.desc.materials.push(material);
            return Ok(MaterialId(batch.desc.materials.len() - 1));
        }
        self.stale |= material.flags.0 & FIXED.0 & !self.rest.prepared != 0;
        self.renderer.add_material(&material)
    }

    pub(super) fn put_on(&mut self, material: MaterialId, shader: usize, values: [f32; 8]) -> Result<()> {
        match &mut self.batch {
            Some(batch) => {
                batch.dresses.push((material, shader, values));
                Ok(())
            }
            None => self.renderer.dress(material, Some(shader), values),
        }
    }

    pub(super) fn add_mesh(&mut self, mesh: SceneMesh) -> Result<MeshId> {
        if let Some(batch) = &mut self.batch {
            batch.desc.meshes.push(mesh);
            return Ok(MeshId(batch.desc.meshes.len() - 1));
        }
        self.renderer.add_mesh(&mesh)
    }

    pub(super) fn add_instance(&mut self, instance: &Instance) -> Result<InstanceId> {
        if let Some(batch) = &mut self.batch {
            batch.desc.instances.push(*instance);
            return Ok(InstanceId(batch.desc.instances.len() - 1));
        }
        self.renderer.add_instance(instance)
    }

    pub(super) fn rebuild(&mut self, stand: Option<&Stand>) -> Result<()> {
        let begun = Instant::now();
        self.drawn.clear();
        self.actors.clear();
        #[cfg(feature = "live")]
        self.worn.clear();
        self.strands.clear();
        self.outlines.clear();
        self.strewn.clear();
        self.sighted = None;
        self.grounds.forget();
        #[cfg(not(feature = "live"))]
        self.solids.clear();
        #[cfg(feature = "live")]
        self.known.retain(|used| self.loader.has(used));
        let mut desc = SceneDesc {
            materials: vec![Material::default()],
            room: SceneRoom {
                megabytes: self.spare[0],
                upload_megabytes: self.spare[1],
                ..ROOM
            },
            baked: self.warmth.light(),
            ..SceneDesc::default()
        };
        desc.materials.extend(self.known.iter().map(Surfaces::material));
        self.lamps.enter(&mut desc, &self.known);
        self.wide.enter_profiles(&mut desc);
        self.cast.enter(&mut desc);
        self.drapes.enter(&mut desc);
        self.effects.enter(&mut desc);
        #[cfg(feature = "live")]
        let bare = desc.materials.len();
        let mut dresses = Vec::new();
        if let Some(stand) = stand {
            let editing = stand
                .world
                .resource::<Clock>()
                .is_none_or(|clock| clock.step == 0);
            if editing {
                self.movers.clear();
            }
            self.batch = Some(Batch {
                desc,
                dresses: Vec::new(),
            });
            let filled = self.fill(stand);
            let batch = self.batch.take().unwrap_or_default();
            filled?;
            (desc, dresses) = (batch.desc, batch.dresses);
        }
        #[cfg(feature = "rays")]
        if let super::painter::Painter::Rays(rays) = &self.renderer {
            rays.fit(&mut desc);
        }
        let special = desc.materials.iter().map(|material| material.flags.0 & FIXED.0);
        self.rest.prepared = special.fold(0, |all, flags| all | flags);
        self.renderer.load_scene(&desc, &self.loader.store)?;
        self.cast.dress(&mut self.renderer)?;
        self.drapes.dress(&mut self.renderer)?;
        #[cfg(feature = "live")]
        {
            self.first = bare;
            self.grounds.cover(self.dresses.cover.is_some());
            self.cover_all()?;
        }
        for (material, shader, values) in dresses {
            self.renderer.dress(material, Some(shader), values)?;
        }
        self.stale = stand.is_none();
        self.fresh = true;
        self.restless = None;
        self.rest.cost = begun.elapsed();
        self.rest.ended = Some(Instant::now());
        Ok(())
    }

    fn fill(&mut self, stand: &Stand) -> Result<()> {
        self.enter_wide()?;
        let looks = stand.entities.iter();
        let looks = looks.filter_map(|entity| stand.world.get::<Look>(*entity));
        let looks = looks.filter(|look| !look.hidden && look.shape == Shape::Model);
        let fields: Vec<_> = self.wide.fields.values().cloned().collect();
        let fields = fields.iter().map(|field| field.model.as_str());
        self.flesh_all(looks.map(|look| look.model.as_str()).chain(fields))?;
        self.tie(stand)?;
        self.place_all(stand.world, stand.places, stand.entities)?;
        self.strew(stand.world, stand.places)
    }

    fn worn_names(&self, stand: &Stand) -> BTreeSet<String> {
        let looks = stand
            .entities
            .iter()
            .filter_map(|entity| stand.world.get::<Look>(*entity));
        let looks = looks.map(|look| (look.material.as_str(), look.model.as_str()));
        let fields = self.wide.fields.values().map(|field| ("", field.model.as_str()));
        let mut names = BTreeSet::new();
        for (material, model) in looks.chain(fields) {
            if self.finishes.contains_key(material) {
                names.insert(material.to_owned());
            } else if let Some(model) = self.models.get(model) {
                names.extend(model.materials.iter().map(|source| source.name.clone()));
            }
        }
        names
    }

    fn tie(&mut self, stand: &Stand) -> Result<()> {
        self.tied.clear();
        for name in self.worn_names(stand) {
            self.tie_one(&name, 0)?;
        }
        Ok(())
    }

    fn tie_one(&mut self, name: &str, deep: usize) -> Result<Option<MaterialId>> {
        if let Some(known) = self.tied.get(name) {
            return Ok(Some(*known));
        }
        let Some((_, finish)) = self.finishes.get(name).cloned() else {
            return Ok(None);
        };
        if deep > DEEPEST || deep == 0 && !finish.is_tied() {
            return Ok(None);
        }
        let base = if finish.base.is_empty() {
            None
        } else {
            self.tie_one(&finish.base, deep + 1)?
        };
        let first = self.enter_finish(name, base.unwrap_or_default())?;
        if let Some(first) = first {
            self.tied.insert(name.to_owned(), first);
        }
        for layer in &finish.behind {
            if self.enter_finish(layer, MaterialId(0))?.is_none() {
                self.problems
                    .push(format!("{name}: there is no material {layer} for a layer"));
                self.add_material(&Material::default())?;
            }
        }
        Ok(first)
    }

    pub(super) fn or_later(&mut self, outcome: Result<()>) -> Result<()> {
        match outcome {
            Err(error) if is_short(&error) => {
                self.stale = true;
                self.spare = grown(self.spare);
                Ok(())
            }
            outcome => outcome,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spare_room_grows_when_it_was_short_and_then_stops() {
        assert_eq!(grown([64, 32]), [128, 64]);
        assert_eq!(grown([128, 64]), [192, 64]);
        assert_eq!(grown([192, 64]), [192, 64]);
    }
}

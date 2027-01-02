use super::key::Key;
use super::{Actor, Drawn, Show, Solid};
use crate::finish::Finish;
use crate::footing::stops;
use crate::loader::{Surfaces, Wanted};
use crate::shapes;
use crate::shards;
use std::sync::Arc;
use thrust_asset::{MaterialSource, Model};
use thrust_core::math::Affine3A;
use thrust_core::{Error, Result};
use thrust_ecs::{Entity, World};
use thrust_gl::{Instance, Material, Motion, SceneMesh, Visibility};
use thrust_play::{Body, Look, Shape};
use thrust_scene::MeshId;

const SPREAD: u32 = 0x0100_0193;
const UNWRITTEN: (f32, f32) = (1.0, 1.0);

pub(super) struct Garb {
    pub material: Material,
    pub finish: Finish,
    pub wants: Option<Surfaces>,
    pub name: Option<String>,
}

pub(super) fn is_short(error: &Error) -> bool {
    matches!(
        error.code,
        "render.room" | "raster.memory" | "gpu.pool_full" | "gpu.pool_busy"
    )
}

fn painted(look: &Look, source: &MaterialSource, ready: bool) -> Material {
    let maps = if ready {
        Surfaces::of(source).material()
    } else {
        Material::default()
    };
    let own = Finish::of(look).material(false);
    let light = source.emissive.into_iter().fold(0.0, f32::max);
    let shines = light > 0.0 && source.albedo.is_none();
    let color = if shines {
        source.emissive.map(|part| part / light)
    } else {
        source.color
    };
    let is_written = source.arm.is_none() && (source.roughness, source.metal) != UNWRITTEN;
    let (roughness, metal) = if is_written {
        (source.roughness, source.metal)
    } else {
        (own.roughness, own.metal)
    };
    Material {
        normal: maps.normal,
        arm: maps.arm,
        albedo: maps.albedo,
        cutout: source.cutout,
        color,
        emissive: own.emissive.max(light),
        roughness,
        metal,
        ..own
    }
}

fn is_free(world: &World, entity: Entity) -> bool {
    let body = world.get::<Body>(entity);
    body.is_some_and(|body| body.motion != thrust_play::Motion::Fixed)
}

impl Show {
    pub(super) fn solid(&mut self, look: &Look) -> Arc<Solid> {
        let model = if look.shape == Shape::Model {
            look.model.as_str()
        } else {
            ""
        };
        if let Some(solid) = self.solids.get(&(look.shape, model.to_owned())) {
            return solid.clone();
        }
        let model_of = self.models.get(model).cloned();
        #[cfg_attr(not(feature = "live"), allow(unused_mut))]
        let mut solid = Solid {
            own: model_of.is_none().then(|| shapes::build(look.shape)),
            model: model_of,
            #[cfg(feature = "live")]
            bounds: [thrust_core::math::Vec3::ZERO; 2],
        };
        #[cfg(feature = "live")]
        {
            solid.bounds = shapes::bounds(solid.meshes());
        }
        let solid = Arc::new(solid);
        self.solids.insert((look.shape, model.to_owned()), solid.clone());
        solid
    }

    pub(super) fn count_editions(&mut self) {
        if self.counted != self.edition || self.model_editions.is_empty() {
            self.counted = self.edition;
            self.tally = self.tally.wrapping_add(1);
            self.model_editions.clear();
            for (name, model) in &self.models {
                let known = model
                    .materials
                    .iter()
                    .map(|source| self.finishes.get(&source.name));
                let sum = known.fold(0u32, |sum, known| {
                    let own = known.map_or(0, |known| known.0);
                    sum.wrapping_mul(SPREAD).wrapping_add(own)
                });
                self.model_editions.insert(name.clone(), sum);
            }
        }
    }

    pub(super) fn edition_of(&self, look: &Look) -> u32 {
        if !look.material.is_empty() {
            return self.finishes.get(&look.material).map_or(0, |known| known.0);
        }
        if look.shape != Shape::Model {
            return 0;
        }
        self.model_editions.get(&look.model).copied().unwrap_or(0)
    }

    pub(super) fn garb(&self, look: &Look, model: Option<&Model>) -> Vec<Garb> {
        let finished = |name: &str, finish: &Finish| {
            let used = finish.surfaces();
            let ready = self.known.contains(&used);
            Garb {
                material: finish.material(ready),
                finish: finish.clone(),
                wants: (!used.plain() && !ready).then_some(used),
                name: finish.is_tied().then(|| name.to_owned()),
            }
        };
        let named = self.finishes.get(&look.material).map(|known| &known.1);
        match (named, model) {
            (Some(finish), Some(model)) => model
                .materials
                .iter()
                .map(|_| finished(&look.material, finish))
                .collect(),
            (Some(finish), None) => vec![finished(&look.material, finish)],
            (None, None) => vec![finished("", &Finish::of(look))],
            (None, Some(model)) => {
                let one = |source: &MaterialSource| match self.finishes.get(&source.name) {
                    Some((_, finish)) => finished(&source.name, finish),
                    None => Garb {
                        material: painted(look, source, self.known.contains(&Surfaces::of(source))),
                        finish: Finish::of(look),
                        wants: None,
                        name: None,
                    },
                };
                model.materials.iter().map(one).collect()
            }
        }
    }

    pub(super) fn draw(&mut self, look: &Look, key: Key) -> Result<(MeshId, Visibility)> {
        if let Some(drawn) = self.drawn.get_mut(&key) {
            drawn.users += 1;
            return Ok((drawn.mesh, drawn.visibility));
        }
        let model = (look.shape == Shape::Model && !look.model.is_empty()).then(|| look.model.clone());
        if let Some(name) = &model {
            self.loader.ask(Wanted::Model(name.clone()));
            self.flesh(name)?;
        }
        let shape = self.solid(look);
        let model = model.and_then(|name| self.models.get(&name).cloned());
        let sourced = model.as_deref().filter(|_| !shards::is_plain(&look.model));
        let garbs = self.garb(look, sourced);
        let (mut materials, mut own) = (Vec::with_capacity(garbs.len()), Vec::new());
        let mut visibility = Visibility::Solid;
        for garb in garbs {
            if let Some(used) = garb.wants {
                self.loader.ask(Wanted::Surfaces(used));
            }
            let tied = garb.name.as_ref().and_then(|name| self.tied.get(name)).copied();
            let material = match tied {
                Some(material) => material,
                None => {
                    self.stale |= garb.name.is_some();
                    let material = self.add_material(&garb.material)?;
                    self.dress(&garb.finish, &[material])?;
                    own.push(material);
                    material
                }
            };
            materials.push(material);
            if visibility == Visibility::Solid {
                visibility = garb.finish.visibility();
            }
        }
        let number = |part: usize| model.as_ref().map_or(0, |model| model.parts[part].material);
        let parts = shape.meshes().enumerate();
        let mesh = SceneMesh {
            parts: parts
                .map(|(part, mesh)| (materials[number(part)], mesh.clone()))
                .collect(),
            flexible: false,
        };
        let mesh = self.add_mesh(mesh)?;
        self.drawn.insert(
            key,
            Drawn {
                mesh,
                materials: own,
                visibility,
                #[cfg(feature = "live")]
                shape,
                users: 1,
                fixed: self.batch.is_some(),
            },
        );
        Ok((mesh, visibility))
    }

    pub(super) fn leave(&mut self, key: &Key) -> Result<()> {
        let Some(drawn) = self.drawn.get_mut(key) else {
            return Ok(());
        };
        drawn.users = drawn.users.saturating_sub(1);
        if drawn.users == 0
            && !drawn.fixed
            && let Some(drawn) = self.drawn.remove(key)
        {
            self.renderer.remove_mesh(drawn.mesh)?;
            for material in drawn.materials {
                #[cfg(feature = "live")]
                self.worn.remove(&material);
                self.renderer.remove_material(material)?;
            }
        }
        Ok(())
    }

    pub(super) fn drop_actor(&mut self, actor: &Actor) -> Result<()> {
        self.renderer.remove_instance(actor.instance)?;
        self.leave(&actor.key)
    }

    pub(super) fn place(
        &mut self,
        world: &World,
        entity: Entity,
        look: &Look,
        matrix: Affine3A,
    ) -> Result<()> {
        let tally = self.tally;
        if let Some(actor) = self.actors.get_mut(&entity)
            && actor.tally == tally
            && actor.matrix == matrix
            && actor.key.fits(look, actor.key.edition())
        {
            actor.seen = self.round;
            return Ok(());
        }
        let edition = self.edition_of(look);
        let traced = self.renderer.is_traced();
        let old = match self.actors.get_mut(&entity) {
            Some(actor) if actor.key.fits(look, edition) => {
                (actor.seen, actor.tally) = (self.round, tally);
                if actor.matrix == matrix {
                    return Ok(());
                }
                self.movers.insert(entity);
                if actor.guided || !traced {
                    actor.matrix = matrix;
                    self.renderer.guide(actor.instance, Some(matrix));
                    return Ok(());
                }
                self.actors.remove(&entity)
            }
            _ => self.actors.remove(&entity),
        };
        let key = Key::of(look, edition);
        let (mesh, visibility) = self.draw(look, key.clone())?;
        if let Some(old) = old {
            self.drop_actor(&old)?;
        }
        let guided = self.movers.contains(&entity) || is_free(world, entity);
        let instance = self.add_instance(&Instance {
            mesh,
            transform: matrix,
            visibility,
            motion: if guided { Motion::Guided } else { Motion::Still },
        })?;
        self.actors.insert(
            entity,
            Actor {
                key,
                instance,
                matrix,
                guided,
                seen: self.round,
                tally,
            },
        );
        Ok(())
    }

    pub(super) fn place_all(
        &mut self,
        world: &World,
        places: &crate::eye::Known,
        entities: &[Entity],
    ) -> Result<()> {
        let mut above = crate::eye::Above::default();
        for entity in entities {
            let Some(look) = world.get::<Look>(*entity) else {
                continue;
            };
            if !look.hidden {
                let matrix = above.matrix(world, places, *entity);
                self.place(world, *entity, look, matrix)?;
            } else if stops(look, world.get(*entity), world.get(*entity)) {
                self.fetch(std::slice::from_ref(&look.model));
            }
        }
        Ok(())
    }

    pub(super) fn drop_gone(&mut self) -> Result<()> {
        let round = self.round;
        let gone = self.actors.extract_if(|_, actor| actor.seen != round);
        for (entity, actor) in gone.collect::<Vec<_>>() {
            self.movers.remove(&entity);
            self.drop_actor(&actor)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> MaterialSource {
        MaterialSource {
            name: "paint".into(),
            albedo: None,
            normal: None,
            arm: None,
            cutout: false,
            transparent: false,
            color: [1.0; 3],
            roughness: 1.0,
            metal: 1.0,
            emissive: [0.0; 3],
        }
    }

    #[test]
    fn a_model_brings_the_colours_written_in_its_file() {
        let look = Look::default();
        let untold = painted(&look, &source(), true);
        assert_eq!((untold.roughness, untold.metal), (look.roughness, look.metal));
        let red = MaterialSource {
            color: [0.5, 0.1, 0.1],
            roughness: 0.25,
            metal: 0.0,
            ..source()
        };
        let red = painted(&look, &red, true);
        assert_eq!(
            (red.color, red.roughness, red.metal),
            ([0.5, 0.1, 0.1], 0.25, 0.0)
        );
        let lit = MaterialSource {
            color: [0.0; 3],
            emissive: [4.0, 2.0, 0.0],
            ..source()
        };
        let lit = painted(&look, &lit, true);
        assert_eq!((lit.color, lit.emissive), ([1.0, 0.5, 0.0], 4.0));
    }
}

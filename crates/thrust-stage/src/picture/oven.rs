use super::{Show, lamps, worn};
use crate::eye::matrix_of;
use crate::finish::Finish;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;
use thrust_core::math::{Affine3A, Vec3};
use thrust_core::{Error, Result};
use thrust_ecs::{Entity, World};
use thrust_gl::{BakeDesc, Environment, Instance, Material, Motion, SceneDesc, SceneMesh, Visibility, bake};
use thrust_play::{Baked, Lamp, Look, Shape, Weather};

const HOURS: [f32; 7] = [6.6, 8.0, 10.0, 12.0, 14.0, 16.0, 17.4];
const PROBES: f32 = 32_000.0;
const MOST_PROBES: f32 = 200_000.0;
const FINEST: f32 = 0.35;
const WIDE: f32 = 60.0;
const MARGIN: f32 = 1.0;
const RAYS: u32 = 1024;

type Baking = Receiver<Result<Value>>;

#[derive(Default)]
pub struct Oven {
    coming: Option<Baking>,
    pub news: Vec<Value>,
}

type Span = [Vec3; 2];

fn moved([low, high]: Span, matrix: &Affine3A) -> Span {
    let corners = (0..8).map(|corner| {
        let pick = |axis: usize| {
            if corner >> axis & 1 == 0 {
                low[axis]
            } else {
                high[axis]
            }
        };
        matrix.transform_point3(Vec3::new(pick(0), pick(1), pick(2)))
    });
    corners.fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |[low, high], corner| {
        [low.min(corner), high.max(corner)]
    })
}

fn joined(spans: impl Iterator<Item = Span>) -> Option<Span> {
    spans.reduce(|one, other| [one[0].min(other[0]), one[1].max(other[1])])
}

fn around(spans: &[Span]) -> Option<Span> {
    let small = |[low, high]: &&Span| (high.x - low.x).max(high.z - low.z) <= WIDE;
    let found = joined(spans.iter().filter(small).copied()).or_else(|| joined(spans.iter().copied()));
    found.map(|[low, high]| [low - MARGIN, high + MARGIN])
}

fn cell_for([low, high]: Span, wanted: f32) -> f32 {
    let volume = (high - low).max(Vec3::splat(0.1)).element_product();
    let fits = |probes: f32| (volume / probes).cbrt();
    if wanted > 0.0 {
        wanted.max(fits(MOST_PROBES))
    } else {
        fits(PROBES).max(FINEST)
    }
}

fn suns(hour: f32) -> Vec<Vec3> {
    let sun = |hour: f32| {
        let environment = Environment {
            hour,
            ..Environment::default()
        };
        environment.sky().sun
    };
    let hours = HOURS.into_iter().chain([hour.rem_euclid(24.0)]);
    hours.map(sun).filter(|sun| sun.y > 0.0).collect()
}

pub fn area(world: &World, entity: Entity) -> Option<Span> {
    let size = world.get::<Baked>(entity)?.size.abs().max(Vec3::splat(0.1));
    Some([size * -0.5, size * 0.5])
}

impl Show {
    fn still_scene(
        &self,
        world: &World,
        places: &HashMap<u32, Entity>,
        still: &HashSet<Entity>,
    ) -> Result<(SceneDesc, Vec<Span>)> {
        let mut desc = SceneDesc::default();
        let mut spans = Vec::new();
        let mut known = HashMap::new();
        for entity in still {
            let matrix = matrix_of(world, places, *entity);
            if let Some(lamp) = world.get::<Lamp>(*entity) {
                desc.lamps.push(lamps::light(lamp, &matrix));
            }
            let Some(look) = world.get::<Look>(*entity).filter(|look| !look.hidden) else {
                continue;
            };
            let Some(actor) = self.actors.get(entity) else {
                continue;
            };
            let model = match look.shape {
                Shape::Model if look.model.is_empty() => continue,
                Shape::Model => match self.models.get(&look.model) {
                    Some(model) => Some(model),
                    None if self.loader.has_failed(&look.model) => continue,
                    None => return Err(Error::new("light.early", "models are still loading, try again")),
                },
                _ => None,
            };
            let Some(drawn) = self.drawn.get(&actor.key) else {
                continue;
            };
            let mesh = *known.entry(&actor.key).or_insert_with(|| {
                let named = self.finishes.get(&look.material).map(|known| &known.1);
                let own = Finish::of(look);
                let finish = named.unwrap_or(&own);
                let ready = self.known.contains(&finish.surfaces());
                let first = desc.materials.len();
                desc.materials.extend(match model {
                    Some(model) => worn(look, model, named.is_none(), finish, ready),
                    None => vec![finish.material(ready)],
                });
                let number = |part: usize| model.map_or(0, |model| model.parts[part].material);
                let parts = drawn.shape.meshes.iter().enumerate();
                desc.meshes.push(SceneMesh {
                    parts: parts
                        .map(|(part, mesh)| (first + number(part), mesh.clone()))
                        .collect(),
                    flexible: false,
                });
                desc.meshes.len() - 1
            });
            desc.instances.push(standing(mesh, matrix));
            spans.push(moved(drawn.shape.bounds, &matrix));
        }
        for (entity, color, matrix, mesh) in self.grounds.shapes() {
            if !still.contains(&entity) {
                continue;
            }
            let material = desc.materials.len();
            desc.materials.push(Material {
                color,
                roughness: 1.0,
                ..Material::default()
            });
            desc.meshes.push(SceneMesh {
                parts: vec![(material, mesh)],
                flexible: false,
            });
            desc.instances.push(standing(desc.meshes.len() - 1, matrix));
            if let Some((_, bounds)) = self.grounds.bounds(entity) {
                spans.push(moved(bounds, &matrix));
            }
        }
        Ok((desc, spans))
    }

    fn wanted_area(world: &mut World, places: &HashMap<u32, Entity>) -> Result<Option<(Span, f32)>> {
        let mut query = world.query::<(Entity, &Baked), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        let boxed = |entity: &Entity| {
            let span = moved(area(world, *entity)?, &matrix_of(world, places, *entity));
            Some((span, world.get::<Baked>(*entity)?.cell))
        };
        Ok(entities.iter().find_map(boxed))
    }

    pub fn bake(
        &mut self,
        world: &mut World,
        places: &HashMap<u32, Entity>,
        still: &HashSet<Entity>,
        name: &str,
    ) -> Result<()> {
        if self.oven.coming.is_some() {
            return Ok(());
        }
        let wanted = Self::wanted_area(world, places)?;
        let (desc, spans) = self.still_scene(world, places, still)?;
        let found = wanted.or_else(|| Some((around(&spans)?, 0.0)));
        let Some((span, cell)) = found.filter(|_| !desc.instances.is_empty()) else {
            return Err(Error::new("light.empty", "there is nothing that stands still"));
        };
        let hour = world.resource::<Weather>().map_or(12.0, |weather| weather.hour);
        let all = std::thread::available_parallelism().map_or(2, usize::from);
        let order = BakeDesc {
            low: span[0],
            high: span[1],
            cell: cell_for(span, cell),
            rays: RAYS,
            suns: suns(hour),
            threads: all.saturating_sub(2).max(1),
            ..BakeDesc::default()
        };
        let (store, path) = (self.loader.store.clone(), self.light_path(name));
        let (deliver, coming) = channel();
        let things = desc.instances.len();
        std::thread::spawn(move || {
            let begun = Instant::now();
            let done = bake(&desc, &store, &order).and_then(|light| {
                keep(&path, &light.to_bytes())?;
                Ok(json!({
                    "state": "done", "things": things, "probes": light.probes(), "cell": order.cell,
                    "seconds": begun.elapsed().as_secs_f32(), "bytes": light.bytes(),
                }))
            });
            let _ = deliver.send(done);
        });
        self.oven.coming = Some(coming);
        self.oven.news.push(json!({ "state": "baking" }));
        Ok(())
    }

    pub fn unbake(&mut self, name: &str) {
        let _ = std::fs::remove_file(self.light_path(name));
        self.warmth.forget();
    }

    pub(super) fn take_out(&mut self) -> bool {
        let outcome = match self.oven.coming.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => return false,
            Some(Ok(outcome)) => outcome,
            Some(Err(TryRecvError::Disconnected)) => {
                Err(Error::new("light.bake", "the light could not be baked"))
            }
        };
        self.oven.coming = None;
        let news = outcome.unwrap_or_else(|error| {
            self.problems.push(error.message);
            json!({ "state": "failed" })
        });
        self.oven.news.push(news);
        self.warmth.forget();
        true
    }
}

fn standing(mesh: usize, transform: Affine3A) -> Instance {
    Instance {
        mesh,
        transform,
        visibility: Visibility::Solid,
        motion: Motion::Still,
    }
}

fn keep(path: &PathBuf, bytes: &[u8]) -> Result<()> {
    let fresh = path.with_extension("light.new");
    let wrap = || Error::wrap::<std::io::Error>("light.write", path.display());
    std::fs::write(&fresh, bytes).map_err(wrap())?;
    std::fs::rename(&fresh, path).map_err(wrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(low: [f32; 3], high: [f32; 3]) -> Span {
        [low.into(), high.into()]
    }

    #[test]
    fn a_wide_ground_does_not_stretch_the_area() {
        let house = span([0.0, 0.0, 0.0], [10.0, 3.0, 6.0]);
        let ground = span([-100.0, -1.0, -100.0], [100.0, 0.0, 100.0]);
        assert_eq!(around(&[ground, house]), around(&[house]));
        assert!(around(&[ground]).is_some());
        assert!(around(&[]).is_none());
    }

    #[test]
    fn cells_grow_with_the_area_and_never_ask_for_too_many() {
        let room = span([0.0; 3], [8.0, 3.0, 6.0]);
        let town = span([0.0; 3], [400.0, 60.0, 400.0]);
        assert!(cell_for(room, 0.0) == FINEST && cell_for(town, 0.0) > 5.0);
        assert!((400.0 * 60.0 * 400.0) / cell_for(town, 0.1).powi(3) <= MOST_PROBES * 1.01);
        assert_eq!(cell_for(room, 0.5), 0.5);
    }

    #[test]
    fn the_sun_of_the_night_is_left_out() {
        assert_eq!(suns(1.0).len() + 1, suns(11.0).len());
    }
}

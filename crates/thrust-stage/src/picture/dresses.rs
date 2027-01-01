use super::Show;
use super::painter::Painter;
use crate::finish::Finish;
use crate::settings;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thrust_core::{Error, Result};
#[cfg(feature = "live")]
use thrust_ecs::{Entity, World};
use thrust_gl::SurfaceShader;
use thrust_play::shade::{Flaw, Shade, flaws};
#[cfg(feature = "live")]
use thrust_play::{Clock, Look};
use thrust_scene::MaterialId;

#[cfg(feature = "live")]
const PREVIEW: f32 = 15.0;

#[derive(Clone, Default)]
struct Dress {
    text: String,
    shade: Shade,
    index: Option<usize>,
}

#[derive(Clone, Default)]
pub struct Dresses {
    root: PathBuf,
    known: HashMap<String, Dress>,
    made: HashMap<String, usize>,
    #[cfg(feature = "live")]
    pub cover: Option<String>,
    #[cfg(feature = "live")]
    pub warm: bool,
    #[cfg(feature = "live")]
    touched: Option<std::time::Instant>,
    pub news: Vec<(String, Vec<Flaw>)>,
}

fn whole(error: &Error) -> Vec<Flaw> {
    let found = flaws(&error.message);
    if found.is_empty() {
        vec![Flaw {
            line: 1,
            text: error.message.clone(),
        }]
    } else {
        found
    }
}

fn own(name: &str, shade: &Shade) -> SurfaceShader {
    SurfaceShader {
        name: name.to_owned().into(),
        source: shade.source.clone().into(),
    }
}

#[cfg(feature = "rays")]
pub fn sources(root: &Path) -> Vec<SurfaceShader> {
    let mut found = settings::shaders(root);
    found.sort();
    let read = |(name, text): &(String, String)| Some(own(name, &Shade::read(text).ok()?));
    found.iter().filter_map(read).collect()
}

impl Dresses {
    #[cfg(feature = "live")]
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            ..Self::default()
        }
    }

    pub(super) fn make(&mut self, painter: &mut Painter, name: &str, shade: &Shade) -> Result<usize> {
        if let Some(index) = self.made.get(&shade.source) {
            return Ok(*index);
        }
        let index = painter.add_surface_shader(&own(name, shade))?;
        self.made.insert(shade.source.clone(), index);
        Ok(index)
    }

    pub fn worn(&self, finish: &Finish) -> Option<(usize, [f32; 8])> {
        let known = self.known.get(&finish.shader)?;
        let own = |name: &str, index: usize| {
            let value = finish.values.get(name)?;
            let number = value.as_f64().filter(|_| index == 0);
            number
                .or_else(|| value.get(index)?.as_f64())
                .map(|number| number as f32)
        };
        Some((known.index?, known.shade.numbers(own)))
    }

    #[cfg(feature = "live")]
    pub fn moves(&self, finish: &Finish) -> bool {
        let known = self.known.get(&finish.shader);
        known.is_some_and(|known| known.index.is_some() && known.shade.moves)
    }

    #[cfg(feature = "live")]
    pub fn touch(&mut self, now: bool) {
        self.touched = now.then(std::time::Instant::now);
    }

    #[cfg(feature = "live")]
    pub fn is_touched(&self) -> bool {
        self.touched
            .is_some_and(|touched| touched.elapsed().as_secs_f32() < PREVIEW)
    }

    #[cfg(feature = "live")]
    pub fn sources(&self) -> Vec<SurfaceShader> {
        let known = self.known.iter().filter(|(_, known)| known.index.is_some());
        let mut all: Vec<_> = known.collect();
        all.sort_by_key(|(name, _)| name.as_str());
        let made = all.into_iter().map(|(name, known)| own(name, &known.shade));
        made.collect()
    }

    #[cfg(feature = "live")]
    pub fn enter(&mut self, painter: &mut Painter) {
        self.made.clear();
        self.warm = false;
        for (name, mut known) in std::mem::take(&mut self.known) {
            let shade = known.shade.clone();
            known.index = known.index.and_then(|_| self.make(painter, &name, &shade).ok());
            self.known.insert(name, known);
        }
    }

    #[cfg(feature = "live")]
    pub fn differ(&self) -> bool {
        let found = settings::shaders(&self.root);
        let same =
            |(name, text): &(String, String)| self.known.get(name).is_some_and(|known| known.text == *text);
        found.len() != self.known.len() || !found.iter().all(same)
    }
}

impl Show {
    pub fn learn_shaders(&mut self) {
        let found = settings::shaders(&self.dresses.root);
        let mut changed: Vec<String> = Vec::new();
        self.dresses.known.retain(|name, _| {
            let stays = found.iter().any(|(own, _)| own == name);
            if !stays {
                changed.push(name.clone());
            }
            stays
        });
        for (name, text) in found {
            let mut known = self.dresses.known.remove(&name).unwrap_or_default();
            if known.text != text {
                known.text.clone_from(&text);
                let made = Shade::read(&text).map_err(|flaw| vec![flaw]);
                let made = made.and_then(|shade| {
                    let index = self.dresses.make(&mut self.renderer, &name, &shade);
                    if index.as_ref().is_err_and(|error| error.code == "raster.limit") {
                        self.worn_out = true;
                    }
                    known.index = Some(index.map_err(|error| whole(&error))?);
                    known.shade = shade;
                    changed.push(name.clone());
                    Ok(())
                });
                let flaws = made.err().unwrap_or_default();
                self.dresses.news.push((name.clone(), flaws));
            }
            self.dresses.known.insert(name, known);
        }
        for name in &changed {
            self.freshen(name);
        }
    }

    fn freshen(&mut self, shader: &str) {
        for (edition, finish) in self.finishes.values_mut() {
            if finish.shader == shader {
                self.edition += 1;
                *edition = self.edition;
            }
        }
    }

    pub(super) fn dress(&mut self, finish: &Finish, materials: &[MaterialId]) -> Result<()> {
        #[cfg(feature = "live")]
        for material in materials {
            self.worn.insert(*material, finish.clone());
        }
        #[cfg(feature = "live")]
        if self.dresses.cover.is_some() {
            let known = self.dresses.known.get(&finish.shader);
            let shade = known.filter(|known| known.index.is_some());
            let shade = shade.map(|known| known.shade.clone());
            let values = self.dresses.worn(finish).map_or([0.0; 8], |(_, values)| values);
            if let Some(index) = self.covered(shade.as_ref())? {
                let mut materials = materials.iter();
                return materials.try_for_each(|material| self.put_on(*material, index, values));
            }
        }
        let Some((index, values)) = self.dresses.worn(finish) else {
            return Ok(());
        };
        let mut materials = materials.iter();
        materials.try_for_each(|material| self.put_on(*material, index, values))
    }

    #[cfg(feature = "live")]
    pub(super) fn preview_shaders(&mut self, world: &World) {
        let editing = world.resource::<Clock>().is_none_or(|clock| clock.step == 0);
        let moves = |entity: Entity| {
            let look = world.get::<Look>(entity);
            let finish = look.and_then(|look| self.finishes.get(&look.material));
            finish.is_some_and(|(_, finish)| self.dresses.moves(finish))
        };
        let touched = || {
            let mut known = self.finishes.values();
            self.dresses.is_touched() && known.any(|(_, finish)| self.dresses.moves(finish))
        };
        self.moving = editing && (self.near.is_some_and(moves) || touched());
        self.previews |= self.moving;
    }
}

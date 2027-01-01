use super::painter::Painter;
use super::rays::Rays;
use super::{Show, ground};
use crate::needs;
use crate::settings::Fineness;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use thrust_core::{Error, Result};
use thrust_gl::MaterialFlags;
use thrust_platform::GlContext;

const CALM: f32 = 60.0;
const ECHO: u32 = 4;

#[derive(Default)]
pub struct Light {
    coming: Option<Receiver<Result<Rays>>>,
    size: [u32; 2],
    scale: Fineness,
    waiting: Option<std::time::Instant>,
    parked: Option<Box<Rays>>,
    pub news: Option<&'static str>,
    pub trouble: String,
}

impl Show {
    pub fn trace(&mut self, size: [u32; 2], scale: Fineness) {
        let (deliver, coming) = channel();
        let mut looks: Vec<_> = ground::looks().into();
        looks.extend(self.dresses.sources());
        let store = self.loader.store.clone();
        let flags = if needs::wants_rooms(self.dresses.root()) {
            MaterialFlags::INDOOR
        } else {
            MaterialFlags::ALL
        };
        std::thread::spawn(move || {
            let _ = deliver.send(Rays::new(size, scale, &store, looks, flags));
        });
        self.light = Light {
            coming: Some(coming),
            size,
            scale,
            news: Some("preparing"),
            ..Light::default()
        };
    }

    pub fn shaders_changed(&mut self) {
        if !self.dresses.differ() {
            return;
        }
        if self.renderer.is_fixed() {
            self.worn_out = true;
            return;
        }
        self.learn_shaders();
        self.dresses.touch(true);
        let parked = self.light.parked.take().is_some();
        if parked || self.light.coming.take().is_some() || self.light.waiting.is_some() {
            self.trace_later(self.light.scale);
        }
    }

    pub fn trace_later(&mut self, scale: Fineness) {
        self.light = Light {
            waiting: Some(std::time::Instant::now()),
            size: self.light.size,
            scale,
            news: Some("plain"),
            ..Light::default()
        };
    }

    pub fn tracing(&self) -> Option<Fineness> {
        let light = &self.light;
        let coming = light.coming.is_some() || light.waiting.is_some() || light.parked.is_some();
        let wanted = self.renderer.is_fixed() || coming;
        wanted.then_some(light.scale)
    }

    pub(super) fn refresh(&mut self) {
        self.cast.forget();
        self.skies.wear_again();
        for (edition, finish) in self.finishes.values_mut() {
            if !finish.shader.is_empty() {
                self.edition += 1;
                *edition = self.edition;
            }
        }
    }

    pub fn note_size(&mut self, size: [u32; 2]) {
        self.light.size = size;
    }

    pub fn park_rays(&mut self, context: GlContext, size: [u32; 2]) -> Result<()> {
        if !self.renderer.is_fixed() {
            return Ok(());
        }
        let plain = Self::plain(context, size, &self.root)?;
        self.light.size = size;
        if let Painter::Rays(rays) = self.change(plain)? {
            self.light.parked = Some(rays);
        }
        Ok(())
    }

    pub fn wake_rays(&mut self, size: [u32; 2]) -> Result<()> {
        self.light.size = size;
        self.light.parked.take().map_or(Ok(()), |rays| self.wear(rays))
    }

    fn wear(&mut self, mut rays: Box<Rays>) -> Result<()> {
        rays.resize(self.light.size)?;
        self.change(Painter::Rays(rays)).map(|_| ())
    }

    fn change(&mut self, next: Painter) -> Result<Painter> {
        let old = std::mem::replace(&mut self.renderer, next);
        self.wells.clear();
        self.scans.forget();
        self.screens.forget();
        self.grounds = ground::Grounds::default();
        let dresses = self.dresses.clone();
        self.dresses.enter(&mut self.renderer);
        self.refresh();
        if let Err(error) = self.rebuild(None) {
            self.renderer = old;
            self.wells.clear();
            self.dresses = dresses;
            self.refresh();
            self.grounds = ground::Grounds::default();
            self.rebuild(None)?;
            return Err(error);
        }
        Ok(old)
    }

    pub(super) fn switch_light(&mut self) -> bool {
        let waited = self.light.waiting.map(|since| since.elapsed().as_secs_f32());
        if waited.is_some_and(|waited| waited > CALM) {
            self.trace(self.light.size, self.light.scale);
        }
        let outcome = match self.light.coming.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => return false,
            Some(Ok(outcome)) => outcome,
            Some(Err(TryRecvError::Disconnected)) => {
                Err(Error::new("stage.rays", "traced light could not be prepared"))
            }
        };
        self.light.coming = None;
        let worn = outcome.and_then(|rays| {
            let rays = Box::new(rays);
            if self.dresses.cover.is_some() {
                self.light.parked = Some(rays);
                return Ok(());
            }
            self.wear(rays)
        });
        self.light.news = Some(if worn.is_ok() { "traced" } else { "plain" });
        if let Err(error) = worn {
            let why = if error.code == "shader.compiler" {
                "the shader compiler is missing, run tools/setup-sdk.sh in ThrustEngine"
            } else {
                &error.message
            };
            why.clone_into(&mut self.light.trouble);
            self.problems.push(format!("traced light: {why}"));
        }
        true
    }

    pub fn unsettle(&mut self) {
        self.renderer.unsettle();
        self.echo = ECHO;
    }

    pub fn is_settling(&self) -> bool {
        self.echo > 0 || self.renderer.is_settling() || self.screens.is_unsettled()
    }
}

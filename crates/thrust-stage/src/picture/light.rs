use super::painter::Painter;
use super::rays::Rays;
use super::{Show, ground};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use thrust_core::{Error, Result};
use thrust_gl::MaterialFlags;

const CALM: f32 = 60.0;

#[derive(Default)]
pub struct Light {
    coming: Option<Receiver<Result<Rays>>>,
    size: [u32; 2],
    scale: f32,
    waiting: Option<std::time::Instant>,
    pub news: Option<&'static str>,
}

impl Show {
    pub fn trace(&mut self, size: [u32; 2], scale: f32) {
        let (deliver, coming) = channel();
        let mut looks: Vec<_> = ground::looks().into();
        looks.extend(self.dresses.sources());
        let store = self.loader.store.clone();
        std::thread::spawn(move || {
            let _ = deliver.send(Rays::new(size, scale, &store, looks, MaterialFlags::ALL));
        });
        self.light = Light {
            coming: Some(coming),
            size,
            scale,
            news: Some("preparing"),
            waiting: None,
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
        if self.light.coming.take().is_some() || self.light.waiting.is_some() {
            self.trace_later(self.light.scale);
        }
    }

    pub fn trace_later(&mut self, scale: f32) {
        self.light = Light {
            waiting: Some(std::time::Instant::now()),
            size: self.light.size,
            scale,
            news: Some("plain"),
            ..Light::default()
        };
    }

    pub fn tracing(&self) -> Option<f32> {
        let light = &self.light;
        let wanted = self.renderer.is_fixed() || light.coming.is_some() || light.waiting.is_some();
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

    fn wear(&mut self, mut rays: Rays) -> Result<()> {
        rays.resize(self.light.size)?;
        let plain = std::mem::replace(&mut self.renderer, Painter::Rays(Box::new(rays)));
        self.scans.forget();
        self.screens.forget();
        self.grounds = ground::Grounds::default();
        let dresses = self.dresses.clone();
        self.dresses.enter(&mut self.renderer);
        self.refresh();
        let traced = self.rebuild();
        if traced.is_err() {
            self.renderer = plain;
            self.dresses = dresses;
            self.refresh();
            self.grounds = ground::Grounds::default();
            self.rebuild()?;
        }
        traced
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
        let worn = outcome.and_then(|rays| self.wear(rays));
        self.light.news = Some(if worn.is_ok() { "traced" } else { "plain" });
        if let Err(error) = worn {
            let why = if error.code == "shader.compiler" {
                "the shader compiler is missing, run tools/setup-sdk.sh in ThrustEngine"
            } else {
                &error.message
            };
            self.problems.push(format!("traced light: {why}"));
        }
        true
    }

    pub fn unsettle(&mut self) {
        self.renderer.unsettle();
    }

    pub fn is_settling(&self) -> bool {
        self.renderer.is_settling() || self.screens.is_unsettled()
    }
}

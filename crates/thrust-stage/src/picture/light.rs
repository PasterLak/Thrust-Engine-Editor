use super::painter::Painter;
use super::rays::Rays;
use super::{Show, ground};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use thrust_core::{Error, Result};

#[derive(Default)]
pub struct Light {
    coming: Option<Receiver<Result<Rays>>>,
    size: [u32; 2],
    pub news: Option<&'static str>,
}

impl Show {
    pub fn trace(&mut self, size: [u32; 2], scale: f32) {
        let (deliver, coming) = channel();
        let (store, looks) = (self.loader.store.clone(), ground::looks().into());
        std::thread::spawn(move || {
            let _ = deliver.send(Rays::new(size, scale, &store, looks));
        });
        self.light = Light {
            coming: Some(coming),
            size,
            news: Some("preparing"),
        };
    }

    pub fn note_size(&mut self, size: [u32; 2]) {
        self.light.size = size;
    }

    fn wear(&mut self, mut rays: Rays) -> Result<()> {
        rays.resize(self.light.size)?;
        let plain = std::mem::replace(&mut self.renderer, Painter::Rays(Box::new(rays)));
        self.grounds = ground::Grounds::default();
        let traced = self.rebuild();
        if traced.is_err() {
            self.renderer = plain;
            self.grounds = ground::Grounds::default();
            self.rebuild()?;
        }
        traced
    }

    pub(super) fn switch_light(&mut self) -> bool {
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
        self.renderer.is_settling()
    }
}

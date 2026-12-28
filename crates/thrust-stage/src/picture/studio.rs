use super::draft::Draft;
use super::painter::Painter;
use super::rays::Rays;
use super::{Show, ground};
use crate::eye::Eye;
use crate::settings::Fineness;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use thrust_asset::{AssetStore, save_hdr, save_png};
use thrust_core::{Error, Result};
use thrust_ecs::World;
use thrust_gl::{Environment, View};
use thrust_render::{StillDesc, StillProgress};

const LARGEST: u64 = 7680;
const BETWEEN: Duration = Duration::from_millis(250);

#[derive(Clone)]
pub struct Order {
    pub size: [u32; 2],
    pub samples: u32,
    pub noise: Option<f32>,
    pub light: bool,
    pub file: PathBuf,
}

impl Order {
    pub fn read(message: &Value) -> Option<Self> {
        let whole = |name: &str| message.get(name).and_then(Value::as_u64);
        let side = |name: &str| whole(name).map(|side| side.clamp(16, LARGEST) as u32);
        let noise = message.get("noise").and_then(Value::as_f64);
        Some(Self {
            size: [side("width")?, side("height")?],
            samples: whole("samples")?.clamp(2, 65_536) as u32,
            noise: noise.map(|noise| noise as f32),
            light: message.get("light").and_then(Value::as_bool) == Some(true),
            file: message.get("file").and_then(Value::as_str)?.into(),
        })
    }
}

#[derive(Default)]
pub struct Studio {
    working: Option<Receiver<Value>>,
    enough: Arc<AtomicBool>,
    pub shot: Option<(View, Environment)>,
}

impl Studio {
    pub fn is_busy(&self) -> bool {
        self.working.is_some()
    }

    pub fn finish(&self) {
        self.enough.store(true, Ordering::Relaxed);
    }

    pub fn news(&mut self) -> Vec<Value> {
        let mut news = Vec::new();
        while let Some(working) = &self.working {
            match working.try_recv() {
                Ok(told) => news.push(told),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.working = None,
            }
        }
        news
    }
}

fn keep(order: &Order, size: [u32; 2], pixels: &[u8], light: &[[f32; 3]]) -> Result<()> {
    if let Some(folder) = order.file.parent() {
        std::fs::create_dir_all(folder).map_err(Error::wrap("stage.still", "folder for pictures"))?;
    }
    save_png(&order.file, size, pixels)?;
    if order.light {
        save_hdr(&order.file.with_extension("hdr"), size, light)?;
    }
    Ok(())
}

struct Sitting {
    order: Order,
    draft: Draft,
    store: Arc<AssetStore>,
    shot: (View, Environment),
    enough: Arc<AtomicBool>,
}

impl Sitting {
    fn expose(self, tell: &Sender<Value>) -> Result<Value> {
        let begun = Instant::now();
        let order = &self.order;
        let stopped = || self.enough.load(Ordering::Relaxed);
        let looks = self.draft.looks.clone();
        let mut rays = Rays::new(
            order.size,
            Fineness::default(),
            &self.store,
            looks,
            self.draft.flags(),
        )?;
        if stopped() {
            return Ok(json!({ "state": "stopped" }));
        }
        rays.pose(&self.draft, &self.store)?;
        let mut told: Option<Instant> = None;
        let desc = StillDesc {
            samples: order.samples,
            noise: order.noise,
            ..StillDesc::default()
        };
        let watch = |progress: &StillProgress| {
            if told.is_none_or(|told| told.elapsed() > BETWEEN) {
                told = Some(Instant::now());
                let _ = tell.send(json!({
                    "state": "working", "samples": progress.samples, "of": order.samples,
                }));
            }
            !stopped()
        };
        let still = rays.still(&self.shot.0, &self.shot.1, &desc, watch)?;
        keep(order, still.size, &still.pixels, &still.light)?;
        Ok(json!({
            "state": "done", "samples": still.samples, "of": order.samples, "noise": still.noise,
            "seconds": begun.elapsed().as_secs_f32(), "file": order.file.to_string_lossy(),
        }))
    }
}

pub fn failure(error: &Error) -> Value {
    json!({ "state": "failed", "code": error.code, "text": error.message })
}

impl Show {
    pub fn shoot(
        &mut self,
        order: Order,
        world: &mut World,
        eye: Eye,
        [time, delta]: [f32; 2],
    ) -> Result<()> {
        if self.studio.is_busy() {
            return Err(Error::new("stage.still", "a picture is being rendered already"));
        }
        if order.file.exists() {
            return Err(Error::new("stage.still", "a file with this name exists already"));
        }
        let (draft, shot) = self.pose(world, eye, [time, delta])?;
        let (tell, working) = channel();
        let enough = Arc::<AtomicBool>::default();
        self.studio.working = Some(working);
        self.studio.enough = enough.clone();
        let sitting = Sitting {
            order,
            draft,
            store: self.loader.store.clone(),
            shot,
            enough,
        };
        std::thread::spawn(move || {
            let outcome = sitting.expose(&tell);
            let _ = tell.send(outcome.unwrap_or_else(|error| failure(&error)));
        });
        Ok(())
    }

    fn pose(
        &mut self,
        world: &mut World,
        eye: Eye,
        [time, delta]: [f32; 2],
    ) -> Result<(Draft, (View, Environment))> {
        self.collect();
        let plain = std::mem::replace(&mut self.renderer, Painter::Draft(Box::default()));
        let dresses = self.dresses.clone();
        self.dresses.enter(&mut self.renderer);
        self.renew_all();
        self.studio.shot = None;
        let posed = self
            .rebuild(None)
            .and_then(|()| self.populate(world, delta))
            .and_then(|()| self.render(world, eye, time, delta));
        let draft = std::mem::replace(&mut self.renderer, plain);
        self.dresses = dresses;
        self.renew_all();
        self.rebuild(None)?;
        posed?;
        match (draft, self.studio.shot) {
            (Painter::Draft(mut draft), Some(shot)) => {
                draft.tidy();
                Ok((*draft, shot))
            }
            _ => Err(Error::new("stage.still", "the scene could not be handed over")),
        }
    }

    fn renew_all(&mut self) {
        self.grounds = ground::Grounds::default();
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_needs_a_size_and_a_file_and_keeps_to_limits() {
        let whole = json!({ "width": 99_999, "height": 720, "samples": 64, "file": "a.png", "noise": 0.02 });
        let order = Order::read(&whole).unwrap();
        assert_eq!((order.size, order.samples), ([7680, 720], 64));
        assert!(!order.light && order.noise == Some(0.02));
        assert!(Order::read(&json!({ "width": 10 })).is_none());
    }
}

use crate::picture::rays::Rays;
use crate::picture::shader_sources;
use crate::settings;
use crate::settings::Fineness;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;
use thrust_asset::AssetStore;
use thrust_core::{Error, Result};
use thrust_gl::MaterialFlags;
use thrust_gpu::{Gpu, GpuConfig, Pacing, PipelineProgress};
use thrust_platform::Window;
use thrust_scene::Canvas;

pub const PACK: &str = "light.pack";
const BAR: [u32; 2] = [480, 6];
const DARK: [u8; 4] = [0, 0, 0, 255];
const TRACK: [u8; 4] = [40, 40, 44, 255];
const FULL: [u8; 4] = [235, 235, 240, 255];
const APPROACH: f32 = 0.08;
const SLOW: f32 = 6.0;

pub struct Coming {
    rays: Receiver<Result<Rays>>,
    progress: Arc<PipelineProgress>,
    begun: Instant,
    shown: f32,
}

pub fn is_wanted(folder: &Path, settings: &Value) -> bool {
    settings.get("light").and_then(Value::as_str) == Some("traced") && folder.join(PACK).is_file()
}

pub fn pack(folder: &Path) -> Result<()> {
    let cache = std::env::temp_dir().join(format!("thrust-light-{}", std::process::id()));
    let store = Arc::new(AssetStore::folder(folder, &cache));
    let made = Rays::new(
        [64; 2],
        Fineness::default(),
        &store,
        shader_sources(folder),
        MaterialFlags::ALL,
    )
    .and_then(|_| store.export(&folder.join(PACK)));
    let _ = std::fs::remove_dir_all(&cache);
    made
}

impl Coming {
    pub fn begin(window: &Window, folder: &Path, steady: bool) -> Result<Self> {
        let mut gpu = Gpu::new(GpuConfig { validation: false }, Some(window))?;
        gpu.set_pacing(if steady { Pacing::Steady } else { Pacing::Immediate })?;
        let progress = gpu.pipeline_progress();
        let store = Arc::new(AssetStore::pack(&folder.join(PACK))?);
        let scale = settings::traced(folder).unwrap_or_default();
        let (looks, window) = (shader_sources(folder), window.clone());
        let upscaler = settings::upscaler(folder);
        let (deliver, rays) = channel();
        std::thread::spawn(move || {
            let made = Rays::on_window(gpu, window, scale, &store, looks, MaterialFlags::ALL);
            let made = made.map(|mut rays| {
                if let Some(Err(error)) = upscaler.map(|upscaler| rays.upscale(upscaler)) {
                    eprintln!("upscaler: {error}");
                }
                rays
            });
            let _ = deliver.send(made);
        });
        Ok(Self {
            rays,
            progress,
            begun: Instant::now(),
            shown: 0.0,
        })
    }

    pub fn take(&self) -> Option<Result<Rays>> {
        match self.rays.try_recv() {
            Ok(rays) => Some(rays),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(Error::new(
                "game.light",
                "traced light could not be prepared",
            ))),
        }
    }

    pub fn show(&mut self, window: &Window) {
        if window.size().contains(&0) {
            return;
        }
        let [done, total] = self.progress.counts().map(|count| count as f32);
        let seconds = self.begun.elapsed().as_secs_f32();
        let start = 0.1 * seconds / (seconds + SLOW);
        let share = start + 0.9 * done / total.max(1.0);
        self.shown += (share - self.shown).max(0.0) * APPROACH;
        let mut canvas = Canvas::blank(BAR);
        canvas.clear(DARK);
        let bar = |part: f32| [0.0, 0.0, BAR[0] as f32 * part, BAR[1] as f32];
        let round = BAR[1] as f32 * 0.5;
        canvas.round(bar(1.0), round, TRACK);
        canvas.round(bar(self.shown.clamp(0.02, 1.0)), round, FULL);
        window.show_picture(canvas.pixels(), BAR);
    }
}

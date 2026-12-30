use crate::curtain::{Curtain, Stage};
use crate::needs;
use crate::picture::rays::Rays;
use crate::picture::shader_sources;
use crate::settings;
use crate::settings::Fineness;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use thrust_asset::AssetStore;
use thrust_core::{Error, Result};
use thrust_gl::MaterialFlags;
use thrust_gpu::{Gpu, GpuConfig, Pacing, PipelineProgress};
use thrust_platform::Window;

pub const PACK: &str = "light.pack";

const FLAGS: &str = "stage/flags";

fn kept(store: &AssetStore) -> MaterialFlags {
    let bytes = store.embedded(FLAGS).ok();
    let number = bytes.and_then(|bytes| Some(u64::from_le_bytes(bytes.try_into().ok()?)));
    number.map_or(MaterialFlags::ALL, MaterialFlags)
}

pub struct Coming {
    rays: Receiver<Result<Rays>>,
    progress: Arc<PipelineProgress>,
    curtain: Curtain,
}

#[cfg(feature = "vr")]
pub fn store_for(folder: &Path, usual: &Arc<AssetStore>) -> Result<(Arc<AssetStore>, MaterialFlags)> {
    if !folder.join(PACK).is_file() {
        return Ok((usual.clone(), MaterialFlags::ALL));
    }
    let store = Arc::new(AssetStore::pack(&folder.join(PACK))?);
    let flags = kept(&store);
    Ok((store, flags))
}

pub fn is_wanted(folder: &Path, settings: &Value) -> bool {
    settings.get("light").and_then(Value::as_str) == Some("traced") && folder.join(PACK).is_file()
}

pub fn pack(folder: &Path) -> Result<()> {
    let cache = std::env::temp_dir().join(format!("thrust-light-{}", std::process::id()));
    let store = Arc::new(AssetStore::folder(folder, &cache));
    let flags = needs::of(folder);
    store.embed(FLAGS, flags.0.to_le_bytes().to_vec());
    let made = Rays::new(
        [64; 2],
        Fineness::default(),
        &store,
        shader_sources(folder),
        flags,
    )
    .and_then(|_| store.export(&folder.join(PACK)));
    let _ = std::fs::remove_dir_all(&cache);
    made
}

impl Coming {
    pub fn begin(window: &Window, folder: &Path, steady: bool, mut curtain: Curtain) -> Result<Self> {
        curtain.show(window, Stage::Device);
        let mut gpu = Gpu::new(GpuConfig { validation: false }, Some(window))?;
        gpu.set_pacing(if steady { Pacing::Steady } else { Pacing::Immediate })?;
        let progress = gpu.pipeline_progress();
        let store = Arc::new(AssetStore::pack(&folder.join(PACK))?);
        let scale = settings::traced(folder).unwrap_or_default();
        let (looks, window) = (shader_sources(folder), window.clone());
        let upscaler = settings::upscaler(folder);
        let flags = kept(&store);
        let (deliver, rays) = channel();
        std::thread::spawn(move || {
            let made = Rays::on_window(gpu, window, scale, &store, looks, flags);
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
            curtain,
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
        self.curtain.show(window, Stage::Shaders(self.progress.counts()));
    }

    pub fn curtain(self) -> Curtain {
        self.curtain
    }
}

use crate::picture::cast::Body;
use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use thrust_asset::{
    AssetStore, Backdrop, Detail, Model, Splats, TextureJob, TextureKind, load_model, load_rig, load_texture,
};
use thrust_core::{Error, Result};
use thrust_gl::Material;
use thrust_video::Reel;

const LARGEST_SIDE: u32 = 2048;
const MOST_THREADS: usize = 6;
const MOST_TRIES: usize = 3;
const PAUSE: std::time::Duration = std::time::Duration::from_millis(50);

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Surfaces {
    pub albedo: Option<String>,
    pub normal: Option<String>,
    pub arm: Option<String>,
    pub cutout: bool,
}

impl Surfaces {
    pub fn plain(&self) -> bool {
        self.albedo.is_none() && self.normal.is_none() && self.arm.is_none()
    }

    pub fn material(&self) -> Material {
        Material {
            albedo: self.albedo.clone(),
            normal: self.normal.clone(),
            arm: self.arm.clone(),
            cutout: self.cutout,
            ..Material::default()
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Wanted {
    Model(String),
    Rig(String),
    Surfaces(Surfaces),
    Sky(String),
    Scan(String),
    Film(String),
}

pub enum Loaded {
    Model(Arc<Model>),
    Rig(Arc<Body>),
    Surfaces,
    Sky(Arc<Backdrop>),
    Scan(Splats),
    Film(Reel),
}

pub struct Loader {
    pub store: Arc<AssetStore>,
    orders: Sender<Wanted>,
    done: Receiver<(Wanted, Result<Loaded>)>,
    pub left: usize,
    asked: HashSet<Wanted>,
    failed: Vec<Wanted>,
    again: HashSet<Wanted>,
    #[cfg(feature = "live")]
    folder: std::path::PathBuf,
}

#[cfg(feature = "live")]
fn rests_on(wanted: &Wanted, touched: &[&str]) -> bool {
    match wanted {
        Wanted::Model(path) | Wanted::Rig(path) => {
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            let own = |touched: &&str| {
                let inside = touched
                    .strip_prefix(folder)
                    .is_some_and(|rest| rest.starts_with('/'));
                *touched == path || (folder.contains('/') && inside)
            };
            touched.iter().any(own)
        }
        Wanted::Sky(path) | Wanted::Scan(path) | Wanted::Film(path) => touched.contains(&path.as_str()),
        Wanted::Surfaces(used) => {
            let mut maps = [&used.albedo, &used.normal, &used.arm].into_iter().flatten();
            maps.any(|map| touched.contains(&map.as_str()))
        }
    }
}

fn warm(store: &AssetStore, path: &Option<String>, kind: TextureKind) -> Result<()> {
    let Some(path) = path.clone() else {
        return Ok(());
    };
    load_texture(&TextureJob { path, kind }, store, LARGEST_SIDE).map(|_| ())
}

fn load(store: &AssetStore, assets: &Path, wanted: &Wanted) -> Result<Loaded> {
    match wanted {
        Wanted::Film(path) => {
            let bytes = std::fs::read(assets.join(path)).map_err(Error::wrap("stage.film", path))?;
            Ok(Loaded::Film(Reel::new(bytes)?))
        }
        Wanted::Scan(path) => Ok(Loaded::Scan(Splats::load(&assets.join(path))?)),
        Wanted::Sky(path) => Ok(Loaded::Sky(Arc::new(Backdrop::load(&assets.join(path))?))),
        Wanted::Surfaces(surfaces) => {
            warm(store, &surfaces.albedo, TextureKind::Color)?;
            warm(store, &surfaces.normal, TextureKind::Normal)?;
            warm(store, &surfaces.arm, TextureKind::Data)?;
            Ok(Loaded::Surfaces)
        }
        Wanted::Rig(path) => Ok(Loaded::Rig(Arc::new(Body::new(load_rig(store, path)?)))),
        Wanted::Model(path) => {
            let model = load_model(store, path, Detail::Full)?;
            thrust_core::parallel::map(&model.materials, |material| {
                let color = if material.cutout {
                    TextureKind::ColorCutout
                } else {
                    TextureKind::Color
                };
                warm(store, &material.albedo, color)?;
                warm(store, &material.normal, TextureKind::Normal)?;
                warm(store, &material.arm, TextureKind::Data)
            })?;
            Ok(Loaded::Model(Arc::new(model)))
        }
    }
}

fn load_shared(store: &AssetStore, assets: &Path, wanted: &Wanted) -> Result<Loaded> {
    for _ in 0..MOST_TRIES {
        match load(store, assets, wanted) {
            Err(error) if error.code == "asset.write" => thread::sleep(PAUSE),
            outcome => return outcome,
        }
    }
    load(store, assets, wanted)
}

impl Loader {
    pub fn new(assets: &Path, cache: &Path) -> Result<Self> {
        let store = Arc::new(AssetStore::folder(assets, cache));
        let (orders, waiting) = channel::<Wanted>();
        let waiting = Arc::new(Mutex::new(waiting));
        let (deliver, done) = channel();
        let threads = thread::available_parallelism().map_or(2, usize::from) / 2;
        for number in 0..threads.clamp(1, MOST_THREADS) {
            let (store, waiting, deliver) = (store.clone(), waiting.clone(), deliver.clone());
            let assets = assets.to_owned();
            let work = move || {
                loop {
                    let next = waiting.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(wanted) = next else { break };
                    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        load_shared(&store, &assets, &wanted)
                    }));
                    let outcome = outcome
                        .unwrap_or_else(|payload| Err(Error::panicked("stage.asset", payload.as_ref())));
                    if deliver.send((wanted, outcome)).is_err() {
                        break;
                    }
                }
            };
            thread::Builder::new()
                .name(format!("assets-{number}"))
                .spawn(work)
                .map_err(Error::wrap("stage.thread", "asset loader"))?;
        }
        Ok(Self {
            store,
            orders,
            done,
            left: 0,
            asked: HashSet::new(),
            failed: Vec::new(),
            again: HashSet::new(),
            #[cfg(feature = "live")]
            folder: assets.to_owned(),
        })
    }

    pub fn ask(&mut self, wanted: Wanted) {
        if self.asked.insert(wanted.clone()) {
            self.order(wanted);
        }
    }

    fn order(&mut self, wanted: Wanted) {
        if self.orders.send(wanted).is_ok() {
            self.left += 1;
        }
    }

    pub fn take(&mut self) -> Option<(Wanted, Result<Loaded>)> {
        let next = self.done.try_recv().ok()?;
        self.left = self.left.saturating_sub(1);
        Some(next)
    }

    pub fn failed(&mut self, wanted: Wanted) -> bool {
        let gone = self.again.remove(&wanted);
        if gone {
            self.asked.remove(&wanted);
        } else {
            self.failed.push(wanted);
        }
        !gone
    }

    #[cfg(feature = "live")]
    pub fn has_failed(&self, model: &str) -> bool {
        self.failed
            .iter()
            .any(|wanted| matches!(wanted, Wanted::Model(path) if path == model))
    }

    #[cfg(feature = "live")]
    pub fn has(&self, used: &Surfaces) -> bool {
        let mut maps = [&used.albedo, &used.normal, &used.arm].into_iter().flatten();
        maps.all(|map| self.folder.join(map).is_file())
    }

    #[cfg(feature = "live")]
    pub fn renew(&mut self, touched: &[&str]) {
        for wanted in self.failed.drain(..) {
            self.asked.remove(&wanted);
        }
        let touched = self.asked.iter().filter(|wanted| rests_on(wanted, touched));
        for wanted in touched.cloned().collect::<Vec<_>>() {
            self.again.insert(wanted.clone());
            self.order(wanted);
        }
    }
}

#[cfg(all(test, feature = "live"))]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_left_is_reported_only_when_asked_for_again() {
        let root = std::env::temp_dir().join(format!("thrust-loader-{}", std::process::id()));
        let mut loader = Loader::new(&root, &root.join("cache")).unwrap();
        let wanted = Wanted::Model("gone.glb".into());
        loader.ask(wanted.clone());
        loader.renew(&["gone.glb"]);
        assert!(!loader.failed(wanted.clone()) && !loader.asked.contains(&wanted));
        loader.ask(wanted.clone());
        assert!(loader.failed(wanted));
        let used = |albedo: &str| Surfaces {
            albedo: Some(albedo.into()),
            normal: None,
            arm: None,
            cutout: false,
        };
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.png"), "x").unwrap();
        assert!(loader.has(&used("a.png")) && !loader.has(&used("b.png")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_what_rests_on_a_file_is_loaded_again() {
        let model = Wanted::Model("models/chair/chair.gltf".into());
        assert!(rests_on(&model, &["models/chair/textures/wood.jpg"]));
        assert!(!rests_on(&model, &["models/chair2/a.bin", "textures/a.png"]));
        assert!(!rests_on(
            &Wanted::Model("models/a.glb".into()),
            &["models/b.glb"]
        ));
        let surfaces = Wanted::Surfaces(Surfaces {
            albedo: Some("textures/a.png".into()),
            normal: None,
            arm: None,
            cutout: false,
        });
        assert!(rests_on(&surfaces, &["textures/a.png"]) && !rests_on(&surfaces, &["textures/b.png"]));
    }
}

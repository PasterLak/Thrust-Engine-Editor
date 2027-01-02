use crate::coarse;
use crate::picture::cast::Body;
use crate::wide::{self, Field, Print};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Instant;
use thrust_asset::{
    AssetStore, Backdrop, LightProfile, MaterialSource, Model, Splats, TextureJob, TextureKind, load_rig,
    load_texture_as,
};
use thrust_core::{Error, Result};
#[cfg(feature = "rays")]
use thrust_ecs::{Entity, World};
use thrust_gl::{Material, Room};
#[cfg(feature = "rays")]
use thrust_play::{Look, Shape};
use thrust_video::Reel;

pub const PACK: &str = "assets.pack";
const GLANCE: u32 = 4;
const MOST_THREADS: usize = 6;
const MOST_TRIES: usize = 3;
const LATER_TRIES: usize = 20;
const LATER: std::time::Duration = std::time::Duration::from_millis(250);
const PAUSE: std::time::Duration = std::time::Duration::from_millis(50);

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Surfaces {
    pub albedo: Option<String>,
    pub normal: Option<String>,
    pub arm: Option<String>,
    pub height: Option<String>,
    pub cutout: bool,
}

impl Surfaces {
    pub fn plain(&self) -> bool {
        self.maps().next().is_none()
    }

    pub fn of(source: &MaterialSource) -> Self {
        Self {
            albedo: source.albedo.clone(),
            normal: source.normal.clone(),
            arm: source.arm.clone(),
            height: None,
            cutout: source.cutout,
        }
    }

    pub fn maps(&self) -> impl Iterator<Item = &String> {
        let maps = [&self.albedo, &self.normal, &self.arm, &self.height];
        maps.into_iter().flatten()
    }

    pub fn material(&self) -> Material {
        Material {
            albedo: self.albedo.clone(),
            normal: self.normal.clone(),
            arm: self.arm.clone(),
            height: self.height.clone(),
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
    Field(String),
    Prints(String),
    Rooms(String),
    Glimmer(String),
    Profile(String),
}

pub enum Loaded {
    Model(Arc<Model>),
    Rig(Arc<Body>),
    Surfaces,
    Sky(Arc<Backdrop>),
    Scan(Splats),
    Film(Reel),
    Field(Arc<Field>),
    Prints(Arc<Vec<Print>>),
    Rooms(Arc<Vec<Room>>),
    Glimmer(Arc<Vec<u32>>),
    Profile(Arc<LightProfile>),
}

pub struct Loader {
    pub store: Arc<AssetStore>,
    orders: Sender<Wanted>,
    done: Receiver<(Wanted, Result<Loaded>)>,
    arrived: VecDeque<(Wanted, Result<Loaded>)>,
    pub left: usize,
    asked: HashSet<Wanted>,
    failed: Vec<Wanted>,
    tried: HashMap<String, (usize, Instant)>,
    again: HashSet<Wanted>,
    #[cfg(feature = "live")]
    folder: std::path::PathBuf,
}

#[cfg(feature = "live")]
fn holder(map: &str) -> &str {
    match map.rsplit_once('#') {
        Some((file, _))
            if [".glb", ".gltf"]
                .iter()
                .any(|end| file.to_lowercase().ends_with(end)) =>
        {
            file
        }
        _ => map,
    }
}

#[cfg(feature = "live")]
fn rests_on(wanted: &Wanted, touched: &[&str]) -> bool {
    match wanted {
        Wanted::Model(path) | Wanted::Rig(path) => {
            let path = coarse::parted(crate::shards::source(path)).0;
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            let own = |touched: &&str| {
                let inside = touched
                    .strip_prefix(folder)
                    .is_some_and(|rest| rest.starts_with('/'));
                **touched == *path || (folder.contains('/') && inside)
            };
            touched.iter().any(own)
        }
        Wanted::Sky(path)
        | Wanted::Scan(path)
        | Wanted::Film(path)
        | Wanted::Field(path)
        | Wanted::Prints(path)
        | Wanted::Rooms(path)
        | Wanted::Glimmer(path)
        | Wanted::Profile(path) => touched.contains(&path.as_str()),
        Wanted::Surfaces(used) => used.maps().any(|map| touched.contains(&holder(map))),
    }
}

fn warm(store: &AssetStore, path: &Option<String>, kind: TextureKind) -> Result<()> {
    let Some(path) = path.clone() else {
        return Ok(());
    };
    load_texture_as(&TextureJob { path, kind }, store, GLANCE, crate::phone::coding()).map(|_| ())
}

fn load(store: &AssetStore, assets: &Path, wanted: &Wanted) -> Result<Loaded> {
    let bytes = |path: &String| std::fs::read(assets.join(path)).map_err(Error::wrap("stage.file", path));
    match wanted {
        Wanted::Field(path) => Ok(Loaded::Field(Arc::new(Field::read(&bytes(path)?)?))),
        Wanted::Prints(path) => Ok(Loaded::Prints(Arc::new(wide::prints(&bytes(path)?)?))),
        Wanted::Rooms(path) => Ok(Loaded::Rooms(Arc::new(wide::rooms(&bytes(path)?)?))),
        Wanted::Glimmer(path) => Ok(Loaded::Glimmer(Arc::new(wide::words(&bytes(path)?)))),
        Wanted::Profile(path) => {
            let text = String::from_utf8_lossy(&bytes(path)?).into_owned();
            Ok(Loaded::Profile(Arc::new(LightProfile::parse(&text)?)))
        }
        Wanted::Film(path) => {
            let bytes = std::fs::read(assets.join(path)).map_err(Error::wrap("stage.film", path))?;
            Ok(Loaded::Film(Reel::new(bytes)?))
        }
        Wanted::Scan(path) => Ok(Loaded::Scan(Splats::load(&assets.join(path))?)),
        Wanted::Sky(path) => Ok(Loaded::Sky(Arc::new(Backdrop::load(&assets.join(path))?))),
        Wanted::Surfaces(surfaces) => {
            warm(store, &surfaces.height, TextureKind::Height)?;
            let color = if surfaces.cutout {
                TextureKind::ColorCutout
            } else {
                TextureKind::Color
            };
            warm(store, &surfaces.albedo, color)?;
            warm(store, &surfaces.normal, TextureKind::Normal)?;
            warm(store, &surfaces.arm, TextureKind::Data)?;
            Ok(Loaded::Surfaces)
        }
        Wanted::Rig(path) => Ok(Loaded::Rig(Arc::new(Body::new(load_rig(store, path)?)))),
        Wanted::Model(path) => {
            let model = coarse::load(store, path)?;
            if model.parts.is_empty() {
                return Err(Error::new("asset.model", format!("{path} has no shape")));
            }
            if coarse::parted(path).1 > 0 {
                return Ok(Loaded::Model(Arc::new(model)));
            }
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
        let pack = cache.with_file_name(PACK);
        #[cfg(target_os = "android")]
        if let Some(own) = thrust_platform::packaged_file(PACK) {
            return Self::over(Arc::new(AssetStore::pack_within(&own.path, own.part)?), assets);
        }
        let store = Arc::new(if pack.is_file() {
            AssetStore::pack(&pack)?
        } else {
            AssetStore::folder(assets, cache)
        });
        Self::over(store, assets)
    }

    pub fn over(store: Arc<AssetStore>, assets: &Path) -> Result<Self> {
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
            arrived: VecDeque::new(),
            left: 0,
            asked: HashSet::new(),
            failed: Vec::new(),
            tried: HashMap::new(),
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

    #[cfg(feature = "rays")]
    pub fn ask_for(&mut self, world: &mut World) -> Result<()> {
        let mut query = world.query::<(Entity, &Look), ()>()?;
        for (_, look) in query.on(world)?.iter() {
            if !look.hidden && look.shape == Shape::Model && !look.model.is_empty() {
                self.ask(Wanted::Model(look.model.clone()));
            }
        }
        Ok(())
    }

    fn order(&mut self, wanted: Wanted) {
        if self.orders.send(wanted).is_ok() {
            self.left += 1;
        }
    }

    pub fn is_busy(&self) -> bool {
        self.left > 0
    }

    pub fn is_due(&mut self, waited_enough: bool) -> bool {
        self.arrived.extend(self.done.try_iter());
        !self.arrived.is_empty() && (waited_enough || self.arrived.len() >= self.left)
    }

    pub fn take(&mut self) -> Option<(Wanted, Result<Loaded>)> {
        self.arrived.extend(self.done.try_iter());
        let next = self.arrived.pop_front()?;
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

    pub fn may_retry(&mut self, model: &str) -> bool {
        let wanted = Wanted::Model(model.to_owned());
        let (tries, since) = self.tried.entry(model.to_owned()).or_insert((0, Instant::now()));
        if *tries >= LATER_TRIES {
            return false;
        }
        if since.elapsed() >= LATER {
            (*tries, *since) = (*tries + 1, Instant::now());
            self.failed.retain(|own| *own != wanted);
            self.asked.remove(&wanted);
        }
        true
    }

    pub fn has_failed(&self, model: &str) -> bool {
        self.failed
            .iter()
            .any(|wanted| matches!(wanted, Wanted::Model(path) if path == model))
    }

    #[cfg(feature = "live")]
    pub fn has(&self, used: &Surfaces) -> bool {
        used.maps().all(|map| self.folder.join(holder(map)).is_file())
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
    fn a_picture_inside_a_model_is_there_while_the_model_is() {
        let root = std::env::temp_dir().join(format!("thrust-inside-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for name in ["a.glb", "b#1.png"] {
            std::fs::write(root.join(name), "x").unwrap();
        }
        let loader = Loader::new(&root, &root.join("cache")).unwrap();
        let has = |name: &str| {
            loader.has(&Surfaces {
                albedo: Some(name.into()),
                ..Surfaces::default()
            })
        };
        assert!(has("a.glb#0") && has("b#1.png"));
        assert!(!has("gone.glb#0") && !has("b"));
        drop(loader);
        std::fs::remove_dir_all(&root).unwrap();
    }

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
            height: None,
            cutout: false,
        };
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.png"), "x").unwrap();
        assert!(loader.has(&used("a.png")) && !loader.has(&used("b.png")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_failed_model_is_asked_for_again_only_so_often() {
        let root = std::env::temp_dir().join(format!("thrust-again-{}", std::process::id()));
        let mut loader = Loader::new(&root, &root.join("cache")).unwrap();
        let wanted = Wanted::Model("late.glb".into());
        loader.failed.push(wanted.clone());
        loader.asked.insert(wanted.clone());
        assert!(loader.may_retry("late.glb") && loader.asked.contains(&wanted));
        let long_ago = Instant::now().checked_sub(LATER);
        loader.tried.insert("late.glb".into(), (0, long_ago.unwrap()));
        assert!(loader.may_retry("late.glb") && !loader.asked.contains(&wanted));
        assert!(!loader.has_failed("late.glb"));
        loader
            .tried
            .insert("late.glb".into(), (LATER_TRIES, Instant::now()));
        assert!(!loader.may_retry("late.glb"));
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
            height: None,
            cutout: false,
        });
        assert!(rests_on(&surfaces, &["textures/a.png"]) && !rests_on(&surfaces, &["textures/b.png"]));
        let within = Wanted::Surfaces(Surfaces {
            albedo: Some("models/a.glb#0".into()),
            ..Surfaces::default()
        });
        assert!(rests_on(&within, &["models/a.glb"]) && !rests_on(&within, &["models/b.glb"]));
    }
}

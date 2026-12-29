use super::gpu::{Gpu, Texture};
use super::sheets::{self, Sheets};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use thrust_core::{Error, Result};
use thrust_play::places::Places;

const THREADS: usize = 3;
const LARGEST: u32 = 8192;

pub struct Pixels {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

type Outcome = (String, Result<Pixels>);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Way {
    crisp: Option<bool>,
    side: u32,
    shrinks: bool,
    alone: bool,
}

struct Kept {
    pixels: Arc<Pixels>,
    own: Option<Texture>,
    #[cfg(feature = "rays")]
    crisp: bool,
    page: u32,
    source: [f32; 4],
}

pub struct Shown {
    pub page: u32,
    pub source: [f32; 4],
    pub size: [u32; 2],
}

pub struct Pictures {
    #[cfg(feature = "live")]
    folder: PathBuf,
    orders: Sender<(String, u32)>,
    done: Receiver<Outcome>,
    known: HashMap<String, Option<Kept>>,
    ways: HashMap<String, Way>,
    sheets: Sheets,
    crisp: bool,
    pages: u32,
}

impl Default for Way {
    fn default() -> Self {
        Self {
            crisp: None,
            side: 0,
            shrinks: true,
            alone: false,
        }
    }
}

impl Way {
    pub fn read(value: &Value) -> Self {
        let no = |name: &str| value.get(name).and_then(Value::as_bool) == Some(false);
        Self {
            crisp: match value.get("filter").and_then(Value::as_str) {
                Some("sharp") => Some(true),
                Some("smooth") => Some(false),
                _ => None,
            },
            side: value.get("side").and_then(Value::as_u64).unwrap_or(0) as u32,
            shrinks: !no("mipmaps"),
            alone: no("atlas"),
        }
    }

    fn joins(&self, size: [u32; 2]) -> bool {
        !self.alone && self.shrinks && size[0].max(size[1]) <= sheets::LARGEST
    }
}

fn load(folder: &Path, name: &str, side: u32) -> Result<Pixels> {
    let path = folder.join(name);
    let picture = image::open(&path).map_err(|error| Error::new("flat.picture", error))?;
    let mut picture = picture.into_rgba8();
    if picture.width().max(picture.height()) > LARGEST {
        return Err(Error::new(
            "flat.picture",
            "the picture is larger than 8192 pixels",
        ));
    }
    if side > 0 && picture.width().max(picture.height()) > side {
        let part = f64::from(side) / f64::from(picture.width().max(picture.height()));
        let [wide, high] =
            [picture.width(), picture.height()].map(|own| ((f64::from(own) * part).round() as u32).max(1));
        picture = image::imageops::thumbnail(&picture, wide, high);
    }
    for pixel in picture.pixels_mut() {
        let alpha = u32::from(pixel.0[3]);
        for side in &mut pixel.0[..3] {
            *side = (u32::from(*side) * alpha / 255) as u8;
        }
    }
    Ok(Pixels {
        size: [picture.width(), picture.height()],
        rgba: picture.into_raw(),
    })
}

impl Pictures {
    pub fn new(root: &Path) -> Result<Self> {
        let folder: PathBuf = Places::of(root).home("assets");
        let (orders, waiting) = channel::<(String, u32)>();
        let waiting = Arc::new(Mutex::new(waiting));
        let (deliver, done) = channel();
        for number in 0..THREADS {
            let (folder, waiting, deliver) = (folder.clone(), waiting.clone(), deliver.clone());
            let work = move || {
                loop {
                    let next = waiting.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok((name, side)) = next else { break };
                    let outcome = load(&folder, &name, side);
                    if deliver.send((name, outcome)).is_err() {
                        break;
                    }
                }
            };
            std::thread::Builder::new()
                .name(format!("pictures-{number}"))
                .spawn(work)
                .map_err(Error::wrap("stage.thread", "pictures"))?;
        }
        Ok(Self {
            #[cfg(feature = "live")]
            folder,
            orders,
            done,
            known: HashMap::new(),
            ways: ways(root),
            sheets: Sheets::default(),
            crisp: false,
            pages: 0,
        })
    }

    fn way(&self, name: &str) -> Way {
        self.ways.get(name).copied().unwrap_or_default()
    }

    fn order(&self, name: &str) {
        let _ = self.orders.send((name.to_owned(), self.way(name).side));
    }

    #[cfg(feature = "live")]
    pub fn renew(&mut self, touched: &[&str]) {
        for name in touched {
            if self.known.contains_key(*name) && self.folder.join(name).is_file() {
                self.order(name);
            }
        }
    }

    #[cfg(feature = "live")]
    pub fn set_ways(&mut self, value: &Value, gpu: Option<&Gpu>) -> Result<()> {
        let old = std::mem::replace(&mut self.ways, read(value));
        let known: Vec<_> = self.known.keys().cloned().collect();
        for name in known {
            if old.get(&name).copied().unwrap_or_default().side != self.way(&name).side {
                self.order(&name);
            }
        }
        self.pack(gpu)
    }

    fn keep(&mut self, name: &str, pixels: Arc<Pixels>, gpu: Option<&Gpu>) -> Result<Kept> {
        let way = self.way(name);
        let crisp = way.crisp.unwrap_or(self.crisp);
        if let Some(gpu) = gpu.filter(|_| way.joins(pixels.size)) {
            let (sheet, source) = self.sheets.put(gpu, &pixels, crisp)?;
            return Ok(Kept {
                pixels,
                own: None,
                #[cfg(feature = "rays")]
                crisp,
                page: sheet as u32 * 2 + 1,
                source,
            });
        }
        self.pages += 1;
        let own = gpu.map(|gpu| gpu.picture(pixels.size, &pixels.rgba, crisp, way.shrinks));
        Ok(Kept {
            own: own.transpose()?,
            #[cfg(feature = "rays")]
            crisp,
            pixels,
            page: self.pages * 2,
            source: [0.0, 0.0, 1.0, 1.0],
        })
    }

    fn pack(&mut self, gpu: Option<&Gpu>) -> Result<()> {
        let mut all: Vec<_> = self
            .known
            .iter()
            .filter_map(|(name, kept)| Some((name.clone(), kept.as_ref()?.pixels.clone())))
            .collect();
        all.sort_by(|(name, own), (other, pixels)| (pixels.size[1], name).cmp(&(own.size[1], other)));
        if let Some(gpu) = gpu {
            self.sheets.clear(gpu);
        }
        for (name, pixels) in all {
            let kept = self.keep(&name, pixels, gpu)?;
            self.put(name, kept, gpu);
        }
        if let Some(gpu) = gpu {
            self.sheets.finish(gpu);
        }
        Ok(())
    }

    fn put(&mut self, name: String, kept: Kept, gpu: Option<&Gpu>) {
        let old = self.known.insert(name, Some(kept));
        if let (Some(Some(Kept { own: Some(old), .. })), Some(gpu)) = (old, gpu) {
            gpu.forget(&old);
        }
    }

    pub fn collect(&mut self, gpu: Option<&Gpu>, problems: &mut Vec<String>) -> bool {
        let (mut changed, mut again) = (false, false);
        while let Ok((name, outcome)) = self.done.try_recv() {
            changed = true;
            again |= self.known.get(&name).is_some_and(Option::is_some);
            let made = outcome.and_then(|pixels| self.keep(&name, Arc::new(pixels), gpu));
            match made {
                Ok(kept) => self.put(name, kept, gpu),
                Err(error) => problems.push(format!("{name}: {}", error.message)),
            }
        }
        if again {
            if let Err(error) = self.pack(gpu) {
                problems.push(error.message);
            }
        } else if let Some(gpu) = gpu.filter(|_| changed) {
            self.sheets.finish(gpu);
        }
        changed
    }

    pub fn set_crisp(&mut self, crisp: bool, gpu: Option<&Gpu>) -> Result<()> {
        if self.crisp != crisp {
            self.crisp = crisp;
            self.pack(gpu)?;
        }
        Ok(())
    }

    pub fn textures(&self) -> HashMap<u32, &Texture> {
        let own = self.known.values().flatten();
        let own = own.filter_map(|kept| Some((kept.page, kept.own.as_ref()?)));
        let sheets = self.sheets.list.iter().enumerate();
        own.chain(sheets.map(|(index, sheet)| (index as u32 * 2 + 1, &sheet.texture)))
            .collect()
    }

    #[cfg(feature = "rays")]
    pub fn is_crisp(&self, page: u32) -> bool {
        let mut known = self.known.values().flatten();
        known.any(|kept| kept.page == page && kept.crisp)
    }

    #[cfg(feature = "rays")]
    pub fn pixels(&self) -> HashMap<u32, Arc<Pixels>> {
        let known = self.known.values().flatten();
        known.map(|kept| (kept.page, kept.pixels.clone())).collect()
    }

    pub fn get(&mut self, name: &str) -> Option<Shown> {
        if name.is_empty() {
            return None;
        }
        if !self.known.contains_key(name) {
            self.known.insert(name.to_owned(), None);
            self.order(name);
        }
        let kept = self.known.get(name)?.as_ref()?;
        Some(Shown {
            page: kept.page,
            source: kept.source,
            size: kept.pixels.size,
        })
    }
}

fn read(value: &Value) -> HashMap<String, Way> {
    let list = value.as_object().into_iter().flatten();
    list.map(|(name, value)| (name.clone(), Way::read(value)))
        .collect()
}

fn ways(root: &Path) -> HashMap<String, Way> {
    let settings = crate::settings::read(&root.join("thrust.json")).unwrap_or_default();
    settings.get("imports").map(read).unwrap_or_default()
}

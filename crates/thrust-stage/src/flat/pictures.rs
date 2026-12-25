use super::gpu::{Gpu, Texture};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use thrust_core::{Error, Result};

const THREADS: usize = 3;
const LARGEST: u32 = 8192;

pub struct Pixels {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

type Outcome = (String, Result<Pixels>);

pub struct Pictures {
    orders: Sender<String>,
    done: Receiver<Outcome>,
    known: HashMap<String, Option<(Texture, Arc<Pixels>)>>,
    crisp: bool,
}

fn load(folder: &Path, name: &str) -> Result<Pixels> {
    let path = folder.join(name);
    let picture = image::open(&path).map_err(|error| Error::new("flat.picture", error))?;
    let mut picture = picture.into_rgba8();
    if picture.width().max(picture.height()) > LARGEST {
        return Err(Error::new(
            "flat.picture",
            "the picture is larger than 8192 pixels",
        ));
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
        let folder: PathBuf = root.join("assets");
        let (orders, waiting) = channel::<String>();
        let waiting = Arc::new(Mutex::new(waiting));
        let (deliver, done) = channel();
        for number in 0..THREADS {
            let (folder, waiting, deliver) = (folder.clone(), waiting.clone(), deliver.clone());
            let work = move || {
                loop {
                    let next = waiting.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(name) = next else { break };
                    let outcome = load(&folder, &name);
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
            orders,
            done,
            known: HashMap::new(),
            crisp: false,
        })
    }

    #[cfg(feature = "live")]
    pub fn renew(&mut self, touched: &[&str]) {
        for name in touched {
            if self.known.contains_key(*name) {
                let _ = self.orders.send((*name).to_owned());
            }
        }
    }

    pub fn collect(&mut self, gpu: &Gpu, problems: &mut Vec<String>) -> bool {
        let mut changed = false;
        while let Ok((name, outcome)) = self.done.try_recv() {
            changed = true;
            let made = outcome.and_then(|pixels| {
                let texture = gpu.picture(pixels.size, &pixels.rgba, self.crisp)?;
                Ok((texture, Arc::new(pixels)))
            });
            match made {
                Ok(made) => {
                    if let Some(Some((old, _))) = self.known.insert(name, Some(made)) {
                        gpu.forget(&old);
                    }
                }
                Err(error) => problems.push(format!("{name}: {}", error.message)),
            }
        }
        changed
    }

    pub fn set_crisp(&mut self, crisp: bool, gpu: &Gpu) -> Result<()> {
        if self.crisp != crisp {
            self.crisp = crisp;
            for (texture, pixels) in self.known.values_mut().flatten() {
                let next = gpu.picture(pixels.size, &pixels.rgba, crisp)?;
                gpu.forget(&std::mem::replace(texture, next));
            }
        }
        Ok(())
    }

    pub fn texture(&self, name: &str) -> Option<&Texture> {
        self.known.get(name)?.as_ref().map(|(texture, _)| texture)
    }

    pub fn get(&mut self, name: &str) -> Option<&(Texture, Arc<Pixels>)> {
        if name.is_empty() {
            return None;
        }
        if !self.known.contains_key(name) {
            self.known.insert(name.to_owned(), None);
            let _ = self.orders.send(name.to_owned());
        }
        self.known.get(name)?.as_ref()
    }
}

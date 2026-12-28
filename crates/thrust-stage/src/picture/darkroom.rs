use super::Show;
use super::painter::Painter;
use crate::eye::Eye;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use thrust_asset::{Note, save_png_with_notes};
use thrust_core::math::Vec3;
use thrust_core::{Error, Result};
use thrust_ecs::World;
use thrust_play::Photo;

const SETTLE: f32 = 0.3;
const MOST_NAME: usize = 60;

#[derive(Default)]
pub struct Darkroom {
    last: Option<(Vec3, Vec3)>,
    still: f32,
    writer: Option<JoinHandle<Result<()>>>,
}

fn plain_name(name: &str) -> String {
    let good = |sign: char| {
        if sign.is_alphanumeric() || sign == '-' {
            sign
        } else {
            '_'
        }
    };
    let name: String = name.trim().chars().take(MOST_NAME).map(good).collect();
    if name.is_empty() { "photo".into() } else { name }
}

pub fn free_file(folder: &Path, name: &str, kind: &str) -> Result<PathBuf> {
    std::fs::create_dir_all(folder).map_err(Error::wrap("stage.photo", folder.display()))?;
    let name = plain_name(name);
    (1..10_000)
        .map(|index| folder.join(format!("{name}_{index:03}.{kind}")))
        .find(|file| !file.exists())
        .ok_or_else(|| Error::new("stage.photo", "no free file name"))
}

fn notes(text: &str) -> Vec<Note> {
    let lines = text.lines().filter_map(|line| line.split_once('='));
    lines
        .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
        .filter(|(key, _)| !key.is_empty() && key.is_ascii() && key.len() < 80)
        .collect()
}

impl Darkroom {
    fn holds(&mut self, eye: &Eye, delta: f32) -> bool {
        let now = Some((eye.from, eye.forward));
        self.still = if self.last == now { self.still + delta } else { 0.0 };
        self.last = now;
        self.still > SETTLE
    }

    fn write(&mut self, file: PathBuf, size: [u32; 2], mut pixels: Vec<u8>, notes: Vec<Note>) -> Result<()> {
        self.finish()?;
        self.writer = Some(std::thread::spawn(move || {
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel[3] = 255;
            }
            save_png_with_notes(&file, size, &pixels, &notes)
        }));
        Ok(())
    }

    fn finish(&mut self) -> Result<()> {
        match self.writer.take().map(JoinHandle::join) {
            Some(Ok(outcome)) => outcome,
            Some(Err(_)) => Err(Error::new("stage.photo", "the picture writer stopped")),
            None => Ok(()),
        }
    }

    fn failed(&mut self) -> Option<String> {
        let done = self.writer.as_ref().is_some_and(JoinHandle::is_finished);
        done.then(|| self.finish())?.err().map(|error| error.to_string())
    }
}

impl Drop for Darkroom {
    fn drop(&mut self) {
        if let Err(error) = self.finish() {
            eprintln!("{error}");
        }
    }
}

impl Painter {
    fn trace_paths(&mut self, wanted: bool) {
        #[cfg(feature = "rays")]
        if let Self::Rays(rays) = self {
            rays.trace_paths(wanted);
        }
        #[cfg(not(feature = "rays"))]
        let _ = wanted;
    }

    fn path_samples(&self) -> Option<u32> {
        match self {
            #[cfg(feature = "rays")]
            Self::Rays(rays) => Some(rays.path_samples()),
            _ => None,
        }
    }

    fn expose(&mut self) -> Result<Vec<u8>> {
        match self {
            Self::Plain(painter) => painter.read_picture(),
            #[cfg(feature = "rays")]
            Self::Rays(rays) => rays.expose(),
            #[cfg(feature = "live")]
            Self::Draft(_) => Err(Error::new("stage.photo", "no picture is drawn now")),
        }
    }
}

impl Show {
    pub fn snapshot(&mut self) -> Result<Vec<u8>> {
        self.renderer.expose()
    }

    pub fn hold(&mut self, world: &mut World, eye: &Eye, delta: f32) {
        let trouble = self.darkroom.failed();
        let Some(photo) = world.resource::<Photo>() else {
            return;
        };
        let still = self.darkroom.holds(eye, delta);
        let clean = photo.clean && still;
        self.renderer.trace_paths(clean);
        let samples = self.renderer.path_samples().filter(|_| clean).unwrap_or(0);
        if (samples != photo.samples || trouble.is_some())
            && let Some(mut photo) = world.resource_mut::<Photo>()
        {
            photo.samples = samples;
            if let Some(trouble) = trouble {
                photo.trouble = trouble;
            }
        }
    }

    pub fn expose(&mut self, world: &mut World, size: [u32; 2], album: &Path) -> Result<bool> {
        let Some(photo) = world.resource::<Photo>().filter(|photo| photo.shoot) else {
            return Ok(false);
        };
        let traced = self.renderer.path_samples().is_some();
        if photo.clean && traced && photo.samples < photo.enough {
            return Ok(false);
        }
        let (name, notes) = (photo.name.clone(), notes(&photo.notes));
        let taken = self.renderer.expose().and_then(|pixels| {
            let file = free_file(album, &name, "png")?;
            self.darkroom.write(file.clone(), size, pixels, notes)?;
            Ok(file)
        });
        if let Some(mut photo) = world.resource_mut::<Photo>() {
            photo.shoot = false;
            match taken {
                Ok(file) => {
                    photo.taken = photo.taken.wrapping_add(1);
                    photo.saved = file.display().to_string();
                    photo.trouble.clear();
                }
                Err(error) => photo.trouble = error.message.clone(),
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_never_takes_the_place_of_another_and_stays_in_its_folder() {
        let folder = std::env::temp_dir().join(format!("thrust-photo-{}", std::process::id()));
        let first = free_file(&folder, "../sea view", "png").unwrap();
        assert_eq!(first, folder.join("___sea_view_001.png"));
        let mut room = Darkroom::default();
        room.write(
            first.clone(),
            [1, 1],
            vec![9, 9, 9, 0],
            notes("Camera=x=1 y=2\nnothing"),
        )
        .unwrap();
        room.finish().unwrap();
        assert_eq!(
            free_file(&folder, "../sea view", "png").unwrap(),
            folder.join("___sea_view_002.png")
        );
        let kept = thrust_asset::read_png_notes(&first).unwrap();
        assert_eq!(kept, [("Camera".to_owned(), "x=1 y=2".to_owned())]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn light_gathers_only_while_the_eye_rests() {
        let mut room = Darkroom::default();
        let mut eye = Eye::flat(10.0);
        let rested = |room: &mut Darkroom, eye: &Eye| (0..20).map(|_| room.holds(eye, 1.0 / 60.0)).last();
        assert_eq!(rested(&mut room, &eye), Some(true));
        eye.from.x += 0.01;
        assert!(!room.holds(&eye, 1.0 / 60.0));
        assert_eq!(rested(&mut room, &eye), Some(true));
    }
}

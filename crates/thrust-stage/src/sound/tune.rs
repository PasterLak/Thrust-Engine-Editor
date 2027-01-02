use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use thrust_audio::{Band, Change, Music, Song, Track};
use thrust_core::{Error, Result};
use thrust_play::Soundtrack;

const LAYERS: usize = 4;

enum Slot {
    Loading(Receiver<Result<Track>>),
    Ready(Track),
    Broken,
}

pub struct Tune {
    music: Music,
    files: [String; LAYERS],
    places: [Option<usize>; LAYERS],
    tracks: HashMap<String, Slot>,
}

fn files(score: &Soundtrack) -> [String; LAYERS] {
    if score.song.is_empty() {
        return Default::default();
    }
    score.layers().map(|(file, _)| file.to_owned())
}

impl Tune {
    pub fn new() -> Result<(Self, Band)> {
        let (music, band) = Music::new()?;
        let tune = Self {
            music,
            files: Default::default(),
            places: [None; LAYERS],
            tracks: HashMap::new(),
        };
        Ok((tune, band))
    }

    fn is_loaded(&mut self, folder: &Path, file: &str, problems: &mut Vec<String>) -> bool {
        let slot = self.tracks.entry(file.to_owned()).or_insert_with(|| {
            let (deliver, loading) = channel();
            let (path, name) = (folder.join(file), file.to_owned());
            thread::spawn(move || {
                let bytes = std::fs::read(path).map_err(Error::wrap("stage.sound", &name));
                let _ = deliver.send(bytes.and_then(Track::open));
            });
            Slot::Loading(loading)
        });
        if let Slot::Loading(loading) = slot
            && let Ok(outcome) = loading.try_recv()
        {
            *slot = match outcome {
                Ok(track) => Slot::Ready(track),
                Err(error) => {
                    problems.push(format!("{file}: {}", error.message));
                    Slot::Broken
                }
            };
        }
        !matches!(slot, Slot::Loading(_))
    }

    fn change(&mut self, score: &Soundtrack, wanted: [String; LAYERS]) -> Result<()> {
        let mut layers = Vec::new();
        for (place, file) in self.places.iter_mut().zip(&wanted) {
            *place = None;
            if let Some(Slot::Ready(track)) = self.tracks.get(file) {
                *place = Some(layers.len());
                layers.push(track.clone());
            }
        }
        self.tracks.retain(|file, _| wanted.contains(file));
        self.files = wanted;
        if layers.is_empty() {
            self.music.stop(score.fade.max(0.0));
            return Ok(());
        }
        let song = Song {
            looped: score.again,
            bar: score.bar.max(0.0),
            ..Song::layered(layers)
        };
        let change = Change {
            fade: score.fade.max(0.0),
            at_bar: score.on_bar,
        };
        self.music.play(&song, change)
    }

    pub fn follow(&mut self, score: &Soundtrack, folder: &Path, level: f32, spoken: bool) -> Vec<String> {
        let mut problems = Vec::new();
        let wanted = files(score);
        if wanted != self.files {
            let named = wanted.iter().filter(|file| !file.is_empty());
            let waiting = named.filter(|file| !self.is_loaded(folder, file, &mut problems));
            if waiting.count() == 0
                && let Err(error) = self.change(score, wanted)
            {
                problems.push(error.message);
            }
        }
        for (place, (_, level)) in self.places.into_iter().zip(score.layers()) {
            if let Some(place) = place {
                self.music
                    .set_layer(place, level.clamp(0.0, 4.0), score.glide.max(0.0));
            }
        }
        self.music.set_volume(score.volume.clamp(0.0, 4.0) * level);
        self.music.duck(if spoken { score.speech } else { 1.0 });
        self.music.pause(false);
        self.music.update();
        problems
    }

    pub fn rest(&mut self) {
        self.music.pause(true);
    }

    #[cfg(feature = "live")]
    pub fn anew(&mut self) {
        if !self.files[0].is_empty() {
            self.music.stop(0.0);
            self.files = Default::default();
            self.places = [None; LAYERS];
        }
    }

    #[cfg(feature = "live")]
    pub fn forget(&mut self) {
        let is_broken = |file: &String| matches!(self.tracks.get(file), Some(Slot::Broken));
        if self.files.iter().any(is_broken) {
            self.files = Default::default();
        }
        self.tracks.clear();
    }
}

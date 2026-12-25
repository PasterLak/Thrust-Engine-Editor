use lewton::inside_ogg::OggStreamReader;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use thrust_audio::{Clip, Frame, Output, Playhead, Source};
use thrust_core::math::Vec3;
use thrust_core::{Error, Result};
use thrust_ecs::{Entity, World};
use thrust_play::{Mix, Place, Sound};

const MOST_VOICES: usize = 64;
const SMOOTH: f32 = 0.004;

enum Order {
    Start(Entity, Arc<Clip>, f32, bool),
    Tune(Entity, Frame),
    Stop(Entity),
    Silence,
}

struct Voice {
    owner: Entity,
    clip: Arc<Clip>,
    head: Playhead,
    pace: f32,
    again: bool,
    ending: bool,
    wanted: Frame,
    level: Frame,
}

struct Mixer {
    orders: Receiver<Order>,
    voices: Vec<Voice>,
}

enum Slot {
    Loading(Receiver<Result<Clip>>),
    Ready(Arc<Clip>),
    Broken,
}

struct Playing {
    at: f32,
    file: String,
    level: Frame,
}

pub struct Sounds {
    folder: PathBuf,
    clips: HashMap<String, Slot>,
    playing: HashMap<Entity, Playing>,
    output: Option<(Output, Sender<Order>)>,
    allowed: bool,
    pub problems: Vec<String>,
}

pub struct Ear {
    pub from: Vec3,
    pub right: Vec3,
}

impl Mixer {
    fn obey(&mut self, order: Order) {
        match order {
            Order::Start(owner, clip, pace, again) => {
                self.voices.retain(|voice| voice.owner != owner);
                if self.voices.len() < MOST_VOICES {
                    let mut head = Playhead::default();
                    head.start(pace);
                    self.voices.push(Voice {
                        owner,
                        clip,
                        head,
                        pace,
                        again,
                        ending: false,
                        wanted: [0.0; 2],
                        level: [0.0; 2],
                    });
                }
            }
            Order::Tune(owner, level) => {
                if let Some(voice) = self.voices.iter_mut().find(|voice| voice.owner == owner) {
                    voice.wanted = level;
                }
            }
            Order::Stop(owner) => self
                .voices
                .iter_mut()
                .filter(|voice| voice.owner == owner)
                .for_each(|voice| voice.ending = true),
            Order::Silence => self.voices.iter_mut().for_each(|voice| voice.ending = true),
        }
    }
}

impl Source for Mixer {
    fn fill(&mut self, frames: &mut [Frame], rate: f32) {
        while let Ok(order) = self.orders.try_recv() {
            self.obey(order);
        }
        frames.fill([0.0; 2]);
        let follow = 1.0 - (-1.0 / (SMOOTH * rate)).exp();
        self.voices.retain_mut(|voice| {
            let wanted = if voice.ending { [0.0; 2] } else { voice.wanted };
            for frame in frames.iter_mut() {
                if voice.head.stopped() && voice.again {
                    voice.head.start(voice.pace);
                }
                let sample = voice.head.sample(&voice.clip, rate);
                for side in 0..2 {
                    voice.level[side] += (wanted[side] - voice.level[side]) * follow;
                    frame[side] += sample * voice.level[side];
                }
            }
            let quiet = voice.level[0].max(voice.level[1]) < 1e-4;
            !(voice.ending && quiet) && !voice.head.stopped()
        });
        for frame in frames {
            *frame = frame.map(f32::tanh);
        }
    }
}

fn read(bytes: &[u8]) -> Result<Clip> {
    if !bytes.starts_with(b"OggS") {
        return Clip::from_wav(bytes);
    }
    let broken = |error| Error::new("stage.sound", format!("{error}"));
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).map_err(broken)?;
    let (rate, channels) = (
        reader.ident_hdr.audio_sample_rate,
        reader.ident_hdr.audio_channels,
    );
    let mut samples = Vec::new();
    while let Some(packet) = reader.read_dec_packet_itl().map_err(broken)? {
        samples.extend(packet);
    }
    Clip::from_wav(&wave(&samples, rate, channels))
}

fn wave(samples: &[i16], rate: u32, channels: u8) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let line = u16::from(channels) * 2;
    let mut bytes = Vec::with_capacity(samples.len() * 2 + 44);
    bytes.extend(b"RIFF");
    bytes.extend((size + 36).to_le_bytes());
    bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    bytes.extend(u16::from(channels).to_le_bytes());
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * u32::from(line)).to_le_bytes());
    bytes.extend(line.to_le_bytes());
    bytes.extend([16, 0]);
    bytes.extend(b"data");
    bytes.extend(size.to_le_bytes());
    bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    bytes
}

fn heard(sound: &Sound, place: Option<Vec3>, ear: &Ear, mix: &Mix) -> Frame {
    let volume = sound.volume.clamp(0.0, 4.0) * mix.level(sound.music);
    let Some(place) = place.filter(|_| sound.reach > 0.0) else {
        return [volume; 2];
    };
    let way = place - ear.from;
    let near = (1.0 - way.length() / sound.reach).clamp(0.0, 1.0);
    let side = way.normalize_or_zero().dot(ear.right) * 0.7;
    let level = volume * near * near;
    [level * (1.0 - side).min(1.0), level * (1.0 + side).min(1.0)]
}

impl Sounds {
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_owned(),
            clips: HashMap::new(),
            playing: HashMap::new(),
            output: None,
            #[cfg(feature = "live")]
            allowed: std::env::var_os("THRUST_EDITOR_SILENT").is_none(),
            #[cfg(not(feature = "live"))]
            allowed: true,
            problems: Vec::new(),
        }
    }

    fn clip(&mut self, file: &str) -> Option<Arc<Clip>> {
        if !self.clips.contains_key(file) {
            let (deliver, loading) = channel();
            let (path, name) = (self.folder.join(file), file.to_owned());
            thread::spawn(move || {
                let bytes = std::fs::read(path).map_err(Error::wrap("stage.sound", &name));
                let _ = deliver.send(bytes.and_then(|bytes| read(&bytes)));
            });
            self.clips.insert(file.to_owned(), Slot::Loading(loading));
        }
        let slot = self.clips.get_mut(file)?;
        if let Slot::Loading(loading) = slot
            && let Ok(outcome) = loading.try_recv()
        {
            *slot = match outcome {
                Ok(clip) => Slot::Ready(Arc::new(clip)),
                Err(error) => {
                    self.problems.push(format!("{file}: {}", error.message));
                    Slot::Broken
                }
            };
        }
        match slot {
            Slot::Ready(clip) => Some(clip.clone()),
            _ => None,
        }
    }

    pub fn step(&mut self, world: &mut World, delta: f32) -> Result<()> {
        let mut query = world.query::<&mut Sound, ()>()?;
        query.on(world)?.each(|sound| {
            if !sound.playing || sound.file.is_empty() {
                return;
            }
            let Some(clip) = self.clip(&sound.file) else {
                return;
            };
            sound.at += delta * sound.pace.max(0.01);
            if sound.at >= clip.seconds() {
                sound.playing = sound.again;
                sound.at = 0.0;
            }
        });
        Ok(())
    }

    fn order(&mut self, order: Order) {
        if !self.allowed {
            return;
        }
        if self.output.is_none() {
            let (sender, orders) = channel();
            let mixer = Mixer {
                orders,
                voices: Vec::with_capacity(MOST_VOICES),
            };
            match Output::start(mixer) {
                Ok(output) => self.output = Some((output, sender)),
                Err(error) => {
                    self.problems.push(error.message);
                    self.allowed = false;
                    return;
                }
            }
        }
        if let Some((_, sender)) = &self.output {
            let _ = sender.send(order);
        }
    }

    pub fn silence(&mut self) {
        if !self.playing.is_empty() {
            self.playing.clear();
            self.order(Order::Silence);
        }
    }

    #[cfg(feature = "live")]
    pub fn forget(&mut self) {
        self.clips.clear();
    }

    pub fn hear(&mut self, world: &mut World, ear: &Ear) -> Result<()> {
        let mix = world.resource::<Mix>().copied().unwrap_or_default();
        let mut query = world.query::<(Entity, &Sound, Option<&Place>), ()>()?;
        let mut now = HashMap::new();
        let mut orders = Vec::new();
        for (entity, sound, place) in query.on(world)?.iter() {
            if !sound.playing || sound.file.is_empty() {
                continue;
            }
            let level = heard(sound, place.map(|place| place.position), ear, &mix);
            let known = self.playing.get(&entity);
            let goes_on =
                known.is_some_and(|known| known.file == sound.file && (sound.again || sound.at >= known.at));
            if !goes_on {
                let Some(clip) = self.clip(&sound.file) else {
                    continue;
                };
                orders.push(Order::Start(entity, clip, sound.pace.max(0.01), sound.again));
            }
            if !goes_on || known_level(self.playing.get(&entity)) != level {
                orders.push(Order::Tune(entity, level));
            }
            now.insert(
                entity,
                Playing {
                    at: sound.at,
                    file: sound.file.clone(),
                    level,
                },
            );
        }
        let gone = self.playing.keys().filter(|entity| !now.contains_key(*entity));
        orders.extend(gone.map(|entity| Order::Stop(*entity)));
        self.playing = now;
        orders.into_iter().for_each(|order| self.order(order));
        Ok(())
    }
}

fn known_level(playing: Option<&Playing>) -> Frame {
    playing.map_or([-1.0; 2], |playing| playing.level)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_is_heard_fades_when_stopped_and_ends() {
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        let owner = world.spawn((Sound::default(),)).unwrap();
        let (sender, orders) = channel();
        let mut mixer = Mixer {
            orders,
            voices: Vec::new(),
        };
        let clip = Arc::new(read(&wave(&[16_000; 500], 1000, 1)).unwrap());
        sender.send(Order::Start(owner, clip, 1.0, true)).unwrap();
        sender.send(Order::Tune(owner, [1.0, 0.0])).unwrap();
        let mut frames = [[0.0; 2]; 400];
        mixer.fill(&mut frames, 1000.0);
        assert!(frames[399][0] > 0.3 && frames[399][1] == 0.0);
        mixer.fill(&mut frames, 1000.0);
        assert!(frames[399][0] > 0.3, "a repeated sound goes on");
        sender.send(Order::Stop(owner)).unwrap();
        mixer.fill(&mut frames, 1000.0);
        assert!(frames[399][0] < 0.01 && mixer.voices.is_empty());
    }

    #[test]
    fn far_sounds_are_silent_and_sides_differ() {
        let ear = Ear {
            from: Vec3::ZERO,
            right: Vec3::X,
        };
        let sound = Sound::default();
        assert_eq!(
            heard(&sound, Some(Vec3::X * 30.0), &ear, &Mix::default()),
            [0.0; 2]
        );
        let [left, right] = heard(&sound, Some(Vec3::X * 5.0), &ear, &Mix::default());
        assert!(right > left * 2.0);
        assert_eq!(heard(&sound, None, &ear, &Mix::default()), [1.0; 2]);
        let quiet = Mix {
            music: 0.5,
            ..Mix::default()
        };
        assert_eq!(heard(&sound, None, &ear, &quiet), [1.0; 2]);
        let song = Sound {
            music: true,
            ..Sound::default()
        };
        assert_eq!(heard(&song, None, &ear, &quiet), [0.5; 2]);
    }
}

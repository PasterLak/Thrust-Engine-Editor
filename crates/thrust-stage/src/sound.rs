use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use thrust_audio::{Frame, Output, Source};
use thrust_core::math::Vec3;
use thrust_core::{Error, Result};
use thrust_ecs::{Entity, World};
use thrust_play::{Mix, Place, Sound, Stream};

use flow::Flow;
use tape::Tape;
use wave::Wave;

mod flow;
mod tape;
mod wave;

const JUMP: f32 = 0.5;
const MOST_VOICES: usize = 64;
const SMOOTH: f32 = 0.004;

enum Order {
    Start(Entity, Box<Tape>),
    Tune(Entity, Frame, f32),
    Stop(Entity),
    Silence,
    Stream(Vec<Frame>),
}

struct Voice {
    owner: Entity,
    tape: Box<Tape>,
    pace: f32,
    ending: bool,
    wanted: Frame,
    level: Frame,
}

struct Mixer {
    orders: Receiver<Order>,
    voices: Vec<Voice>,
    flow: Flow,
}

enum Slot {
    Loading(Receiver<Result<Wave>>),
    Ready(Arc<Wave>),
    Broken,
}

struct Playing {
    at: f32,
    file: String,
    level: Frame,
    pace: f32,
}

impl Playing {
    fn goes_on(&self, sound: &Sound, seconds: f32) -> bool {
        let most = JUMP * sound.pace.max(1.0);
        let ahead = (0.0..=most).contains(&(sound.at - self.at));
        let around = sound.again && self.at + most >= seconds && sound.at <= most;
        self.file == sound.file && (ahead || around)
    }
}

pub struct Sounds {
    folder: PathBuf,
    clips: HashMap<String, Slot>,
    playing: HashMap<Entity, Playing>,
    output: Option<(Output, Sender<Order>)>,
    streams: bool,
    recorder: Option<(Mixer, Sender<Order>)>,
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
            Order::Start(owner, tape) => {
                self.voices.retain(|voice| voice.owner != owner);
                if self.voices.len() < MOST_VOICES {
                    self.voices.push(Voice {
                        owner,
                        tape,
                        pace: 1.0,
                        ending: false,
                        wanted: [0.0; 2],
                        level: [0.0; 2],
                    });
                }
            }
            Order::Tune(owner, level, pace) => {
                if let Some(voice) = self.voices.iter_mut().find(|voice| voice.owner == owner) {
                    (voice.wanted, voice.pace) = (level, pace);
                }
            }
            Order::Stop(owner) => self
                .voices
                .iter_mut()
                .filter(|voice| voice.owner == owner)
                .for_each(|voice| voice.ending = true),
            Order::Silence => {
                self.voices.iter_mut().for_each(|voice| voice.ending = true);
                self.flow.quiet();
            }
            Order::Stream(frames) => self.flow.take(&frames),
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
                let sample = voice.tape.sample(voice.pace, rate);
                for side in 0..2 {
                    voice.level[side] += (wanted[side] - voice.level[side]) * follow;
                    frame[side] += sample[side] * voice.level[side];
                }
            }
            let quiet = voice.level[0].max(voice.level[1]) < 1e-4;
            !(voice.ending && quiet) && !voice.tape.ended
        });
        self.flow.add(frames, rate);
        for frame in frames {
            *frame = frame.map(f32::tanh);
        }
    }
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
            streams: false,
            recorder: None,
            #[cfg(feature = "live")]
            allowed: std::env::var_os("THRUST_EDITOR_SILENT").is_none(),
            #[cfg(not(feature = "live"))]
            allowed: true,
            problems: Vec::new(),
        }
    }

    fn clip(&mut self, file: &str) -> Option<Arc<Wave>> {
        if !self.clips.contains_key(file) {
            let (deliver, loading) = channel();
            let (path, name) = (self.folder.join(file), file.to_owned());
            thread::spawn(move || {
                let bytes = std::fs::read(path).map_err(Error::wrap("stage.sound", &name));
                let _ = deliver.send(bytes.and_then(Wave::read));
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
            if sound.at >= clip.seconds {
                sound.playing = sound.again;
                sound.at = if sound.again { sound.at % clip.seconds } else { 0.0 };
            }
        });
        Ok(())
    }

    fn order(&mut self, order: Order) {
        if let Some((_, sender)) = &self.recorder {
            let _ = sender.send(order);
            return;
        }
        if !self.allowed {
            return;
        }
        if self.output.is_none() {
            let (sender, orders) = channel();
            let mixer = Mixer {
                orders,
                voices: Vec::with_capacity(MOST_VOICES),
                flow: Flow::default(),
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

    pub fn record(&mut self, wanted: bool) {
        self.recorder = None;
        self.silence();
        self.playing.clear();
        if wanted {
            let (sender, orders) = channel();
            let mixer = Mixer {
                orders,
                voices: Vec::with_capacity(MOST_VOICES),
                flow: Flow::exact(),
            };
            self.recorder = Some((mixer, sender));
        }
    }

    pub fn recorded(&mut self, count: usize) -> Vec<Frame> {
        let mut frames = vec![[0.0; 2]; count];
        if let Some((mixer, _)) = &mut self.recorder {
            mixer.fill(&mut frames, Stream::RATE);
        }
        frames
    }

    pub fn rest(&mut self, still: bool) {
        if let Some((output, _)) = &self.output
            && let Err(error) = output.set_playing(!still)
        {
            self.problems.push(error.to_string());
        }
    }

    pub fn silence(&mut self) {
        if !self.playing.is_empty() || std::mem::take(&mut self.streams) {
            self.playing.clear();
            self.order(Order::Silence);
        }
    }

    #[cfg(feature = "live")]
    pub fn forget(&mut self) {
        self.clips.clear();
    }

    fn pour(&mut self, world: &mut World, level: f32) {
        let Some(mut stream) = world.resource_mut::<Stream>() else {
            return;
        };
        if stream.frames.is_empty() {
            return;
        }
        let frames = stream.frames.drain(..);
        let frames = frames.map(|frame| (frame * level).to_array()).collect();
        self.streams = true;
        self.order(Order::Stream(frames));
    }

    pub fn hear(&mut self, world: &mut World, ear: &Ear) -> Result<()> {
        let mix = world.resource::<Mix>().copied().unwrap_or_default();
        self.pour(world, mix.level(false));
        let mut query = world.query::<(Entity, &Sound, Option<&Place>), ()>()?;
        let mut now = HashMap::new();
        let mut orders = Vec::new();
        for (entity, sound, place) in query.on(world)?.iter() {
            if !sound.playing || sound.file.is_empty() {
                continue;
            }
            let level = heard(sound, place.map(|place| place.position), ear, &mix);
            let Some(clip) = self.clip(&sound.file) else {
                continue;
            };
            let pace = sound.pace.max(0.01);
            let known = self.playing.get(&entity);
            let known = known.filter(|known| known.goes_on(sound, clip.seconds));
            if known.is_none() {
                let tape = Tape::new(clip, sound.at, sound.again);
                orders.push(Order::Start(entity, Box::new(tape)));
            }
            if known.is_none_or(|known| (known.level, known.pace) != (level, pace)) {
                orders.push(Order::Tune(entity, level, pace));
            }
            now.insert(
                entity,
                Playing {
                    at: sound.at,
                    file: sound.file.clone(),
                    level,
                    pace,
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
            flow: Flow::default(),
        };
        let data = [16_000i16; 500].map(i16::to_le_bytes).concat();
        let clip = Arc::new(Wave::read(wave::tests::wav(1, 16, 1, 1000, &data)).unwrap());
        let tape = Box::new(Tape::new(clip, 0.0, true));
        sender.send(Order::Start(owner, tape)).unwrap();
        sender.send(Order::Tune(owner, [1.0, 0.0], 1.0)).unwrap();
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
    fn a_sound_starts_anew_only_after_a_jump() {
        let known = Playing {
            at: 9.9,
            file: "a.ogg".into(),
            level: [1.0; 2],
            pace: 1.0,
        };
        let at = |at, again| Sound {
            file: "a.ogg".into(),
            at,
            again,
            ..Sound::default()
        };
        assert!(known.goes_on(&at(9.95, false), 10.0) && known.goes_on(&at(0.02, true), 10.0));
        assert!(!known.goes_on(&at(0.02, false), 10.0) && !known.goes_on(&at(4.0, true), 10.0));
        assert!(!known.goes_on(&at(0.02, true), 60.0));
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

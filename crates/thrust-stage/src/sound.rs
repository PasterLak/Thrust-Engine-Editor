use crate::physics::Physics;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use thrust_audio::{Frame, Output, Source};
use thrust_core::math::Vec3;
use thrust_core::{Error, Result};
use thrust_ecs::{Entity, World};
use thrust_play::{Acoustics, Mix, Place, Sound, Soundtrack, Stream};

use flow::Flow;
use hall::{Around, Hall, Heard};
use tape::Tape;
use tune::Tune;
use wave::Wave;

mod flow;
mod hall;
mod tape;
mod tune;
mod wave;

const JUMP: f32 = 0.5;
const MOST_VOICES: usize = 64;
const SMOOTH: f32 = 0.004;
const BLOCK: usize = 512;
const SPOKEN: f32 = 0.05;

enum Order {
    Start(Entity, Box<Tape>),
    Tune(Entity, Frame, f32),
    Stop(Entity),
    Silence,
    Stream(Vec<Frame>),
    Around(Box<thrust_audio::Mixer>),
    Under(Box<thrust_audio::Band>),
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
    around: Option<Box<thrust_audio::Mixer>>,
    under: Option<Box<thrust_audio::Band>>,
    block: Vec<Frame>,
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
    around: bool,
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
    hall: Option<Hall>,
    tune: Option<Tune>,
    allowed: bool,
    pub problems: Vec<String>,
}

pub struct Ear {
    pub from: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
}

impl Mixer {
    fn new(orders: Receiver<Order>, flow: Flow) -> Self {
        Self {
            orders,
            voices: Vec::with_capacity(MOST_VOICES),
            flow,
            around: None,
            under: None,
            block: vec![[0.0; 2]; BLOCK],
        }
    }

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
            Order::Around(mixer) => self.around = Some(mixer),
            Order::Under(band) => self.under = Some(band),
        }
    }
}

fn add(frames: &mut [Frame], block: &mut [Frame], rate: f32, source: &mut impl Source) {
    for part in frames.chunks_mut(BLOCK) {
        let block = &mut block[..part.len()];
        source.fill(block, rate);
        for (frame, more) in part.iter_mut().zip(block) {
            *frame = [frame[0] + more[0], frame[1] + more[1]];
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
        if let Some(around) = &mut self.around {
            add(frames, &mut self.block, rate, around.as_mut());
        }
        if let Some(under) = &mut self.under {
            add(frames, &mut self.block, rate, under.as_mut());
        }
        for frame in frames {
            *frame = frame.map(f32::tanh);
        }
    }
}

fn volume(sound: &Sound, mix: &Mix) -> f32 {
    sound.volume.clamp(0.0, 4.0) * mix.level(sound.music)
}

fn nearness(sound: &Sound, away: f32) -> f32 {
    (1.0 - away / sound.reach).clamp(0.0, 1.0).powi(2)
}

fn heard(sound: &Sound, place: Option<Vec3>, ear: &Ear, mix: &Mix) -> Frame {
    let volume = volume(sound, mix);
    let Some(place) = place.filter(|_| sound.reach > 0.0) else {
        return [volume; 2];
    };
    let way = place - ear.from;
    let side = way.normalize_or_zero().dot(ear.right) * 0.7;
    let level = volume * nearness(sound, way.length());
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
            hall: None,
            tune: None,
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
            match Output::start(Mixer::new(orders, Flow::default())) {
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
        self.hall = None;
        self.tune = None;
        if wanted {
            let (sender, orders) = channel();
            let mixer = Mixer::new(orders, Flow::exact());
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

    #[cfg(feature = "live")]
    pub fn anew(&mut self) {
        if let Some(tune) = &mut self.tune {
            tune.anew();
        }
    }

    pub fn silence(&mut self) {
        if let Some(tune) = &mut self.tune {
            tune.rest();
        }
        if !self.playing.is_empty() || std::mem::take(&mut self.streams) {
            self.playing.clear();
            if let Some(hall) = &mut self.hall {
                hall.quiet();
            }
            self.order(Order::Silence);
        }
    }

    #[cfg(feature = "live")]
    pub fn forget(&mut self) {
        self.clips.clear();
        if let Some(tune) = &mut self.tune {
            tune.forget();
        }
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

    fn play_score(&mut self, score: &Soundtrack, mix: &Mix, spoken: bool) {
        if self.tune.is_none() && !score.song.is_empty() && (self.allowed || self.recorder.is_some()) {
            match Tune::new() {
                Ok((tune, band)) => {
                    self.order(Order::Under(Box::new(band)));
                    self.tune = Some(tune);
                }
                Err(error) => self.problems.push(error.message),
            }
        }
        if let Some(tune) = &mut self.tune {
            let problems = tune.follow(score, &self.folder, mix.level(true), spoken);
            self.problems.extend(problems);
        }
    }

    fn open_hall(&mut self) {
        if self.hall.is_none() && (self.allowed || self.recorder.is_some()) {
            let (hall, mixer) = Hall::new();
            self.order(Order::Around(Box::new(mixer)));
            self.hall = Some(hall);
        }
    }

    pub fn hear(&mut self, world: &mut World, ear: &Ear, physics: &Physics) -> Result<()> {
        let flat = world
            .resource::<thrust_play::Space>()
            .is_some_and(|space| space.flat);
        let acoustics = world.resource::<Acoustics>().copied();
        let acoustics = acoustics.filter(|acoustics| acoustics.around && !flat);
        if acoustics.is_some() {
            self.open_hall();
        }
        let mut hall = self.hall.take();
        let mix = world.resource::<Mix>().copied().unwrap_or_default();
        self.pour(world, mix.level(false));
        let mut query = world.query::<(Entity, &Sound, Option<&Place>), ()>()?;
        let mut now = HashMap::new();
        let mut orders = Vec::new();
        let mut spoken = false;
        for (entity, sound, place) in query.on(world)?.iter() {
            if !sound.playing || sound.file.is_empty() {
                continue;
            }
            let place = place.map(|place| place.position);
            let spot = place.filter(|_| acoustics.is_some() && !sound.music && sound.reach > 0.0);
            let around = spot.is_some() && hall.is_some();
            let level = heard(sound, place, ear, &mix);
            spoken |= sound.speech && level[0].max(level[1]) > SPOKEN;
            let Some(clip) = self.clip(&sound.file) else {
                continue;
            };
            let pace = sound.pace.max(0.01);
            let known = self.playing.get(&entity);
            let moved = known.is_some_and(|known| known.around != around);
            let known = known.filter(|known| !moved && known.goes_on(sound, clip.seconds));
            let tape = || Tape::new(clip, sound.at, sound.again);
            if let Some((hall, place)) = hall.as_mut().zip(spot) {
                let heard = Heard {
                    place,
                    level: volume(sound, &mix) * nearness(sound, place.distance(ear.from)),
                    pace,
                };
                if known.is_some() {
                    hall.tune(entity, &heard, ear);
                } else {
                    hall.start(entity, tape(), &heard, ear);
                }
                if moved {
                    orders.push(Order::Stop(entity));
                }
            } else {
                if let Some(hall) = hall.as_mut().filter(|_| moved) {
                    hall.stop(entity);
                }
                if known.is_none() {
                    orders.push(Order::Start(entity, Box::new(tape())));
                }
            }
            if !around && known.is_none_or(|known| (known.level, known.pace) != (level, pace)) {
                orders.push(Order::Tune(entity, level, pace));
            }
            now.insert(
                entity,
                Playing {
                    at: sound.at,
                    file: sound.file.clone(),
                    level,
                    pace,
                    around,
                },
            );
        }
        for (entity, old) in &self.playing {
            if now.contains_key(entity) {
                continue;
            }
            match hall.as_mut().filter(|_| old.around) {
                Some(hall) => hall.stop(*entity),
                None => orders.push(Order::Stop(*entity)),
            }
        }
        if let Some(hall) = &mut hall {
            let material = acoustics.and_then(|acoustics| hall::material(acoustics.walls));
            hall.update(ear, &Around { physics, material });
        }
        self.hall = hall;
        self.playing = now;
        orders.into_iter().for_each(|order| self.order(order));
        if let Some(score) = world.resource::<Soundtrack>() {
            self.play_score(score, &mix, spoken);
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

use crate::picture::darkroom::free_file;
use crate::screen::Screen;
use crate::session::{STEP, Session};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use thrust_audio::{Frame, save_wav};
use thrust_core::{Error, Result};
use thrust_play::blocks::Moment;
use thrust_play::{Reel, Stream};

const RATE: u32 = 48_000;
const BRIGHTEST: f32 = 16_777_216.0;
const LAST: f32 = 65_535.0;
const SLACK: f64 = 0.01;

struct Shutter {
    light: Vec<u32>,
    linear: [u32; 256],
    encoded: Vec<u16>,
    picture: Vec<u8>,
}

struct Shot {
    name: String,
    file: PathBuf,
    size: [u32; 2],
    child: Child,
    pipe: Option<ChildStdin>,
    shutter: Shutter,
    steps: [u32; 2],
    step: u32,
    sound: Vec<Frame>,
}

#[derive(Default)]
pub struct Filming {
    now: Option<Shot>,
}

impl Shutter {
    fn new([width, height]: [u32; 2]) -> Self {
        let values = width as usize * height as usize * 3;
        Self {
            light: vec![0; values],
            linear: std::array::from_fn(|value| {
                ((value as f32 / 255.0).powf(2.2) * BRIGHTEST).round() as u32
            }),
            encoded: (0..=u16::MAX)
                .map(|value| ((f32::from(value) / LAST).powf(2.0 / 2.2) * LAST).round() as u16)
                .collect(),
            picture: Vec::with_capacity(values * 2),
        }
    }

    fn expose(&mut self, picture: &[u8]) {
        let (lights, pixels) = (self.light.as_chunks_mut::<3>().0, picture.as_chunks::<4>().0);
        for (light, pixel) in lights.iter_mut().zip(pixels) {
            for (light, value) in light.iter_mut().zip(pixel) {
                *light += self.linear[usize::from(*value)];
            }
        }
    }

    fn develop(&mut self, exposures: u32) -> &[u8] {
        self.picture.clear();
        let share = 1.0 / (BRIGHTEST * exposures as f32);
        for light in &mut self.light {
            let root = (*light as f32 * share).sqrt().min(1.0);
            let value = self.encoded[(root * LAST).round() as usize];
            self.picture.extend(value.to_le_bytes());
            *light = 0;
        }
        &self.picture
    }
}

fn ffmpeg() -> Command {
    let mut command = Command::new("ffmpeg");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command.args(["-y", "-loglevel", "error"]);
    command
}

fn encoder(file: &Path, [width, height]: [u32; 2], rate: u32, fine: bool) -> Result<Child> {
    let (format, quality) = if fine {
        ("yuv444p10le", "8")
    } else {
        ("yuv420p", "14")
    };
    let filter =
        format!("crop=trunc(iw/2)*2:trunc(ih/2)*2,scale=out_color_matrix=bt709:out_range=tv,format={format}");
    ffmpeg()
        .args(["-filter_threads", "2", "-f", "rawvideo", "-pix_fmt", "rgb48le"])
        .args([
            "-s",
            &format!("{width}x{height}"),
            "-r",
            &rate.to_string(),
            "-i",
            "-",
        ])
        .args([
            "-vf", &filter, "-c:v", "libx264", "-preset", "veryfast", "-crf", quality,
        ])
        .args([
            "-threads",
            "4",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
        ])
        .args(["-color_trc", "bt709"])
        .arg(file)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(Error::wrap("stage.film", "films need the program ffmpeg"))
}

fn sound_frames(step: u32, [rate, exposures]: [u32; 2]) -> usize {
    let until = |step: u32| u64::from(step) * u64::from(RATE) / u64::from(rate * exposures);
    (until(step + 1) - until(step)) as usize
}

impl Shot {
    fn part(&self, kind: &str) -> PathBuf {
        self.file.with_extension(format!("part.{kind}"))
    }

    fn begin(reel: &Reel, folder: &Path, size: [u32; 2]) -> Result<Self> {
        let file = free_file(folder, &reel.name, "mkv")?;
        let steps = reel.steps();
        let mut child = encoder(&file.with_extension("part.mkv"), size, steps[0], reel.fine)?;
        Ok(Self {
            name: reel.name.clone(),
            file,
            size,
            pipe: child.stdin.take(),
            child,
            shutter: Shutter::new(size),
            steps,
            step: 0,
            sound: Vec::new(),
        })
    }

    fn is_open(&self) -> bool {
        let steps = self.steps[1];
        self.step % steps >= steps - steps.div_ceil(2)
    }

    fn take(&mut self, picture: Option<Vec<u8>>) -> Result<()> {
        let exposures = self.steps[1];
        if let Some(picture) = picture {
            self.shutter.expose(&picture);
        }
        self.step += 1;
        if self.step.is_multiple_of(exposures)
            && let Some(pipe) = &mut self.pipe
        {
            pipe.write_all(self.shutter.develop(exposures.div_ceil(2)))
                .map_err(Error::wrap("stage.film", "ffmpeg takes no pictures"))?;
        }
        Ok(())
    }

    fn finish(mut self) -> Result<PathBuf> {
        let (video, sound) = (self.part("mkv"), self.part("wav"));
        self.pipe = None;
        let failed = |_| Error::new("stage.film", "ffmpeg could not write the film");
        let ended = self.child.wait().map_err(Error::wrap("stage.film", "ffmpeg"))?;
        if !ended.success() {
            return Err(failed(()));
        }
        save_wav(&sound, &self.sound, RATE)?;
        let joined = ffmpeg()
            .arg("-i")
            .arg(&video)
            .arg("-i")
            .arg(&sound)
            .args(["-c", "copy"])
            .arg(&self.file)
            .stdin(Stdio::null())
            .status()
            .map_err(Error::wrap("stage.film", "ffmpeg"))?;
        if !joined.success() {
            return Err(failed(()));
        }
        for part in [&video, &sound] {
            std::fs::remove_file(part).map_err(Error::wrap("stage.film", part.display()))?;
        }
        Ok(self.file)
    }
}

impl Drop for Filming {
    fn drop(&mut self) {
        if let Some(Err(error)) = self.now.take().map(Shot::finish) {
            eprintln!("{error}");
        }
    }
}

fn old_lag(picture: &Value) -> Option<f64> {
    let world = picture.get("world")?;
    if world.get("Moment").and_then(|moment| moment.get("lag")).is_some() {
        return None;
    }
    let clock = world.get("Clock")?;
    let step = clock.get("step")?.as_f64()?;
    let lag = step * f64::from(STEP) - clock.get("time")?.as_f64()?;
    (lag.abs() > SLACK).then_some(lag)
}

impl Session {
    pub(crate) fn catch_up(&mut self, picture: &Value) {
        if let (Some(lag), Some(mut moment)) = (old_lag(picture), self.world.resource_mut::<Moment>()) {
            moment.lag = lag;
        }
    }

    pub fn films_now(&self) -> bool {
        self.filming.now.is_some()
    }

    pub fn time(&self) -> f32 {
        let lag = self.world.resource::<Moment>().map_or(0.0, |moment| moment.lag);
        if lag == 0.0 {
            self.at() as f32 * STEP
        } else {
            (f64::from(self.at()) * f64::from(STEP) - lag) as f32
        }
    }

    pub(crate) fn pace(&mut self) -> f32 {
        let played = f64::from(self.at()) * f64::from(STEP);
        let start = self.world.resource_mut::<Reel>().filter(|reel| reel.start >= 0.0);
        let start = start.map(|mut reel| std::mem::replace(&mut reel.start, -1.0));
        let shot = self.filming.now.as_ref();
        let wanted = shot.map_or(Stream::PER_STEP, |shot| sound_frames(shot.step, shot.steps));
        let pace = shot.map_or(STEP, |shot| 1.0 / (shot.steps[0] * shot.steps[1]) as f32);
        let mut moment = self.world.resource_mut::<Moment>();
        let pace = pace * moment.as_ref().map_or(1.0, |moment| moment.pace());
        if let Some(moment) = &mut moment {
            if played == 0.0 {
                moment.lag = 0.0;
            }
            if let Some(start) = start {
                moment.lag = played - f64::from(start);
            }
            moment.lag += f64::from(STEP) - f64::from(pace);
        }
        drop(moment);
        if let Some(mut stream) = self.world.resource_mut::<Stream>() {
            stream.wanted = wanted as u32;
        }
        pace
    }

    pub fn aim_film(&self, show: &mut Screen) {
        show.films = self.filming.now.as_ref().is_some_and(Shot::is_open);
    }

    pub fn cut(&mut self) {
        let Some(shot) = self.filming.now.take() else {
            return;
        };
        self.sounds.record(false);
        let outcome = shot.finish();
        if let Some(mut reel) = self.world.resource_mut::<Reel>() {
            match outcome {
                Ok(file) => {
                    reel.saved = file.display().to_string();
                    reel.taken = reel.taken.wrapping_add(1);
                }
                Err(error) => reel.trouble = error.message.to_string(),
            }
        }
    }

    fn expose_reel(&mut self, reel: &Reel, show: &mut Screen) -> Result<()> {
        let size = show.picture_size();
        let Some(shot) = &mut self.filming.now else {
            self.filming.now = Some(Shot::begin(reel, &show.album, size)?);
            self.sounds.record(true);
            return Ok(());
        };
        if shot.size != size {
            return Err(Error::new("stage.film", "the size of the picture changed"));
        }
        let picture = show.snapped.take().transpose()?;
        if shot.is_open() && picture.is_none() {
            return Err(Error::new("stage.film", "only scenes in 3D can be filmed"));
        }
        let count = sound_frames(shot.step, shot.steps);
        shot.sound.extend(self.sounds.recorded(count));
        shot.take(picture)
    }

    pub fn film(&mut self, show: &mut Screen) {
        let reel = self.world.resource::<Reel>().cloned();
        let reel = reel.filter(|reel| reel.rolling);
        let shot = self.filming.now.as_ref();
        if shot.is_some_and(|shot| reel.as_ref().is_none_or(|reel| reel.name != shot.name)) {
            self.cut();
        }
        let Some(reel) = reel else { return };
        let outcome = self.expose_reel(&reel, show);
        if outcome.is_err() {
            self.cut();
        }
        let frames = self
            .filming
            .now
            .as_ref()
            .map_or(0, |shot| shot.step / shot.steps[1]);
        if let Some(mut own) = self.world.resource_mut::<Reel>() {
            own.frames = frames;
            match outcome {
                Ok(()) => own.trouble.clear(),
                Err(error) => (own.rolling, own.trouble) = (false, error.message.to_string()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_picture_survives_the_shutter() {
        let picture: Vec<u8> = (0..=255u8).flat_map(|value| [value, 255 - value, 7, 9]).collect();
        let mut shutter = Shutter::new([256, 1]);
        (0..4).for_each(|_| shutter.expose(&picture));
        let shown = shutter.develop(4).to_vec();
        for (index, value) in shown.as_chunks::<2>().0.iter().enumerate() {
            let wanted = u32::from(picture[index / 3 * 4 + index % 3]) * 257;
            assert!(u32::from(u16::from_le_bytes(*value)).abs_diff(wanted) < 130);
        }
    }

    fn played(name: &str, speed: f32) -> Session {
        let root = std::env::temp_dir().join(format!("thrust-lag-{name}-{}", std::process::id()));
        let project = thrust_play::lua::slots::PROJECT;
        let mut session = Session::built(&project, &root).unwrap();
        session.load(&serde_json::json!({})).unwrap();
        run(&mut session, speed);
        session
    }

    fn run(session: &mut Session, speed: f32) {
        for _ in 0..60 {
            session.world.resource_mut::<Moment>().unwrap().speed = speed;
            session.step().unwrap();
        }
    }

    #[test]
    fn the_time_of_the_game_goes_on_from_a_saved_one() {
        let mut session = played("saved", 0.5);
        let time = session.time();
        assert!((time - 0.5).abs() < 0.02, "{time}");
        let ask = |session: &mut Session, load: bool| {
            let mut saves = session.world.resource_mut::<thrust_play::Saves>().unwrap();
            if load {
                saves.load = "slow".into();
            } else {
                saves.save = "slow".into();
            }
            drop(saves);
            session.travel().unwrap()
        };
        ask(&mut session, false);
        run(&mut session, 1.0);
        assert!(ask(&mut session, true).is_some());
        assert_eq!((session.at(), session.time()), (60, time));
    }

    #[test]
    fn an_old_save_keeps_its_time_too() {
        let save = |time: f64, moment: Value| serde_json::json!({ "world": { "Clock": { "step": 600, "time": time }, "Moment": moment } });
        let blank = serde_json::json!({ "speed": 1.0 });
        assert!((old_lag(&save(4.0, blank.clone())).unwrap() - 6.0).abs() < 1e-3);
        assert_eq!(old_lag(&save(10.0, blank)), None);
        assert_eq!(old_lag(&save(4.0, serde_json::json!({ "lag": 6.0 }))), None);
    }

    #[test]
    fn sound_is_as_long_as_the_pictures() {
        assert_eq!(sound_frames(5, [24, 8]), 250);
        assert_eq!(
            (0..210).map(|step| sound_frames(step, [30, 7])).sum::<usize>(),
            48_000
        );
    }
}

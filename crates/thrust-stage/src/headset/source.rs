use super::SHAKE_SECONDS;
#[cfg(feature = "rays")]
use super::light;
use crate::picture::eyes::Layers;
use crate::screen::Screen;
use std::path::Path;
#[cfg(feature = "live")]
use std::path::PathBuf;
use std::time::Duration;
#[cfg(feature = "live")]
use thrust_core::Fov;
use thrust_core::{Error, Result};
use thrust_platform::GlContext;
#[cfg(feature = "live")]
use thrust_xr::SimulatedHead;
use thrust_xr::{Head, Headset, Phase, Side};

#[cfg(feature = "live")]
const WARMING: u32 = 40;

#[cfg(feature = "live")]
pub struct Model {
    name: &'static str,
    size: [u32; 2],
    rate: f32,
    sides: [f32; 4],
}

#[cfg(feature = "live")]
const MODELS: [Model; 6] = [
    model("Quest 3", [2064, 2208], 90.0, [54.0, 40.0, 44.0, 48.0]),
    model("Quest 2", [1832, 1920], 90.0, [49.0, 45.0, 47.0, 48.0]),
    model("Index", [1440, 1600], 120.0, [54.0, 50.0, 54.0, 54.0]),
    model("Vive", [1080, 1200], 90.0, [54.0, 51.0, 55.0, 55.0]),
    model("Reverb G2", [2160, 2160], 90.0, [49.0, 42.0, 45.0, 45.0]),
    model("Pico 4", [2160, 2160], 90.0, [52.0, 47.0, 52.0, 52.0]),
];

#[cfg(feature = "live")]
const fn model(name: &'static str, size: [u32; 2], rate: f32, sides: [f32; 4]) -> Model {
    Model {
        name,
        size,
        rate,
        sides,
    }
}

const PATIENCE: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(20);

pub enum Source {
    Worn(Box<thrust_xr::Session<GlContext>>),
    #[cfg(feature = "rays")]
    Traced(Box<thrust_xr::Session<thrust_xr::Apart>>),
    #[cfg(feature = "live")]
    Simulated {
        head: SimulatedHead,
        layers: Option<Layers>,
        model: &'static Model,
        left: u32,
        seen: u32,
        spent: Vec<f32>,
        picture: PathBuf,
    },
}

pub enum Shown {
    Plain(Box<thrust_xr::Frame<thrust_core::HostLayer>>),
    #[cfg(feature = "rays")]
    Traced(Box<thrust_xr::Frame<thrust_gpu::HostImage>>),
}

pub enum Seen {
    Frame(Box<Head>, Layers, Option<Shown>),
    Nothing,
    Ended,
}

pub struct Place<'a> {
    pub title: &'a str,
    pub root: &'a Path,
    pub cache: &'a Path,
    #[cfg_attr(not(feature = "rays"), allow(dead_code))]
    pub traced: bool,
}

pub fn find(place: &Place<'_>) -> Result<(Source, Screen)> {
    #[cfg(feature = "rays")]
    if place.traced {
        match light::find(place) {
            Ok(found) => return Ok(found),
            Err(error) if matches!(error.code, "xr.no_headset" | "xr.no_runtime") => return Err(error),
            Err(error) => eprintln!("traced light: {error}"),
        }
    }
    let headset = Headset::find(place.title)?;
    let size = headset.eye_size();
    let (session, context) = headset.start_classic(false)?;
    let show = Screen::new(context, None, size, place.root, place.cache)?;
    Ok((Source::Worn(Box::new(session)), show))
}

fn begins(mut poll: impl FnMut() -> Result<Phase>) -> Result<()> {
    let since = std::time::Instant::now();
    loop {
        match poll()? {
            Phase::Running | Phase::Focused => return Ok(()),
            Phase::Ended => break,
            Phase::Idle if since.elapsed() > PATIENCE => break,
            Phase::Idle => std::thread::sleep(PAUSE),
        }
    }
    Err(Error::new(
        "xr.asleep",
        "the headset does not answer, the game opens on the screen",
    ))
}

impl Source {
    pub fn begin(&mut self) -> Result<()> {
        match self {
            Self::Worn(session) => begins(|| session.poll()),
            #[cfg(feature = "rays")]
            Self::Traced(session) => begins(|| session.poll()),
            #[cfg(feature = "live")]
            Self::Simulated { .. } => Ok(()),
        }
    }

    #[cfg_attr(not(feature = "live"), allow(unused_variables))]
    pub fn next(&mut self, show: &mut Screen) -> Result<Seen> {
        match self {
            Self::Worn(session) => {
                if session.poll()? == Phase::Ended {
                    return Ok(Seen::Ended);
                }
                Ok(session.wait()?.map_or(Seen::Nothing, |frame| {
                    let layers = Layers::Plain(frame.targets);
                    Seen::Frame(Box::new(frame.head), layers, Some(Shown::Plain(Box::new(frame))))
                }))
            }
            #[cfg(feature = "rays")]
            Self::Traced(session) => {
                if session.poll()? == Phase::Ended {
                    return Ok(Seen::Ended);
                }
                let Some(frame) = session.wait()? else {
                    return Ok(Seen::Nothing);
                };
                show.keep_rate(frame.period);
                let layers = Layers::Traced(frame.targets);
                let head = Box::new(frame.head);
                Ok(Seen::Frame(head, layers, Some(Shown::Traced(Box::new(frame)))))
            }
            #[cfg(feature = "live")]
            Self::Simulated {
                head,
                layers,
                left,
                model,
                spent,
                seen,
                ..
            } => {
                *seen += 1;
                if *seen > WARMING {
                    spent.push(show.stats().0 as f32);
                }
                if *left == 0 {
                    return Ok(Seen::Ended);
                }
                *left -= 1;
                let known = match *layers {
                    Some(known) => known,
                    None => *layers.insert(show.stand_in_layers()?),
                };
                show.keep_rate(1.0 / model.rate);
                let mut look = head.wait();
                let [outer, inner, up, down] = model.sides.map(f32::to_radians);
                let left = Fov::from_angles([-outer, inner, up, -down]);
                (look.eyes[0].fov, look.eyes[1].fov) = (left, left.mirrored());
                Ok(Seen::Frame(Box::new(look), known, None))
            }
        }
    }

    pub fn shake(&self, wanted: [f32; 2]) -> Result<()> {
        match self {
            Self::Worn(session) => pulse(session, wanted),
            #[cfg(feature = "rays")]
            Self::Traced(session) => pulse(session, wanted),
            #[cfg(feature = "live")]
            Self::Simulated { .. } => Ok(()),
        }
    }

    pub fn leave(&self) -> Result<bool> {
        match self {
            Self::Worn(session) => session.leave().map(|()| false),
            #[cfg(feature = "rays")]
            Self::Traced(session) => session.leave().map(|()| false),
            #[cfg(feature = "live")]
            Self::Simulated { .. } => Ok(true),
        }
    }

    pub fn finish(&mut self, shown: Shown) -> Result<()> {
        match (self, shown) {
            (Self::Worn(session), Shown::Plain(frame)) => session.finish(*frame),
            #[cfg(feature = "rays")]
            (Self::Traced(session), Shown::Traced(frame)) => session.finish(*frame),
            #[cfg(any(feature = "rays", feature = "live"))]
            _ => Ok(()),
        }
    }

    #[cfg(feature = "live")]
    pub fn report(&mut self, show: &mut Screen) -> Result<()> {
        let Self::Simulated {
            layers: Some(layers),
            picture,
            model,
            spent,
            ..
        } = self
        else {
            return Ok(());
        };
        show.save_eyes(layers, picture)?;
        spent.sort_by(f32::total_cmp);
        let middle = spent.get(spent.len() / 2).copied().unwrap_or_default();
        println!(
            "{}",
            serde_json::json!({
                "gpu": middle,
                "limit": 1000.0 / model.rate,
                "size": show.effort().1,
                "about": show.about(),
            })
        );
        Ok(())
    }
}

fn pulse<D: thrust_xr::Drawing>(session: &thrust_xr::Session<D>, wanted: [f32; 2]) -> Result<()> {
    for (side, strength) in [Side::Left, Side::Right].into_iter().zip(wanted) {
        if strength > 0.0 {
            session.pulse(side, strength, SHAKE_SECONDS)?;
        }
    }
    Ok(())
}

#[cfg(feature = "live")]
pub fn simulated(order: &str, place: &Place<'_>) -> Result<(Source, Screen)> {
    let bad = || Error::new("xr.simulated", "frames, a headset and a picture are needed");
    let mut words = order.splitn(3, ':');
    let mut word = || words.next().ok_or_else(bad);
    let (frames, name, picture) = (word()?, word()?, word()?);
    let model = MODELS.iter().find(|model| model.name == name).ok_or_else(bad)?;
    let source = Source::Simulated {
        head: SimulatedHead::new(model.rate),
        layers: None,
        model,
        left: frames.parse().map_err(|_| bad())?,
        seen: 0,
        spent: Vec::new(),
        picture: picture.into(),
    };
    if place.traced {
        return Ok((source, light::stand_in(place, model.size)?));
    }
    let context = crate::server::offscreen()?;
    let show = Screen::new(context, None, model.size, place.root, place.cache)?;
    Ok((source, show))
}

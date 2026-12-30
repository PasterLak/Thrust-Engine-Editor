use crate::eye::{Eye, camera};
use crate::flat::{self, Frame};
use crate::screen::is_flat;
use crate::session::{STEP, Session};
use crate::settings;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use thrust_core::math::Vec2;
use thrust_core::{Error, EventLog, Result};
use thrust_play::{Binds, KEYS, Name, Place};
use thrust_wire::numbers;

const SIZE: [u32; 2] = [1280, 720];
const ROUND: u32 = 45 * 60;
const LONG_ROUND: u32 = 8 * ROUND;
const LONG_EVERY: u32 = 4;
const SHORTEN: Duration = Duration::from_millis(2500);
const MOST_FOUND: usize = 12;
const MOST_KEYS: usize = 24;
const BAD: [&str; 5] = [
    thrust_play::lua::BROKEN,
    "script.error",
    "rules.error",
    "minds.error",
    "script.runtime",
];
const ALWAYS: [&str; 6] = ["Left Mouse", "Space", "Enter", "E", "Up", "Down"];
const WALKS: [[&str; 2]; 4] = [["Left", "A"], ["Right", "D"], ["Up", "W"], ["Down", "S"]];

#[derive(Clone, Debug, PartialEq)]
pub struct Move {
    steps: u32,
    keys: Vec<String>,
    at: [f32; 2],
    look: [f32; 2],
}

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut own = self.0;
        own = (own ^ (own >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        own = (own ^ (own >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        own ^ (own >> 31)
    }

    fn below(&mut self, count: usize) -> usize {
        (self.next() % count.max(1) as u64) as usize
    }

    fn share(&mut self) -> f32 {
        self.below(10_000) as f32 / 10_000.0
    }
}

impl Move {
    pub fn read(value: &Value) -> Option<Self> {
        let keys = value.get("keys")?.as_array()?.iter();
        Some(Self {
            steps: value.get("steps")?.as_u64()? as u32,
            keys: keys.filter_map(|key| Some(key.as_str()?.to_owned())).collect(),
            at: numbers::<2>(value.get("at"))?,
            look: numbers::<2>(value.get("look"))?,
        })
    }

    fn show(&self) -> Value {
        json!({ "steps": self.steps, "keys": self.keys, "at": self.at, "look": self.look })
    }
}

fn eye_of(session: &mut Session) -> Result<Eye> {
    let world = &mut session.world;
    let eye = if is_flat(world) {
        flat::eye(world)?
    } else {
        camera(world)?
    };
    Ok(eye.unwrap_or(Eye {
        from: thrust_core::math::Vec3::new(0.0, 0.0, 10.0),
        forward: thrust_core::math::Vec3::NEG_Z,
        angle: 1.0,
        lean: None,
    }))
}

pub fn feed(session: &mut Session, own: &Move) -> Result<()> {
    let eye = eye_of(session)?;
    let frame = if is_flat(&session.world) {
        Frame::of(&eye, SIZE, true)
    } else {
        Frame::screen(SIZE)
    };
    let keys: Vec<_> = own.keys.iter().map(String::as_str).collect();
    let held = session.keys(&keys);
    session.feed(held, own.look, own.at, &frame);
    session.aim(&eye, own.at, SIZE);
    Ok(())
}

#[derive(Default)]
pub struct Replay {
    moves: Vec<Move>,
    place: usize,
    done: u32,
}

impl Replay {
    pub fn new(moves: Vec<Move>) -> Self {
        Self {
            moves,
            ..Self::default()
        }
    }

    pub fn next(&mut self) -> Option<Move> {
        while self.done >= self.moves.get(self.place)?.steps {
            (self.place, self.done) = (self.place + 1, 0);
        }
        self.done += 1;
        self.moves.get(self.place).cloned()
    }
}

struct Found {
    key: String,
    code: String,
    text: String,
    step: u32,
}

fn key_of(code: &str, text: &str) -> String {
    let mut parts = text.splitn(3, ':');
    let place = (
        parts.next(),
        parts.next().and_then(|line| line.parse::<u32>().ok()),
    );
    match place {
        (Some(file), Some(line)) => format!("{code} {file}:{line}"),
        _ => format!("{code} {text}"),
    }
}

pub(crate) struct Trier {
    session: Session,
    scene: Value,
    name: String,
    keys: Vec<String>,
    dice: Dice,
    longest: u32,
    until: Option<Instant>,
}

enum Source<'m> {
    Dice,
    Known(&'m [Move]),
}

fn keys_of(root: &Path, session: &Session) -> Vec<String> {
    let mut texts = String::new();
    for path in thrust_play_build::folder::all(root) {
        texts.push_str(&std::fs::read_to_string(path).unwrap_or_default());
    }
    let words: HashSet<_> = texts
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_lowercase)
        .collect();
    let mut keys: Vec<String> = ALWAYS.map(str::to_owned).into();
    if let Some(binds) = session.world.resource::<Binds>() {
        let named = binds
            .list
            .iter()
            .filter(|bind| words.contains(&bind.name.to_lowercase()));
        keys.extend(named.filter_map(|bind| bind.keys.first().cloned()));
    }
    let named = KEYS.iter().filter(|key| words.contains(&key.to_lowercase()));
    keys.extend(named.map(|key| (*key).to_owned()));
    let mut seen = HashSet::new();
    keys.retain(|key| key != "Escape" && seen.insert(key.clone()));
    keys.truncate(MOST_KEYS);
    keys
}

impl Trier {
    fn spot(&mut self) -> [f32; 2] {
        let away = [self.dice.share(), self.dice.share()];
        if !is_flat(&self.session.world) || self.dice.below(3) == 0 {
            return away;
        }
        let Ok(eye) = eye_of(&mut self.session) else {
            return away;
        };
        let frame = Frame::of(&eye, SIZE, true);
        let world = &self.session.world;
        let shares: Vec<_> = world
            .entities()
            .filter_map(|entity| {
                let place = world.get::<Place>(entity)?.position.truncate();
                let share = (place - frame.middle) / frame.half.max(Vec2::splat(0.01));
                let share = [share.x * 0.5 + 0.5, 0.5 - share.y * 0.5];
                share.iter().all(|own| (0.0..=1.0).contains(own)).then_some(share)
            })
            .collect();
        shares.get(self.dice.below(shares.len())).copied().unwrap_or(away)
    }

    fn think(&mut self) -> Move {
        let mut keys = Vec::new();
        let taps = self.dice.below(5) == 0;
        if !taps && self.dice.below(5) != 0 {
            let way = WALKS[self.dice.below(WALKS.len())];
            keys.extend(way.map(str::to_owned));
        }
        if self.dice.below(2) == 0 {
            keys.push(self.keys[self.dice.below(self.keys.len())].clone());
        }
        let long = if taps { 6 } else { 90 };
        let looks = !is_flat(&self.session.world) && self.dice.below(3) == 0;
        let turn = |dice: &mut Dice| if looks { (dice.share() - 0.5) * 12.0 } else { 0.0 };
        Move {
            steps: 2 + self.dice.below(long) as u32,
            look: [turn(&mut self.dice), turn(&mut self.dice)],
            at: self.spot(),
            keys,
        }
    }

    fn lost(&self) -> Option<String> {
        let world = &self.session.world;
        let mut all = world.entities();
        let lost = all.find(|entity| {
            let place = world.get::<Place>(*entity);
            place.is_some_and(|place| !place.position.is_finite())
        })?;
        let name = world
            .get::<Name>(lost)
            .map_or("a thing", |name| name.text.as_str());
        Some(format!("`{name}` is nowhere, its place is no number any more"))
    }

    fn round(&mut self, source: &Source, wanted: Option<&str>) -> Result<(Vec<Found>, Vec<Move>, u32)> {
        let _ = std::fs::remove_dir_all(saves());
        self.session.keep_in(saves());
        self.session.load(&self.scene)?;
        self.session.call(&self.name);
        self.session.hand(String::new());
        self.session.keys(&[]);
        let mut replay = match source {
            Source::Dice => Replay::default(),
            Source::Known(moves) => Replay::new(moves.to_vec()),
        };
        let (mut found, mut moves, mut left) = (Vec::<Found>::new(), Vec::<Move>::new(), 0);
        let mut cursor = self
            .session
            .world
            .resource::<EventLog>()
            .map_or(0, |log| log.cursor());
        for step in 0..self.longest {
            let own = match source {
                Source::Known(_) => match replay.next() {
                    Some(own) => own,
                    None => return Ok((found, moves, step)),
                },
                Source::Dice => {
                    if left == 0 {
                        let next = self.think();
                        left = next.steps;
                        moves.push(Move { steps: 0, ..next });
                    }
                    left -= 1;
                    let Some(own) = moves.last_mut() else { continue };
                    own.steps += 1;
                    own.clone()
                }
            };
            feed(&mut self.session, &own)?;
            let done = self.session.step();
            let mut note = |code: &str, text: &str| {
                let key = key_of(code, text);
                if found.iter().all(|own| own.key != key) {
                    let (code, text) = (code.to_owned(), text.to_owned());
                    found.push(Found {
                        key,
                        code,
                        text,
                        step,
                    });
                }
            };
            if let Some(log) = self.session.world.resource::<EventLog>()
                && log.cursor() != cursor
            {
                let bad = log.since(cursor).filter(|event| BAD.contains(&event.code));
                bad.for_each(|event| note(event.code, &event.text));
                cursor = log.cursor();
            }
            if step % 30 == 0
                && let Some(text) = self.lost()
            {
                note("place.lost", &text);
            }
            let ended = done.is_err();
            if let Err(error) = done {
                note(error.code, &error.message);
            }
            let late = step % 60 == 59 && self.until.is_some_and(|until| Instant::now() >= until);
            let there = wanted.is_some_and(|wanted| found.iter().any(|own| own.key == wanted));
            if ended || there || late || self.session.wants_out() {
                return Ok((found, moves, step + 1));
            }
            self.session.travel()?;
        }
        Ok((found, moves, self.longest))
    }

    fn happens(&mut self, moves: &[Move], key: &str) -> bool {
        let done = self.round(&Source::Known(moves), Some(key));
        done.is_ok_and(|(found, ..)| found.iter().any(|own| own.key == key))
    }

    fn shorten(&mut self, mut moves: Vec<Move>, wanted: &str) -> (Vec<Move>, bool) {
        if !self.happens(&moves, wanted) {
            return (moves, false);
        }
        let begun = Instant::now();
        self.until = Some(begun + SHORTEN);
        let mut size = moves.len().div_ceil(2);
        while size > 0 {
            let mut at = 0;
            while at < moves.len() && begun.elapsed() < SHORTEN {
                let end = (at + size).min(moves.len());
                let mut fewer = moves.clone();
                fewer.drain(at..end);
                if self.happens(&fewer, wanted) {
                    moves = fewer;
                } else {
                    at = end;
                }
            }
            size = if size == 1 { 0 } else { size.div_ceil(2) };
        }
        for at in 0..moves.len() {
            for key in (0..moves[at].keys.len()).rev() {
                let mut fewer = moves.clone();
                fewer[at].keys.remove(key);
                if begun.elapsed() < SHORTEN && self.happens(&fewer, wanted) {
                    moves = fewer;
                }
            }
        }
        self.until = None;
        (moves, true)
    }
}

fn until(moves: &[Move], step: u32) -> Vec<Move> {
    let mut left = step + 1;
    let mut out = Vec::new();
    for own in moves {
        if left == 0 {
            break;
        }
        let steps = own.steps.min(left);
        left -= steps;
        out.push(Move { steps, ..own.clone() });
    }
    out
}

fn saves() -> PathBuf {
    std::env::temp_dir().join(format!("thrust-try-{}", std::process::id()))
}

fn tell(news: &Value) {
    println!("{news}");
    let _ = std::io::stdout().flush();
}

pub(crate) fn trier(root: &Path, library: &Path, file: &Path, seed: u64) -> Result<Trier> {
    let session = Session::live(library, root)?;
    let scene = settings::scene(file)?;
    let title = file.file_name().unwrap_or_default().to_string_lossy();
    let keys = keys_of(root, &session);
    Ok(Trier {
        session,
        scene,
        name: title.split('.').next().unwrap_or_default().to_owned(),
        keys,
        dice: Dice(seed),
        longest: ROUND,
        until: None,
    })
}

pub(crate) fn search(own: &mut Trier, limit: Duration, mut tell: impl FnMut(&Value)) -> Result<()> {
    let begun = Instant::now();
    let (mut known, mut rounds, mut steps) = (HashSet::new(), 0, 0u64);
    while begun.elapsed() < limit && known.len() < MOST_FOUND {
        rounds += 1;
        own.longest = if rounds % LONG_EVERY == 0 {
            LONG_ROUND
        } else {
            ROUND
        };
        own.until = Some(begun + limit);
        let (found, moves, lasted) = own.round(&Source::Dice, None)?;
        own.until = None;
        steps += u64::from(lasted);
        for one in found {
            if !known.insert(one.key.clone()) {
                continue;
            }
            let (moves, sure) = own.shorten(until(&moves, one.step), &one.key);
            let lasts: u32 = moves.iter().map(|own| own.steps).sum();
            tell(&json!({
                "say": "found", "key": one.key, "code": one.code, "text": one.text, "sure": sure, "steps": lasts,
                "moves": moves.iter().map(Move::show).collect::<Value>(),
            }));
        }
        tell(&json!({
            "say": "round", "rounds": rounds, "played": steps as f32 * STEP,
            "share": (begun.elapsed().as_secs_f32() / limit.as_secs_f32()).min(1.0),
        }));
    }
    tell(&json!({
        "say": "done", "rounds": rounds, "played": steps as f32 * STEP, "found": known.len(),
    }));
    Ok(())
}

pub fn run(words: &[PathBuf]) -> Result<()> {
    let missing = || Error::new("stage.try", "folder, library, scene, seconds and seed are needed");
    let [root, library, file, seconds, seed] = words else {
        return Err(missing());
    };
    let number = |word: &PathBuf| word.to_string_lossy().parse::<u64>().map_err(|_| missing());
    let limit = Duration::from_secs(number(seconds)?.clamp(1, 3600));
    let mut own = trier(root, library, file, number(seed)?)?;
    let done = search(&mut own, limit, tell);
    let _ = std::fs::remove_dir_all(saves());
    done
}

pub fn read_moves(message: &Value) -> Vec<Move> {
    let moves = message.get("moves").and_then(Value::as_array);
    moves.into_iter().flatten().filter_map(Move::read).collect()
}

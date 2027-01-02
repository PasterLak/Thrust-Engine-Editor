use crate::beat::{Beat, is_due};
use crate::eye::{Eye, matrix_of, places};
use crate::picture::painter::Painter;
use crate::picture::studio::{self, Order};
use crate::picture::{Outline, Show, oven};
use crate::probes::{Probes, drops};
use crate::screen::{Screen, is_flat};
use crate::session::{STEP, Session};
use crate::thumbs::Finger;
use crate::tries::Replay;
use crate::widgets::pointer_of;
use crate::{scene, settings};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};
use thrust_core::math::{Affine3A, Vec3};
use thrust_core::{Error, EventLog, Result};
use thrust_ecs::Entity;
use thrust_gl::{Renderer, RendererConfig};
use thrust_platform::{GlConfig, GlContext, GlFlavor};
use thrust_play::Thing;
use thrust_wire::{Link, Message, number, numbers, text};

const IDLE: Duration = Duration::from_millis(25);
const CALM: Duration = Duration::from_secs(3);
const BUSY: Duration = Duration::from_micros(500);
const PULSE: Duration = Duration::from_millis(500);
const REPORT: Duration = Duration::from_millis(66);
const CREDITS: u32 = 3;
const MOST_STEPS: u32 = 5;
const LISTED: usize = 200;

struct Server {
    link: Link,
    session: Session,
    show: Screen,
    eye: Eye,
    size: [u32; 2],
    through_game: bool,
    playing: bool,
    dirty: bool,
    credits: u32,
    watched: u32,
    others: Vec<u32>,
    probes: Probes,
    held: u32,
    struck: u32,
    replay: Option<Replay>,
    look: [f32; 2],
    cursor: [f32; 2],
    down: Vec<&'static str>,
    stick: [f32; 4],
    fingers: Vec<Finger>,
    thumbed: bool,
    typed: String,
    wheel: f32,
    buttons: bool,
    speed: f32,
    owed: f32,
    last: Instant,
    beat: Beat,
    reported: Instant,
    shown: f32,
    events: u64,
    counts: HashMap<(u64, &'static str, u64), u32>,
    step_time: Duration,
    frame_time: Duration,
    loading: usize,
}

fn rows(matrix: &Affine3A) -> [f32; 12] {
    matrix.to_cols_array()
}

impl Server {
    fn problem(&self, code: &str, message: &str) {
        self.link
            .say(json!({ "say": "event", "level": "error", "code": code, "text": message }));
    }

    fn catalogue(&mut self) {
        let (_, registry) = self.session.parts();
        let catalogue = scene::catalogue(registry);
        self.link.say(catalogue);
    }

    fn changed(&mut self, outcome: Result<Vec<String>>) {
        self.dirty = true;
        match outcome {
            Ok(problems) => problems.iter().for_each(|text| self.problem("scene.part", text)),
            Err(error) => self.problem(error.code, &error.message),
        }
    }

    fn time(&mut self, mode: &str, message: &Value) -> Result<()> {
        match mode {
            "play" => {
                self.playing = true;
                self.last = Instant::now();
                self.owed = 0.0;
            }
            "pause" => self.playing = false,
            "step" => {
                self.playing = false;
                self.advance()?;
            }
            "speed" => self.speed = (number(message, "speed") as f32).clamp(0.05, 8.0),
            "rewind" => {
                self.playing = false;
                self.session.rewind(number(message, "to") as u32)?;
                self.shown = self.session.time();
                self.show.rewound();
            }
            _ => return Err(Error::new("stage.message", format!("unknown time mode {mode}"))),
        }
        self.dirty = true;
        self.reported = Instant::now() - REPORT;
        Ok(())
    }

    fn pick(&mut self, message: &Value) {
        let (Some(from), Some(way)) = (
            numbers::<3>(message.get("from")),
            numbers::<3>(message.get("way")),
        ) else {
            return;
        };
        let way = Vec3::from(way).normalize_or(Vec3::NEG_Z);
        let skip = message.get("skip").and_then(Value::as_array);
        let skip = skip.into_iter().flatten().filter_map(Value::as_u64);
        let skip: Vec<_> = skip
            .filter_map(|id| scene::find(&self.session.world, id as u32))
            .collect();
        let found = self.show.pick(from.into(), way, |entity| !skip.contains(&entity));
        let id = found.and_then(|(entity, _)| Some(self.session.world.get::<Thing>(entity)?.id));
        self.link.say(json!({
            "say": "picked", "why": text(message, "why"), "id": id.unwrap_or(0),
            "point": found.map(|(_, point)| point.to_array()),
        }));
    }

    fn hear(&mut self, message: &Value) -> Result<bool> {
        match text(message, "do") {
            "scene" => {
                self.playing = false;
                self.session.sounds.anew();
                if let Some(mut binds) = self.session.world.resource_mut::<thrust_play::Binds>() {
                    binds.renew();
                }
                let outcome = self.session.load(message.get("scene").unwrap_or(&Value::Null));
                self.session.call(text(message, "name"));
                self.replay = None;
                self.changed(outcome);
            }
            "set" => {
                let (world, registry) = self.session.parts();
                let outcome = scene::set(world, registry, message);
                self.changed(outcome);
            }
            "remove" => {
                if let Some(entity) = scene::find(&self.session.world, number(message, "id") as u32) {
                    self.session.world.despawn(entity);
                }
                self.dirty = true;
            }
            "world" => {
                let (world, registry) = self.session.parts();
                let outcome = scene::set_world(world, registry, message).map(|()| Vec::new());
                self.changed(outcome);
            }
            "time" => {
                if let Err(error) = self.time(text(message, "mode"), message) {
                    self.problem(error.code, &error.message);
                }
            }
            "view" => {
                if let Some([x, y, z, right, up, back, angle]) = numbers::<7>(message.get("view")) {
                    self.eye = Eye {
                        from: Vec3::new(x, y, z),
                        forward: Vec3::new(right, up, back).normalize_or(Vec3::NEG_Z),
                        angle,
                        lean: None,
                    };
                }
                if let Some(size) = numbers::<2>(message.get("size")) {
                    self.size = size.map(|side| (side as u32).clamp(64, 8192));
                    self.show.resize(self.size)?;
                }
                self.through_game = message.get("game").and_then(Value::as_bool).unwrap_or(false);
                self.dirty = true;
            }
            "material" => {
                let name = text(message, "name");
                match message.get("value").filter(|value| !value.is_null()) {
                    Some(value) => self.show.learn(name, value),
                    None => self.show.unlearn(name),
                }
                self.dirty = true;
            }
            "watch" => {
                self.watched = number(message, "id") as u32;
                let also = message.get("also").and_then(Value::as_array);
                let ids = also.into_iter().flatten().filter_map(Value::as_u64);
                self.others = ids.map(|id| id as u32).collect();
                self.dirty = true;
                self.reported = Instant::now() - REPORT;
            }
            "controls" => {
                let down = message.get("keys").and_then(Value::as_array);
                let down: Vec<_> = down.into_iter().flatten().filter_map(Value::as_str).collect();
                let held = self.session.keys(&down);
                self.struck |= held & !self.held;
                self.held = held;
                self.down = down.iter().filter_map(|key| crate::thumbs::known(key)).collect();
                self.stick = numbers::<4>(message.get("stick")).unwrap_or_default();
                self.touch(message.get("fingers"));
                let [x, y] = numbers::<2>(message.get("look")).unwrap_or_default();
                self.look[0] += x;
                self.look[1] += y;
                self.typed.push_str(text(message, "typed"));
                self.wheel += message.get("wheel").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                if let Some(at) = numbers::<2>(message.get("at")) {
                    self.cursor = at;
                }
            }
            "keys" => {
                let binds = crate::keys::read_binds(message.get("value"));
                self.session
                    .world
                    .insert_resource(thrust_play::Binds::new(&binds));
            }
            "hang" => loop {
                std::thread::park();
            },
            "replay" => {
                self.replay = Some(Replay::new(crate::tries::read_moves(message)));
                self.time("play", message)?;
            }
            "graphs" => self.probes.learn(message),
            "drop" => self.link.say(drops(&self.show, &self.session.world, message)),
            "pick" => self.pick(message),
            "seen" => self.credits = (self.credits + 1).min(CREDITS),
            "beat" => self.beat.hear(Instant::now()),
            "assets" => {
                let touched = message.get("touched").and_then(Value::as_array);
                let touched = touched.into_iter().flatten().filter_map(Value::as_str);
                self.show.assets_changed(&touched.collect::<Vec<_>>());
                self.session.sounds.forget();
                self.dirty = true;
            }
            "imports" => {
                let value = message.get("value").unwrap_or(&Value::Null);
                self.show.set_ways(value)?;
                self.dirty = true;
            }
            "shaders" => {
                self.show.shaders_changed();
                self.dirty = true;
            }
            "buffer" => {
                self.show.show_buffer(text(message, "name"));
                self.dirty = true;
            }
            "rebaked" => {
                self.show.rebaked();
                self.dirty = true;
            }
            "unbake" => {
                self.show.unbake(&self.session.world);
                self.dirty = true;
            }
            "still" => {
                if let Err(error) = self.order_still(message) {
                    let mut news = studio::failure(&error);
                    news["say"] = "still".into();
                    self.link.say(news);
                }
            }
            "enough" => self.show.finish_still(),
            "quit" => return Ok(false),
            other => self.problem("stage.message", &format!("unknown message {other}")),
        }
        Ok(true)
    }

    fn order_still(&mut self, message: &Value) -> Result<()> {
        let order = Order::read(message)
            .ok_or_else(|| Error::new("stage.message", "the order for a picture is not complete"))?;
        let game = message.get("game").and_then(Value::as_bool) == Some(true);
        let camera = if game {
            self.show.camera(&mut self.session.world)?
        } else {
            Some(self.eye)
        };
        let eye = camera.ok_or_else(|| Error::new("still.camera", "the scene has no camera"))?;
        let time = self.session.time();
        let world = &mut self.session.world;
        self.dirty = true;
        self.show.shoot(order, world, eye, [time, STEP])
    }

    fn touch(&mut self, now: Option<&Value>) {
        let read = |row: &Value| {
            let [id, x, y] = numbers::<3>(Some(row))?;
            Some((id as u64, [x, y]))
        };
        let rows = now.and_then(Value::as_array).into_iter().flatten();
        let now: Vec<_> = rows.filter_map(read).collect();
        for finger in &mut self.fingers {
            match now.iter().find(|(id, _)| *id == finger.id) {
                Some((_, at)) => finger.at = *at,
                None => finger.ended = true,
            }
        }
        for (id, at) in now {
            if !self.fingers.iter().any(|finger| finger.id == id) {
                self.fingers.push(Finger { id, at, ended: false });
            }
        }
    }

    fn follow_replay(&mut self) -> Result<()> {
        match self.replay.as_mut().and_then(Replay::next) {
            Some(own) => crate::tries::feed(&mut self.session, &own),
            None => {
                self.replay = None;
                self.playing = false;
                self.link.say(json!({ "say": "replayed" }));
                Ok(())
            }
        }
    }

    fn take_input(&mut self, eye: &Eye, frame: &crate::flat::Frame) -> Result<()> {
        let mut fed = crate::thumbs::Input {
            down: self.down.clone(),
            stick: self.stick,
            look: std::mem::take(&mut self.look),
            cursor: self.cursor,
        };
        let place = (self.show.size(), crate::session::STEP);
        self.session
            .finger((self.show.flat(), frame), &self.fingers, place, &mut fed)?;
        self.fingers.retain(|finger| !finger.ended);
        if fed.down != self.down {
            self.held = self.session.keys(&fed.down);
            self.struck = 0;
        } else if self.thumbed {
            self.held = self.session.keys(&self.down);
        }
        self.thumbed = fed.down != self.down;
        self.session.lean(fed.stick);
        let cursor = fed.cursor;
        let held = self.held | std::mem::take(&mut self.struck);
        let fed = (held, fed.look, cursor);
        let turned = std::mem::take(&mut self.wheel);
        self.session.wheel(&self.show, frame.point(cursor), turned)?;
        let typed = std::mem::take(&mut self.typed);
        let pointer = pointer_of(&self.session.world, eye, cursor, self.show.size());
        self.buttons = self.session.hover(&self.show, frame, fed, (&typed, pointer))?;
        self.session.aim(eye, cursor, self.show.size());
        Ok(())
    }

    fn advance(&mut self) -> Result<()> {
        let eye = self.eye()?;
        let frame = self.show.look(&self.session.world, &eye, self.through_game);
        if self.replay.is_some() {
            self.follow_replay()?;
        } else {
            self.take_input(&eye, &frame)?;
        }
        let start = Instant::now();
        let outcome = self.session.step();
        self.step_time = start.elapsed();
        let at = self.session.at();
        let (world, registry) = self.session.parts();
        self.probes.sample(world, registry, at);
        self.dirty = true;
        if let Err(error) = outcome {
            self.playing = false;
            self.reported = Instant::now() - REPORT;
            self.problem(error.code, &error.message);
        }
        if self.session.wants_out() {
            self.playing = false;
            self.link.say(json!({ "say": "over" }));
        }
        match self.session.travel() {
            Ok(Some((name, problems))) => {
                self.link.say(json!({ "say": "level", "name": name }));
                self.changed(Ok(problems));
            }
            Ok(None) => {}
            Err(error) => self.problem(error.code, &error.message),
        }
        Ok(())
    }

    fn play(&mut self) -> Result<()> {
        self.session.online.idle();
        if self.session.waits(&mut self.show)? {
            self.last = Instant::now();
            self.dirty = true;
            return Ok(());
        }
        let now = Instant::now();
        if self.session.films_now() {
            self.owed = if self.dirty { 0.0 } else { STEP };
        } else if let Some(passed) = self.beat.passed(self.last, now) {
            self.owed += passed * self.speed;
        } else {
            return Ok(());
        }
        self.last = now;
        let mut steps = 0;
        while is_due(self.owed) && self.playing {
            if steps == MOST_STEPS {
                self.owed = 0.0;
                break;
            }
            self.owed -= STEP;
            self.advance()?;
            steps += 1;
        }
        Ok(())
    }

    fn eye(&mut self) -> Result<Eye> {
        let game = if self.through_game {
            let world = &mut self.session.world;
            let plain = is_flat(world).then(|| Eye::flat(10.0));
            self.show.camera(world)?.or(plain)
        } else {
            None
        };
        Ok(game.unwrap_or(self.eye))
    }

    fn draw(&mut self) -> Result<()> {
        let start = Instant::now();
        let eye = self.eye()?;
        let time = self.session.time();
        let passed = match self.session.at() {
            0 => STEP,
            _ => (time - self.shown).clamp(0.0, STEP * MOST_STEPS as f32),
        };
        self.shown = time;
        let how = [self.through_game, self.playing];
        let near = self.watched_entity();
        self.show.attend(near);
        self.session.aim_film(&mut self.show);
        let world = &mut self.session.world;
        self.show.draw(world, eye, how, time, [passed, STEP])?;
        if self.playing {
            self.session.film(&mut self.show);
        }
        let drawn = start.elapsed();
        let [x, y, z] = eye.from.to_array();
        let [right, up, back] = eye.forward.to_array();
        let sent = self.show.send([x, y, z, right, up, back, eye.angle])?;
        sent.into_iter().for_each(|picture| self.link.show(picture));
        self.frame_time = start.elapsed();
        if self.playing {
            let [draw, read] = [drawn, self.frame_time - drawn].map(|time| time.as_secs_f32() * 1000.0);
            let gpu = self.show.stats().0 as f32;
            self.session.laps.frame(draw, read, gpu);
        }
        self.credits -= 1;
        self.dirty = false;
        let silent = std::mem::take(&mut self.session.sounds.problems);
        for problem in std::mem::take(&mut self.show.problems).into_iter().chain(silent) {
            self.problem("stage.asset", &problem);
        }
        for (name, flaws) in std::mem::take(&mut self.show.flaws) {
            let flaws = flaws.iter().map(|flaw| json!([flaw.line, flaw.text]));
            self.link
                .say(json!({ "say": "shader", "name": name, "flaws": flaws.collect::<Vec<_>>() }));
        }
        Ok(())
    }

    fn watched_entity(&self) -> Option<Entity> {
        if self.watched == 0 {
            return None;
        }
        scene::find(&self.session.world, self.watched)
    }

    fn report(&mut self) -> Result<()> {
        self.reported = Instant::now();
        if let Some(samples) = self.probes.take() {
            self.link.say(samples);
        }
        if let Some(laps) = self.session.laps.take() {
            self.link.say(laps);
        }
        let typing = self.session.is_typing()?;
        let world = &self.session.world;
        if let Some(log) = world.resource::<EventLog>()
            && log.cursor() != self.events
        {
            let mut counts = HashMap::with_capacity(self.counts.len());
            for event in log.since(0) {
                let key = (
                    event.first_step,
                    event.code,
                    thrust_core::Fnv::default().write(event.text.as_bytes()).finish(),
                );
                let before = self.counts.get(&key).copied().unwrap_or(0);
                counts.insert(key, event.count);
                if event.cursor > self.events {
                    let count = event.count.saturating_sub(before).max(1);
                    let broken = event.code == thrust_play::lua::BROKEN;
                    let level = if broken { "error" } else { "note" };
                    self.link.say(json!({
                        "say": "event", "level": level, "code": event.code, "text": event.text,
                        "count": count,
                    }));
                }
            }
            self.counts = counts;
            self.events = log.cursor();
        }
        let (gpu, [triangles, draws]) = self.show.stats();
        self.link.say(json!({
            "say": "status", "step": self.session.at(), "playing": self.playing,
            "kept": self.session.history.range(), "count": world.len(),
            "step_ms": self.step_time.as_secs_f64() * 1000.0,
            "frame_ms": self.frame_time.as_secs_f64() * 1000.0,
            "gpu_ms": gpu, "triangles": triangles, "draws": draws, "flat": is_flat(world), "buttons": self.buttons,
            "typing": typing,
            "spawned": scene::spawned(world, LISTED),
        }));
        let Some(entity) = self.watched_entity() else {
            let (world, registry) = self.session.parts();
            let own = json!({
                "say": "watched", "id": self.watched, "others": [], "parts": {},
                "world": scene::resources(world, registry),
            });
            self.link.say(own);
            return Ok(());
        };
        let known = places(&mut self.session.world)?;
        let matrix = matrix_of(&self.session.world, &known, entity);
        let area = || {
            let [low, high] = oven::area(&self.session.world, entity)?;
            Some(Outline { matrix, low, high })
        };
        let outline = self.show.outline(entity).or_else(area);
        let [low, high] = outline
            .as_ref()
            .map_or([Vec3::ZERO; 2], |outline| [outline.low, outline.high]);
        let matrix = outline.map_or(matrix, |outline| outline.matrix);
        let id = self.watched;
        let others: Vec<_> = self
            .others
            .iter()
            .filter_map(|id| self.show.outline(scene::find(&self.session.world, *id)?))
            .map(|outline| {
                json!({
                    "matrix": rows(&outline.matrix), "low": outline.low.to_array(),
                    "high": outline.high.to_array(),
                })
            })
            .collect();
        let (world, registry) = self.session.parts();
        let message = json!({
            "say": "watched", "id": id, "others": others, "parts": scene::parts_of(world, registry, entity),
            "world": scene::resources(world, registry),
            "matrix": rows(&matrix), "low": low.to_array(), "high": high.to_array(),
        });
        self.link.say(message);
        Ok(())
    }

    fn poll_code(&mut self) {
        match self.session.poll() {
            Ok(Some(reload)) => {
                self.link.say(reload);
                self.catalogue();
                self.dirty = true;
            }
            Ok(None) => {}
            Err(error) => self.problem(error.code, &error.message),
        }
    }

    fn run(&mut self, beat: &AtomicU64) -> Result<()> {
        let mut busy = Instant::now();
        loop {
            beat.fetch_add(1, Ordering::Relaxed);
            loop {
                match self.link.incoming.try_recv() {
                    Ok(Message::Text(message)) => {
                        busy = Instant::now();
                        if !self.hear(&message)? {
                            return Ok(());
                        }
                    }
                    Ok(Message::Picture(_)) => {}
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return Ok(()),
                }
            }
            if let Some(page) = self.link.spare() {
                self.show.reuse(page)?;
            }
            for picture in self.show.arrived(false)? {
                self.link.show(picture);
            }
            self.poll_code();
            if self.playing {
                self.play()?;
            }
            if self.show.collect() {
                self.dirty = true;
                for (model, shape) in self.show.shapes.drain(..) {
                    self.session.physics.learn(model, shape);
                }
                for (file, seconds) in self.show.lengths.drain(..) {
                    self.session.films.learn(file, seconds);
                }
                for (model, moves) in std::mem::take(&mut self.show.moves) {
                    let names: Vec<_> = moves.clips.iter().map(|(name, _)| name).collect();
                    self.link.say(json!({
                        "say": "moves", "model": model, "names": names, "joints": moves.joints,
                    }));
                    self.session.actors.learn(model, moves);
                }
            }
            let loading = self.show.loading();
            if loading != self.loading {
                self.loading = loading;
                tell(&self.link, "files", loading);
            }
            if let Some((state, trouble)) = self.show.light_news() {
                self.link
                    .say(json!({ "say": "light", "state": state, "trouble": trouble }));
            }
            for mut news in self.show.baked_news() {
                news["say"] = "baked".into();
                self.link.say(news);
            }
            for mut news in self.show.still_news() {
                news["say"] = "still".into();
                self.link.say(news);
            }
            if self.playing {
                let eye = self.eye()?;
                self.session
                    .sounds
                    .hear(&mut self.session.world, &eye.ear(), &self.session.physics)?;
            } else {
                self.session.cut();
                self.session.sounds.silence();
            }
            self.dirty |= !self.playing && self.show.previews();
            let settling = !self.playing && self.show.is_settling();
            let drew = (self.dirty || settling) && self.credits > 0;
            if drew {
                if self.dirty {
                    self.show.unsettle();
                }
                self.draw()?;
            }
            if (drew || self.playing) && self.reported.elapsed() >= REPORT {
                self.report()?;
            }
            if drew {
                busy = Instant::now();
                continue;
            }
            if self.playing || self.show.is_sending() {
                std::thread::sleep(BUSY);
                continue;
            }
            match self.link.incoming.recv_timeout(IDLE) {
                Ok(Message::Text(message)) => {
                    busy = Instant::now();
                    if !self.hear(&message)? {
                        return Ok(());
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
                Err(RecvTimeoutError::Timeout) if busy.elapsed() > CALM => {
                    self.show.warm_buffers();
                    self.session.physics.prepare(&mut self.session.world)?;
                }
                _ => {}
            }
            if self.reported.elapsed() >= REPORT * 4 {
                self.report()?;
            }
        }
    }
}

pub fn offscreen() -> Result<GlContext> {
    GlContext::offscreen(GlConfig {
        flavor: GlFlavor::Desktop,
        debug: false,
        vertical_sync: false,
    })
}

fn wait_for_project(link: &Link) -> Option<(PathBuf, PathBuf)> {
    loop {
        match link.incoming.recv() {
            Ok(Message::Text(message)) if text(&message, "do") == "open" => {
                let path = |name: &str| PathBuf::from(text(&message, name));
                return Some((path("root"), path("library")));
            }
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

fn tell(link: &Link, what: &str, left: usize) {
    link.say(json!({ "say": "doing", "what": what, "left": left }));
}

pub fn run(address: &str, token: &str, cache: &Path) -> Result<()> {
    let link = Link::connect(address, token)?;
    let size = [640, 360];
    let mut config = RendererConfig {
        output: size,
        quality: settings::usual_quality(),
        coding: None,
    };
    tell(&link, "shaders", 0);
    let context = offscreen()?;
    let mut renderer = Renderer::new(context.clone(), &config)?;
    tell(&link, "", 0);
    let Some((root, library)) = wait_for_project(&link) else {
        return Ok(());
    };
    let quality = settings::quality(&root);
    if quality != config.quality {
        config.quality = quality;
        tell(&link, "shaders", 0);
        drop(renderer);
        renderer = Renderer::new(context.clone(), &config)?;
    }
    tell(&link, "scene", 0);
    let mut solid = Show::with(Painter::Plain(Box::new(renderer)), &root, cache)?;
    if let Some(scale) = settings::traced(&root) {
        solid.trace(size, scale);
    }
    let mut show = Screen::new(context, Some(solid), size, &root, cache)?;
    show.ahead = true;
    let session = match Session::live(&library, &root) {
        Ok(session) => session,
        Err(error) => {
            link.say(json!({
                "say": "event", "level": "error", "code": error.code, "text": error.message,
            }));
            std::thread::sleep(Duration::from_millis(200));
            return Err(error);
        }
    };
    let now = Instant::now();
    let mut server = Server {
        link,
        session,
        show,
        eye: Eye {
            from: Vec3::new(6.0, 5.0, 9.0),
            forward: Vec3::new(-0.5, -0.4, -0.8),
            angle: 60f32.to_radians(),
            lean: None,
        },
        size,
        through_game: false,
        playing: false,
        dirty: false,
        credits: CREDITS,
        watched: 0,
        others: Vec::new(),
        probes: Probes::default(),
        held: 0,
        struck: 0,
        replay: None,
        look: [0.0; 2],
        cursor: [0.5; 2],
        down: Vec::new(),
        stick: [0.0; 4],
        fingers: Vec::new(),
        thumbed: false,
        typed: String::new(),
        wheel: 0.0,
        buttons: false,
        speed: 1.0,
        owed: 0.0,
        last: now,
        beat: Beat::default(),
        reported: now,
        shown: 0.0,
        events: 0,
        counts: HashMap::new(),
        step_time: Duration::ZERO,
        frame_time: Duration::ZERO,
        loading: 0,
    };
    server.link.say(json!({ "say": "ready" }));
    server.catalogue();
    let beat = Arc::new(AtomicU64::new(1));
    let (own, voice) = (beat.clone(), server.link.voice());
    std::thread::spawn(move || {
        while voice.say(json!({ "say": "alive", "beat": own.load(Ordering::Relaxed) })) {
            std::thread::sleep(PULSE);
        }
    });
    server.run(&beat)
}

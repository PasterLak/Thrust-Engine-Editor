mod press;
mod strokes;

use crate::app::{App, Moment};
use crate::code::Task;
use crate::dock::PANES;
use crate::home::{read, write};
use crate::palette::TARGETS;
use crate::project::Project;
use crate::tongue::Tongue;
use crate::work::{Act, Work};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use thrust_core::{Error, Result};
use thrust_platform::{GlConfig, GlContext, GlFlavor};
use thrust_ui::{Gpu, Modifiers, Pointer, Stroke, Typed};
use thrust_wire::{number, numbers, text};

const PAUSE: Duration = Duration::from_millis(3);
const SLOW: f32 = 16.0;

struct Driver {
    app: App,
    gpu: Gpu,
    size: [u32; 2],
    begun: Instant,
    pointer: Pointer,
    held: u32,
    down: Vec<&'static str>,
    look: [f32; 2],
    stick: [f32; 4],
    times: Vec<[f32; 2]>,
}

fn bytes_of(hex: &str) -> Vec<u8> {
    let digits: Vec<_> = hex.chars().filter_map(|digit| digit.to_digit(16)).collect();
    let pairs = digits.as_chunks::<2>().0.iter();
    pairs.map(|[high, low]| (high * 16 + low) as u8).collect()
}

fn failed(text: impl std::fmt::Display) -> Error {
    Error::new("drive", text)
}

fn named(name: &str) -> Option<Act> {
    Some(match name {
        "play" => Act::Play,
        "stop" => Act::Stop,
        "step" => Act::Step,
        "undo" => Act::Undo,
        "redo" => Act::Redo,
        "delete" => Act::Delete,
        "duplicate" => Act::Duplicate,
        "focus" => Act::Focus,
        "game" => Act::Game,
        "camera" => Act::Camera,
        "close" => Act::Close,
        "log" => Act::Log,
        "agents" => Act::Agents,
        "search" => Act::Search,
        "prefab" => Act::SavePrefab,
        "files" => Act::Open(crate::drawer::Tab::Files),
        "library" => Act::Open(crate::drawer::Tab::Library),
        "scenes" => Act::Enter("scenes".into()),
        "materials" => Act::Enter("materials".into()),
        "scripts" => Act::Enter("scripts".into()),
        "project" => Act::Settings(crate::settings::Page::Project),
        "editor" => Act::Settings(crate::settings::Page::Editor),
        "exporting" => Act::Settings(crate::settings::Page::Export),
        "speed" => Act::Open(crate::drawer::Tab::Speed),
        "history" => Act::Open(crate::drawer::Tab::History),
        "versions" => Act::Open(crate::drawer::Tab::Versions),
        "restart" => Act::Restart,
        "here" => Act::PlayHere,
        "drop" => Act::Drop,
        "bake" => Act::Bake,
        "try" => Act::Try,
        "replay" => Act::Replay(0),
        "unbake" => Act::Unbake,
        "shape" => Act::Shape,
        "new script" => Act::Ask(crate::palette::Mode::Script),
        "translate" => Act::Ask(crate::palette::Mode::Language),
        "new scene" => Act::Ask(crate::palette::Mode::Scene),
        "stop baking" => Act::StopBake,
        "render" => Act::Render,
        "together" => Act::Together,
        "wear" => Act::Wear,
        "unwear" => Act::TakeOff,
        "peek" => Act::Peek(0),
        "headset" => Act::Settings(crate::settings::Page::Headset),
        "enough" => Act::RenderEnough,
        "rendering" => Act::Settings(crate::settings::Page::Render),
        "rows" => Act::Rows,
        "join" => Act::Join,
        "wire" => Act::Wire,
        "controls" => Act::Settings(crate::settings::Page::Keys),
        "key" => Act::Key,
        "unkey" => Act::Unkey,
        "motion" => Act::Open(crate::drawer::Tab::Motion),
        "enter prefab" => Act::Bond(crate::work::Bond::Open),
        "back" => Act::Back,
        "bare" => Act::Bond(crate::work::Bond::Bare),
        "push" => Act::Bond(crate::work::Bond::Push),
        "pull" => Act::Bond(crate::work::Bond::Pull),
        "usual" => Act::UsualLayout,
        "code" => Act::OpenCode,
        "keep" => Act::KeepView,
        "view" => Act::GoView(0),
        "save" => Act::Save,
        "copy" => Act::Copy,
        "paste" => Act::Paste,
        "export" => Act::Export(std::env::consts::OS),
        _ => return None,
    })
}

fn key(name: &str) -> Option<Typed> {
    Some(match name {
        "enter" => Typed::Enter,
        "escape" => Typed::Escape,
        "down" => Typed::Down,
        "up" => Typed::Up,
        "delete" => Typed::Delete,
        "backspace" => Typed::Backspace,
        "tab" => Typed::Tab,
        "home" => Typed::Home,
        "end" => Typed::End,
        "left" => Typed::Left,
        "right" => Typed::Right,
        "f1" => Typed::Function(1),
        "f3" => Typed::Function(3),
        "f2" => Typed::Function(2),
        "f5" => Typed::Function(5),
        "f9" => Typed::Function(9),
        "f12" => Typed::Function(12),
        _ => return None,
    })
}

impl Driver {
    fn frame(&mut self) -> Result<()> {
        let moment = Moment {
            pointer: self.pointer.clone(),
            held: self.held,
            down: self.down.clone(),
            look: std::mem::take(&mut self.look),
            stick: self.stick,
            size: self.size,
            scale: self.app.zoom(),
            now: self.begun.elapsed().as_secs_f64(),
        };
        self.pointer.typed.clear();
        self.pointer.scroll = 0.0;
        let start = Instant::now();
        if self.app.frame(moment) {
            self.app.paint(&mut self.gpu, self.size)?;
            self.note(start);
        }
        std::thread::sleep(PAUSE);
        Ok(())
    }

    fn note(&mut self, start: Instant) {
        let ended = self.begun.elapsed().as_secs_f32();
        self.times.push([start.elapsed().as_secs_f32() * 1000.0, ended]);
    }

    fn wait_open(&mut self) -> Result<()> {
        while self.app.is_opening() {
            self.frame()?;
        }
        Ok(())
    }

    fn frames(&mut self, count: u32) -> Result<()> {
        (0..count).try_for_each(|_| self.frame())
    }

    fn typed(&mut self, typed: Typed, modifiers: Modifiers) -> Result<()> {
        self.pointer.modifiers = modifiers;
        self.pointer.typed.push(Stroke { typed, modifiers });
        self.frame()?;
        self.pointer.modifiers = Modifiers::default();
        self.frame()
    }

    fn holds(&self, rule: &Value) -> bool {
        let state = self.app.describe();
        let found = state.pointer(text(rule, "at")).cloned().unwrap_or(Value::Null);
        let value = found.as_f64();
        rule.get("is").is_none_or(|wanted| *wanted == found)
            && rule
                .get("above")
                .and_then(Value::as_f64)
                .is_none_or(|low| value.is_some_and(|value| value > low))
            && rule
                .get("below")
                .and_then(Value::as_f64)
                .is_none_or(|high| value.is_some_and(|value| value < high))
            && rule
                .get("has")
                .and_then(Value::as_str)
                .is_none_or(|word| found.to_string().contains(word))
    }

    fn place(&mut self, value: Option<&Value>) -> Option<[f32; 2]> {
        if let Some(point) = numbers::<2>(value) {
            return Some(point);
        }
        let state = self.app.describe();
        if let Some(wanted) = value?.get("knot").and_then(Value::as_str) {
            let nodes = state.pointer("/easel/nodes")?.as_array()?;
            let node = nodes.iter().rfind(|node| text(node, "is") == wanted)?;
            for side in ["ins", "outs"] {
                if let Some(index) = value?.get(side).and_then(Value::as_u64) {
                    let [x, y] = numbers::<2>(node.get(side)?.get(index as usize))?;
                    let by = numbers::<2>(value?.get("by")).unwrap_or_default();
                    return Some([x + by[0], y + by[1]]);
                }
            }
            let [x, y] = numbers::<2>(node.get("at"))?;
            let by = numbers::<2>(value?.get("by")).unwrap_or_default();
            return Some([x + by[0], y + by[1]]);
        }
        if let Some(wanted) = value?.get("see").and_then(Value::as_str) {
            return self.find(wanted, value?).ok().map(|place| place.center());
        }
        let wanted = value?.get("node")?.as_str()?;
        let nodes = state.pointer("/graph/nodes")?.as_array()?;
        let node = nodes.iter().find(|node| text(node, "is") == wanted)?;
        let [x, y] = numbers::<2>(node.get("at"))?;
        let by = numbers::<2>(value?.get("by")).unwrap_or([20.0, 12.0]);
        let zoom = state.pointer("/graph/zoom")?.as_f64()? as f32;
        Some([x + by[0] * zoom, y + by[1] * zoom])
    }

    fn wait(&mut self, step: &Value) -> Result<()> {
        let limit = step.get("seconds").and_then(Value::as_f64).unwrap_or(10.0);
        let start = Instant::now();
        let rule = &step["wait"];
        while !self.holds(rule) {
            if start.elapsed().as_secs_f64() > limit {
                let mut state = self.app.describe();
                state["catalogue"] = Value::Null;
                return Err(failed(format!("waited {limit} s for {rule} in {state:.3000}")));
            }
            self.frame()?;
        }
        println!(
            "{:>7.2} s  {rule} after {:.2} s",
            self.begun.elapsed().as_secs_f32(),
            start.elapsed().as_secs_f32()
        );
        Ok(())
    }

    fn work(&mut self) -> Result<&mut Work> {
        self.app.work.as_mut().ok_or_else(|| failed("no project is open"))
    }

    fn code(&mut self, value: &Value) -> Result<()> {
        let code = self
            .app
            .code
            .as_mut()
            .ok_or_else(|| failed("no code project is open"))?;
        if let Some(arguments) = value.get("arguments").and_then(Value::as_str) {
            arguments.clone_into(&mut code.settings.arguments);
        }
        if let Some(follow) = value.get("follow").and_then(Value::as_bool) {
            code.settings.follow = follow;
        }
        if let Some(release) = value.get("release").and_then(Value::as_bool) {
            code.settings.release = release;
        }
        match text(value, "do") {
            "run" => code.order(Task::Run),
            "test" => code.order(Task::Test),
            "stop" => code.stop(),
            "pause" | "resume" | "step" => {
                let agent = code.agent.as_mut().ok_or_else(|| failed("no live connection"))?;
                match text(value, "do") {
                    "step" => agent.step(),
                    word => agent.pause(word == "pause"),
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn click(&mut self, step: &Value) -> Result<()> {
        self.pointer.at = self
            .place(step.get("click"))
            .ok_or_else(|| failed("click needs a point"))?;
        let right = step.get("right").and_then(Value::as_bool) == Some(true);
        self.pointer.modifiers = Modifiers {
            control: text(step, "with") == "control",
            shift: text(step, "with") == "shift",
            alt: text(step, "with") == "alt",
        };
        self.frames(2)?;
        self.pointer.right = right;
        self.pointer.down = !right;
        self.frames(2)?;
        self.pointer.right = false;
        self.pointer.down = false;
        self.frames(2)?;
        self.pointer.modifiers = Modifiers::default();
        Ok(())
    }

    fn drag(&mut self, step: &Value) -> Result<()> {
        let ends = step["drag"]
            .as_array()
            .ok_or_else(|| failed("drag needs two points"))?;
        let from = self
            .place(ends.first())
            .ok_or_else(|| failed("drag needs two points"))?;
        let to = self
            .place(ends.get(1))
            .ok_or_else(|| failed("drag needs two points"))?;
        let right = step.get("right").and_then(Value::as_bool) == Some(true);
        let middle = step.get("middle").and_then(Value::as_bool) == Some(true);
        self.pointer.at = from;
        self.pointer.modifiers = Modifiers {
            shift: text(step, "with") == "shift",
            control: text(step, "with") == "control",
            alt: text(step, "with") == "alt",
        };
        self.frames(2)?;
        (self.pointer.right, self.pointer.middle) = (right, middle);
        self.pointer.down = !right && !middle;
        self.frames(2)?;
        for part in 1..=10 {
            let part = part as f32 / 10.0;
            self.pointer.at = std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]) * part);
            self.frame()?;
        }
        if let Some(path) = step.get("shot").and_then(Value::as_str) {
            self.shoot(path)?;
        }
        if let Some(wanted) = step.get("cursor").and_then(Value::as_str) {
            let shown = thrust_ui::word_of(self.app.ui.cursor);
            if shown != wanted {
                return Err(failed(format!("the cursor is `{shown}`, not `{wanted}`")));
            }
        }
        self.pointer.middle = false;
        self.pointer.right = false;
        self.pointer.down = false;
        self.frames(2)?;
        self.pointer.modifiers = Modifiers::default();
        Ok(())
    }

    fn shoot(&mut self, path: &str) -> Result<()> {
        self.pointer.at[0] += 0.01;
        self.frame()?;
        let pixels = self.gpu.read(self.size);
        let file = std::fs::File::create(path).map_err(Error::wrap("drive", path))?;
        let mut encoder = png::Encoder::new(file, self.size[0], self.size[1]);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(Error::wrap("drive", path))?;
        writer
            .write_image_data(&pixels)
            .map_err(Error::wrap("drive", path))
    }

    fn times(&mut self) {
        let mut times = std::mem::take(&mut self.times);
        times.sort_by(|[one, _], [two, _]| one.total_cmp(two));
        if let Some(last) = times.len().checked_sub(1) {
            let at = |part: f32| times[(last as f32 * part) as usize][0];
            println!(
                "editor frames {}: median {:.2} ms, p99 {:.2} ms, worst {:.2} ms",
                times.len(),
                at(0.5),
                at(0.99),
                at(1.0)
            );
            let slow = times.iter().rev().take(6).filter(|[own, _]| *own > SLOW);
            let slow: Vec<_> = slow
                .map(|[own, at]| format!("{own:.0} ms at {at:.2} s"))
                .collect();
            if !slow.is_empty() {
                println!("  slow frames: {}", slow.join(", "));
            }
        }
    }

    fn step(&mut self, step: &Value) -> Result<()> {
        let family = std::env::consts::FAMILY;
        if step.get("on").is_some_and(|on| on != family) {
            return Ok(());
        }
        let now = self.begun.elapsed().as_secs_f64();
        let Some((name, value)) = step.as_object().and_then(|step| {
            step.iter().find(|(name, _)| {
                ![
                    "seconds", "right", "middle", "with", "nth", "after", "aside", "on", "begins", "cursor",
                ]
                .contains(&name.as_str())
            })
        }) else {
            return Ok(());
        };
        let word = value.as_str().unwrap_or_default();
        match name.as_str() {
            "new" => {
                let project = Project::create(
                    Path::new(text(value, "folder")),
                    text(value, "name"),
                    value.get("template").and_then(Value::as_str).unwrap_or("start"),
                );
                if value.get("foreign").is_none()
                    && let Ok(project) = &project
                {
                    self.app.home.trusted.push(project.root.clone());
                }
                self.app.open(project, now);
                self.wait_open()?;
            }
            "block" | "unblock" => {
                rights(Path::new(word), name == "block").map_err(Error::wrap("drive", word))?;
            }
            "freeze" => {
                self.work()?.say(json!({ "do": "hang" }));
            }
            "open" => {
                let start = Instant::now();
                self.app.open_folder(Path::new(word), now);
                self.note(start);
                self.wait_open()?;
            }
            "crash" => self.app.work = None,
            "code" => self.code(value)?,
            "wait" => self.wait(step)?,
            "expect" => {
                if !self.holds(value) {
                    let state = self.app.describe();
                    let found = state.pointer(text(value, "at"));
                    return Err(failed(format!("{value} does not hold: {found:?}")));
                }
                println!("{:>7.2} s  {value}", now);
            }
            "answer" => crate::dialogs::answer(word.into()),
            "export" => {
                let target = TARGETS.iter().find(|(system, _)| *system == word);
                let system = target.ok_or_else(|| failed(format!("no system {word}")))?.0;
                self.work()?.act(Act::Export(system));
            }
            "act" => {
                let act = named(word).ok_or_else(|| failed(format!("no act {word}")))?;
                self.work()?.act(act);
            }
            "add" => {
                let kinds = crate::making::kinds(false).chain(crate::making::kinds(true));
                let known = kinds.map(|(_, kind)| kind).find(|kind| *kind == word);
                let kind = known.ok_or_else(|| failed(format!("nothing is called {word}")))?;
                self.work()?.act(Act::Add(kind));
                self.frames(2)?;
            }
            "select" => {
                let id = value.as_u64().unwrap_or(0) as u32;
                self.work()?.select(id);
            }
            "file" => {
                let root = self.work()?.project.root.clone();
                let line = number(value, "line") as u32;
                self.work()?
                    .act(Act::OpenFile(root.join(text(value, "path")), line.max(1)));
            }
            "graph" => {
                let act = Act::Graph(text(value, "part").into(), text(value, "field").into());
                self.work()?.act(act);
            }
            "jump" => {
                let place = value.as_u64().unwrap_or(0) as usize;
                self.work()?.act(Act::Jump(place));
            }
            "rewind" => {
                let step = value.as_u64().unwrap_or(0) as u32;
                self.work()?.act(Act::Rewind(step));
            }
            "set" => {
                let (id, part, field) = (
                    value.get("id").and_then(Value::as_u64),
                    text(value, "part"),
                    text(value, "field"),
                );
                let new = value.get("value").cloned().unwrap_or(Value::Null);
                let work = self.work()?;
                let id = id.map_or(work.selection, |id| id as u32);
                if id == 0 {
                    work.set_world(part, field, new, "");
                } else {
                    work.set_field(id, part, field, new, "");
                }
            }
            "scene" => self.work()?.act(Act::OpenScene(word.to_owned())),
            "shader" => self.work()?.act(Act::MakeShader(word.to_owned(), "lava")),
            "rules" => self.work()?.act(Act::MakeText(Tongue::Rules, word.to_owned())),
            "check" => self.work()?.act(Act::MakeCheck(word.to_owned())),
            "mind" => self.work()?.act(Act::MakeText(Tongue::Minds, word.to_owned())),
            "script" => self.work()?.act(Act::MakeScript(
                word.to_owned(),
                "spawner",
                Tongue::ALL
                    .into_iter()
                    .find(|tongue| step.get("tongue") == Some(&tongue.end().into()))
                    .unwrap_or(Tongue::Rust),
            )),
            "look" => self.look = numbers::<2>(Some(value)).unwrap_or_default(),
            "stick" | "right_stick" => {
                let from = if name == "stick" { 0 } else { 2 };
                let pushed = numbers::<2>(Some(value)).unwrap_or_default();
                self.stick[from..from + 2].copy_from_slice(&pushed);
            }
            "fill" => self.fill(value.as_u64().unwrap_or(0) as u32)?,
            "press" => self.press(step)?,
            "scroll" => {
                self.pointer.scroll = value.as_f64().unwrap_or(0.0) as f32;
                self.frames(2)?;
            }
            "see" => self.find(word, step).map(|_| ())?,
            "miss" if self.find(word, step).is_ok() => {
                return Err(failed(format!("`{word}` is still on the screen")));
            }
            "miss" => {}
            "full" => self.app.full = value.as_bool() == Some(true),
            "words" => println!("{}", self.written()),
            "click" => self.click(step)?,
            "finger" => self.finger(step)?,
            "drag" => self.drag(step)?,
            "point" => {
                self.pointer.at = self.place(Some(value)).unwrap_or(self.pointer.at);
                self.frames(2)?;
            }
            "pane" => {
                let pane = PANES.iter().find(|(_, name)| *name == word);
                let pane = pane.ok_or_else(|| failed(format!("no pane {word}")))?.0;
                self.work()?.act(Act::Pane(pane));
            }
            "bring" => {
                self.pointer.at = numbers::<2>(step.get("to")).unwrap_or(self.pointer.at);
                let files = value.as_array().into_iter().flatten().filter_map(Value::as_str);
                self.app.drop_files(files.map(Into::into).collect());
            }
            "hold" => {
                self.held = value.as_u64().unwrap_or(0) as u32;
                self.down = crate::binding::keys_of(self.held);
                let named = value.as_array().into_iter().flatten().filter_map(Value::as_str);
                for name in named {
                    let known = thrust_play::KEYS.iter().chain(&thrust_play::PADS);
                    self.down.extend(known.filter(|known| **known == name));
                }
            }
            "type" => {
                for letter in word.chars() {
                    self.pointer.typed.push(Stroke {
                        typed: Typed::Text(letter),
                        modifiers: Modifiers::default(),
                    });
                }
                self.frames(2)?;
            }
            "key" => self.typed(
                key(word).ok_or_else(|| failed(format!("no key {word}")))?,
                Modifiers {
                    shift: text(step, "with") == "shift",
                    alt: text(step, "with") == "alt",
                    ..Modifiers::default()
                },
            )?,
            "shortcut" => {
                let modifiers = Modifiers {
                    control: text(step, "with") != "alt",
                    alt: text(step, "with") == "alt",
                    shift: text(step, "with") == "shift",
                };
                self.typed(Typed::Shortcut(word.chars().next().unwrap_or('k')), modifiers)?;
            }
            "time" => {
                let work = self.work()?;
                work.reel.time = value.as_f64().unwrap_or(0.0) as f32;
                self.frames(3)?;
            }
            "frames" => self.frames(value.as_u64().unwrap_or(1) as u32)?,
            "write" => {
                let path = PathBuf::from(text(value, "file"));
                let mut content = text(value, "text").to_owned();
                if let Some(from) = value.get("swap").and_then(Value::as_str) {
                    let old = std::fs::read_to_string(&path).map_err(Error::wrap("drive", path.display()))?;
                    if !old.contains(from) {
                        return Err(failed(format!("{} has no {from}", path.display())));
                    }
                    content = old.replace(from, &content);
                }
                match value.get("hex").and_then(Value::as_str) {
                    Some(hex) => write(&path, &bytes_of(hex))?,
                    None => write(&path, content.as_bytes())?,
                }
            }
            "shot" => self.shoot(word)?,
            "times" => self.times(),
            "say" => {
                let state = self.app.describe();
                println!("{word} {}", state.pointer(word).unwrap_or(&Value::Null));
            }
            other => return Err(failed(format!("unknown step {other}"))),
        }
        self.frame()
    }

    fn fill(&mut self, count: u32) -> Result<()> {
        let work = self.work()?;
        let ids: Vec<_> = (0..count).map(|_| work.document.fresh_id()).collect();
        let side = f64::from(count).sqrt().ceil() as u32;
        work.edit("", |state| {
            for (index, id) in ids.into_iter().enumerate() {
                let (x, z) = (index as u32 % side, index as u32 / side);
                let place = |value: u32| (f64::from(value) - f64::from(side) / 2.0) * 1.5;
                let parts = json!({
                    "Name": { "text": format!("Block {index}") },
                    "Place": { "position": [place(x), 0.5, place(z) - 20.0], "rotation": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0] },
                    "Look": { "shape": "Box", "color": [f64::from(x % 4) * 0.25, 0.5, f64::from(z % 4) * 0.25] },
                    "Spin": { "speed": 60.0 },
                });
                let parts = parts.as_object().cloned().unwrap_or_default();
                state.things.push(std::sync::Arc::new(crate::document::Thing { id, parent: 0, parts, link: None, order: Vec::new() }));
            }
        });
        Ok(())
    }
}

fn rights(path: &Path, is_blocked: bool) -> std::io::Result<()> {
    if cfg!(windows) {
        let change = if is_blocked {
            ["/deny", "*S-1-1-0:(WD,AD)"]
        } else {
            ["/remove:d", "*S-1-1-0"]
        };
        let done = std::process::Command::new("icacls")
            .arg(path.to_string_lossy().replace('/', "\\"))
            .args(change)
            .output()?;
        return if done.status.success() {
            Ok(())
        } else {
            Err(std::io::Error::other(
                String::from_utf8_lossy(&done.stderr).into_owned(),
            ))
        };
    }
    let mut rights = std::fs::metadata(path)?.permissions();
    rights.set_readonly(is_blocked);
    std::fs::set_permissions(path, rights)
}

pub fn run(script: &Path, size: [u32; 2], (font, mono): (&[u8], Option<&[u8]>)) -> Result<()> {
    let steps = read(script)?;
    let context = GlContext::offscreen(GlConfig {
        flavor: GlFlavor::Desktop,
        debug: false,
        vertical_sync: false,
    })?;
    let mut app = App::new(font, mono)?;
    app.ui.clipboard = thrust_ui::Clipboard::private();
    app.ui.draw.words = Some(Vec::new());
    let mut driver = Driver {
        app,
        gpu: Gpu::new(context)?,
        size,
        begun: Instant::now(),
        pointer: Pointer::default(),
        held: 0,
        down: Vec::new(),
        look: [0.0; 2],
        stick: [0.0; 4],
        times: Vec::new(),
    };
    let steps = steps
        .as_array()
        .ok_or_else(|| failed("the script is not a list"))?;
    let outcome = steps.iter().enumerate().try_for_each(|(index, step)| {
        driver
            .step(step)
            .map_err(|error| failed(format!("step {index}: {}", error.message)))
    });
    driver.gpu.settle();
    driver.app.finish();
    outcome
}

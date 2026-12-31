mod bounds;
pub mod flows;
mod heads;
pub mod lexer;
pub mod names;
mod near;
mod offers;
mod ops;
mod others;
pub mod print;
mod rows;
pub mod slots;
pub mod thrust;
pub mod tree;
mod value;

pub use mlua::{Lua, Result as Done, Table, Value};
pub use offers::{Handed, Offer, Said, offer};
pub use rows::{Rows, give, pull, push, take, width};

use crate::blocks::{COPIED, CopyPart, Flow, MADE, Me, Memory, indexed, twin};
use crate::{Name, Radio, Touches};
use heads::{Heads, Row};
use mlua::{Function, IntoLua, IntoLuaMulti, LuaOptions, MultiValue, StdLib};
use ops::{Desk, Roads};
use rows::Bridge;
use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use thrust_core::{Error, EventLog, Result};
use thrust_ecs::{Component, Entity, Resource, World};
use thrust_reflect::{Reflect, Registry};
use value::Given;

const PRELUDE: &str = include_str!("lua/prelude.lua");
const KIT: &str = include_str!("lua/kit.lua");
const RECORDS: &str = include_str!("lua/records.lua");
pub const BROKEN: &str = "check.broken";
const LOOK: Duration = Duration::from_millis(250);
const PIECES: u32 = 500;
const RUNNING: u32 = 1;

pub struct File {
    pub name: &'static str,
    pub show: &'static str,
    pub path: &'static str,
    pub text: &'static str,
    pub shape: &'static str,
}

pub struct Kit {
    pub files: &'static [File],
    pub types: fn(&mut Registry),
    pub copies: &'static [CopyPart],
    pub live: bool,
}

pub trait Script: Component + Reflect + Default + Rows {
    type Shared: Resource + Default + Rows;
    const FILE: usize;
    const NAME: &'static str;
    fn memory(&mut self) -> &mut Memory;

    fn file() -> usize {
        Self::FILE
    }

    fn name() -> &'static str {
        Self::NAME
    }
}

struct Machine {
    lua: Lua,
    tools: Table,
    pieces: Arc<AtomicU32>,
    broken: Vec<Option<String>>,
    heads: Vec<Heads>,
}

struct Engine {
    kit: &'static Kit,
    machine: Machine,
    registry: Registry,
    roads: Roads,
    cache: RefCell<crate::minds::Cache>,
    stamps: Vec<Option<SystemTime>>,
    looked: Instant,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

fn plain(error: &mlua::Error) -> String {
    let text = match error {
        mlua::Error::CallbackError { cause, .. } => return plain(cause),
        mlua::Error::SyntaxError { message, .. } => message.clone(),
        mlua::Error::RuntimeError(text) => text.clone(),
        mlua::Error::MemoryError(_) => return bounds::too_much(),
        error => error.to_string(),
    };
    text.lines().next().unwrap_or_default().to_owned()
}

fn is_thrust(file: &File) -> bool {
    thrust::is_thrust(std::path::Path::new(file.show))
}

fn placed(file: &File, text: String) -> String {
    if is_thrust(file) {
        thrust::friendly(file.show, &text)
    } else if text.contains(".lua:") || text.starts_with(file.show) {
        text
    } else {
        format!("{}:1: {text}", file.show)
    }
}

impl Machine {
    fn open(files: &[File], texts: &[String], live: bool) -> Done<Self> {
        let parts = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8;
        let lua = Lua::new_with(parts, LuaOptions::default())?;
        let whole = |text: &str| match live {
            true => text.replace("--watch ", ""),
            false => text.to_owned(),
        };
        let tools: Table = lua.load(whole(PRELUDE)).set_name("=thrust").call(())?;
        lua.load(whole(KIT)).set_name("=thrust").call::<()>(&tools)?;
        lua.load(RECORDS).set_name("=thrust").call::<()>(&tools)?;
        let pieces = bounds::watch(&lua, PIECES)?;
        let (mut broken, mut woven) = (Vec::new(), Vec::new());
        for (file, text) in files.iter().zip(texts) {
            let place: Table = tools
                .get::<Function>("place")?
                .call((file.name, thrust::key(file.name)))?;
            let told = if is_thrust(file) {
                let speak = if live {
                    thrust::speak_watched
                } else {
                    thrust::speak
                };
                speak(text).map(|own| own.lua)
            } else {
                Ok(text.clone())
            };
            let own = match told.and_then(|text| flows::weave(&text)) {
                Ok(own) => own,
                Err(wrong) => {
                    broken.push(Some(format!("{}:{}: {}", file.show, wrong.line, wrong.text)));
                    woven.push(flows::Woven::default());
                    continue;
                }
            };
            let chunk = lua.load(own.text.as_str()).set_name(format!("={}", file.show));
            woven.push(own.clone());
            broken.push(match chunk.set_environment(place).into_function() {
                Ok(run) => {
                    tools.get::<Function>("add")?.call::<()>((file.name, run))?;
                    None
                }
                Err(error) => Some(placed(file, plain(&error))),
            });
        }
        let mut machine = Self {
            lua,
            tools,
            pieces,
            broken,
            heads: Vec::new(),
        };
        for (place, file) in files.iter().enumerate() {
            if machine.broken[place].is_none() {
                machine.pieces.store(0, Ordering::Relaxed);
                let done = machine.tools.get::<Function>("bring")?.call::<Value>(file.name);
                let error = done.err().map(|error| placed(file, plain(&error)));
                if error.is_some() {
                    return Ok(Self {
                        broken: (0..files.len())
                            .map(|index| error.clone().filter(|_| index == place))
                            .collect(),
                        ..machine
                    });
                }
            }
        }
        for ((file, woven), broken) in files.iter().zip(woven).zip(&machine.broken) {
            machine.heads.push(if broken.is_some() {
                Heads::default()
            } else {
                let own = machine.tools.get::<Function>("file")?.call(file.name)?;
                Heads::of(&own, woven)?
            });
        }
        Ok(machine)
    }

    fn whole(&self) -> bool {
        self.broken.iter().all(Option::is_none)
    }

    fn fits(&self, files: &[File]) -> bool {
        let shape = |file: &File| -> Done<String> { self.tools.get::<Function>("shape")?.call(file.name) };
        let same = |file: &File| shape(file).is_ok_and(|shape| shape == file.shape);
        self.whole() && files.iter().all(same)
    }
}

fn stamps(kit: &Kit) -> Vec<Option<SystemTime>> {
    let stamp = |file: &File| std::fs::metadata(file.path).and_then(|data| data.modified());
    kit.files.iter().map(|file| stamp(file).ok()).collect()
}

fn outside(kit: &Kit) -> Option<Vec<String>> {
    let texts = kit.files.iter().map(|file| {
        if file.path.is_empty() {
            return Some(file.text.to_owned());
        }
        let text = std::fs::read_to_string(file.path).ok()?;
        Some(text.trim_start_matches('\u{feff}').to_owned())
    });
    texts.collect()
}

fn inside(kit: &Kit) -> Vec<String> {
    let bare = |file: &File| file.text.trim_start_matches('\u{feff}').to_owned();
    kit.files.iter().map(bare).collect()
}

impl Engine {
    fn start(kit: &'static Kit) -> Done<Self> {
        let stamps = if kit.live { stamps(kit) } else { Vec::new() };
        let texts = if kit.live { outside(kit) } else { None };
        let fresh = texts.and_then(|texts| Machine::open(kit.files, &texts, true).ok());
        let machine = match fresh.filter(|machine| machine.fits(kit.files)) {
            Some(machine) => machine,
            None => Machine::open(kit.files, &inside(kit), kit.live)?,
        };
        let mut registry = Registry::default();
        (kit.types)(&mut registry);
        Ok(Self {
            kit,
            machine,
            registry,
            roads: Roads::default(),
            cache: RefCell::default(),
            stamps,
            looked: Instant::now(),
        })
    }

    fn look(&mut self) {
        if !self.kit.live || self.looked.elapsed() < LOOK {
            return;
        }
        self.looked = Instant::now();
        let now = stamps(self.kit);
        if now == self.stamps {
            return;
        }
        self.stamps = now;
        let fresh = outside(self.kit).and_then(|texts| Machine::open(self.kit.files, &texts, true).ok());
        if let Some(machine) = fresh.filter(|machine| machine.fits(self.kit.files)) {
            self.machine = machine;
        }
    }
}

struct Hooks {
    start: Option<Function>,
    copied: Option<Function>,
    update: Option<Function>,
    message: Option<Function>,
    touch: Option<Function>,
    click: Option<Function>,
}

impl Hooks {
    fn of(own: &Table) -> Done<Self> {
        Ok(Self {
            start: own.raw_get("start")?,
            copied: own.raw_get("copied")?,
            update: own.raw_get("update")?,
            message: own.raw_get("message")?,
            touch: own.raw_get("touch")?,
            click: own.raw_get("click")?,
        })
    }
}

fn call(work: Option<&Function>, given: impl IntoLuaMulti) -> Done<()> {
    work.map_or(Ok(()), |work| work.call(given))
}

fn told(lua: &Lua, name: &str, answer: std::result::Result<Value, String>) -> Done<(Value, Value)> {
    match answer {
        Ok(value) => Ok((Value::Nil, value)),
        Err(text) => Ok((format!("{name}: {text}").into_lua(lua)?, Value::Nil)),
    }
}

fn touched(world: &World, own: Entity) -> Vec<(String, f32)> {
    let Some(touches) = world.resource::<Touches>() else {
        return Vec::new();
    };
    let others = touches
        .list
        .iter()
        .filter_map(|touch| Some((touch.other(own)?, touch.speed)));
    let named = |other| world.get::<Name>(other).map(|name| name.text.clone());
    others
        .map(|(other, speed)| (named(other).unwrap_or_default(), speed))
        .collect()
}

fn work<T: Script>(engine: &Engine, world: &mut World, mine: &[Entity]) -> Done<Option<String>> {
    let Machine {
        lua,
        tools,
        pieces,
        heads,
        ..
    } = &engine.machine;
    pieces.store(0, Ordering::Relaxed);
    let file = &engine.kit.files[T::file()];
    let kept: Table = tools.get::<Function>("file")?.call(file.name)?;
    let (Some(own), Some(row)) = (
        kept.raw_get::<Option<Table>>("own")?,
        kept.raw_get::<Option<Table>>("row")?,
    ) else {
        return Ok(None);
    };
    let hooks = Hooks::of(&own)?;
    let bridge = RefCell::new(Bridge::of::<T>(tools, file.name)?);
    let heads = &heads[T::file()];
    let code = if heads.len() == 0 { RUNNING } else { heads.mark };
    let shared: Table = tools.get("shared")?;
    let mut all = world
        .resource_mut::<T::Shared>()
        .map(|mut all| std::mem::take(&mut *all))
        .unwrap_or_default();
    if let Err(error) = all.give(lua, &shared) {
        world.insert_resource(all);
        return Err(error);
    }
    let heard = world.resource::<Radio>().map(|radio| radio.heard.clone());
    let heard = heard.unwrap_or_default();
    let desk = Desk {
        roads: &engine.roads,
        cache: &engine.cache,
        registry: &engine.registry,
        own: T::name(),
    };
    let mut wrong = None;
    let me = Me::new(world, mine[0], engine.kit.copies, [false; 2]);
    let (time, delta, flat) = (me.time, me.delta, me.flat);
    let me = RefCell::new(me);
    let result = lua.scope(|scope| {
        let ask = scope.create_function(|lua, (name, given): (mlua::LuaString, MultiValue)| {
            let name = name.to_str()?;
            let mut me = me.borrow_mut();
            let given = others::settled(lua, &me, &name, given)?;
            let answer = desk.answer(lua, &mut me, &name, &Given::new(given));
            told(lua, &name, answer)
        })?;
        let get = scope.create_function(|lua, path: mlua::LuaString| {
            told(lua, "get", desk.get(lua, &me.borrow(), &path.to_str()?))
        })?;
        let set = scope.create_function(|lua, (path, value): (mlua::LuaString, Value)| {
            let done = desk.set(&mut me.borrow_mut(), &path.to_str()?, &value);
            told(lua, "set", done.map(|()| Value::Nil))
        })?;
        let other = scope.create_function(|lua, (id, name, given): (i64, mlua::LuaString, MultiValue)| {
            let (name, mut me) = (name.to_str()?, me.borrow_mut());
            let given = Given::new(others::settled(lua, &me, &name, given)?);
            if others::of_id(id) == Some(me.own) && !matches!(&*name, "=own" | "=put") {
                return Ok((Value::Nil, Value::Nil, true));
            }
            if others::of_id(id) == Some(me.own)
                && let Some(field) = desk.own_field(&given)
            {
                return Ok((Value::Nil, field.into_lua(lua)?, true));
            }
            let answer = desk.other(lua, &mut me, (id, &name), &given);
            let (bad, found) = match answer {
                Ok(found) => (Value::Nil, found),
                Err(text) => (text.into_lua(lua)?, Value::Nil),
            };
            Ok((bad, found, false))
        })?;
        let see = scope
            .create_function(|_, (id, what): (i64, u8)| Ok(near::see(&mut me.borrow_mut(), id, what)))?;
        let lay = scope.create_function(|_, (id, what, value): (i64, u8, Value)| {
            Ok(near::lay(&mut me.borrow_mut(), id, what, &value))
        })?;
        let quick = scope.create_function(|_, (word, first, second): (u8, Value, Value)| {
            Ok(near::quick(&mut me.borrow_mut(), word, &first, &second))
        })?;
        let seek = scope
            .create_function(|_, name: mlua::LuaString| Ok(near::seek(&me.borrow(), &name.to_str()?)))?;
        tools
            .get::<Function>("near")?
            .call::<()>((&see, &lay, seek, &get, &set, quick))?;
        tools.get::<Function>("hands")?.call::<()>((other, &row))?;
        tools.get::<Function>("bind")?.call::<()>((
            ask,
            get,
            set,
            value::number(time),
            value::number(delta),
            flat,
        ))?;
        for &entity in mine {
            let mut now = me.borrow_mut();
            let Some(mut part) = now.world.get_mut::<T>(entity) else {
                continue;
            };
            let memory = part.memory();
            let copied = memory.fresh == COPIED;
            let made = memory.code == 0 || memory.fresh == MADE;
            let anew = memory.code != code || memory.flows.len() != heads.len();
            let begins = (made || (anew && memory.code != RUNNING)) && !copied;
            (memory.code, memory.fresh) = (code, 0);
            let mut flows = std::mem::take(&mut memory.flows);
            if anew || copied {
                flows = vec![Flow::default(); heads.len()];
            }
            now.turn_to(entity, [begins, copied]);
            let clicked = hooks.click.is_some() && now.clicked();
            let touches = if hooks.touch.is_some() {
                touched(now.world, entity)
            } else {
                Vec::new()
            };
            let told: Vec<String> = match now.world.resource::<Radio>() {
                Some(radio) if hooks.message.is_some() => radio.told(entity).map(str::to_owned).collect(),
                _ => Vec::new(),
            };
            let delta = value::number(now.delta);
            drop(now);
            pieces.store(0, Ordering::Relaxed);
            let give = || match me.borrow().world.get::<T>(entity) {
                Some(part) => bridge.borrow_mut().give(part, lua, &row),
                None => Ok(()),
            };
            let line = Row::new(&row, &give);
            let step = || -> Done<()> {
                let hook = |work: &Option<Function>| match work {
                    Some(work) => work.call::<()>(line.on()?),
                    None => Ok(()),
                };
                if copied {
                    hook(&hooks.copied)?;
                } else if made {
                    hook(&hooks.start)?;
                }
                if hooks.message.is_some() {
                    for message in heard.iter().chain(&told) {
                        call(hooks.message.as_ref(), (line.on()?, message.as_str()))?;
                    }
                }
                for (other, speed) in &touches {
                    call(
                        hooks.touch.as_ref(),
                        (line.on()?, other.as_str(), value::number(*speed)),
                    )?;
                }
                if clicked {
                    hook(&hooks.click)?;
                }
                heads.run(&mut flows, &me, &line)?;
                if hooks.update.is_some() {
                    call(hooks.update.as_ref(), (line.on()?, delta.clone()))?;
                }
                let deed = {
                    let now = me.borrow();
                    let mind = now.world.get::<crate::Mind>(entity);
                    let mind = mind.filter(|mind| !mind.doing.is_empty());
                    mind.map(|mind| (mind.doing.clone(), mind.given.clone()))
                };
                let Some((doing, given)) = deed else {
                    return Ok(());
                };
                let Some(deed) = own.raw_get::<Option<Function>>(doing.as_str())? else {
                    return Ok(());
                };
                let mut all = MultiValue::new();
                all.push_back(Value::Table(line.on()?.clone()));
                if !is_thrust(file) {
                    all.push_back(delta);
                }
                for word in given {
                    all.push_back(word.into_lua(lua)?);
                }
                if let Value::Boolean(good) = deed.call(all)? {
                    me.borrow_mut().end_deed(good);
                }
                Ok(())
            };
            let done = step();
            let mut now = me.borrow_mut();
            let twins = std::mem::take(&mut now.twins);
            let mut kept = Ok(());
            let mut copies = Vec::new();
            if let Some(mut part) = now.world.get_mut::<T>(entity) {
                if line.is_given() {
                    kept = bridge.borrow().take(&mut *part, &row);
                }
                part.memory().flows = flows;
                for copy in twins {
                    let mut fresh = twin(&*part).map_err(mlua::Error::external)?;
                    (fresh.memory().fresh, fresh.memory().flows) = (COPIED, Vec::new());
                    copies.push((copy, fresh));
                }
            }
            for (copy, fresh) in copies {
                let added = now.world.insert(copy, (fresh,));
                added.map_err(mlua::Error::external)?;
            }
            if let Err(error) = done.and(kept) {
                wrong.get_or_insert_with(|| placed(file, plain(&error)));
            }
            if now.gone {
                now.world.despawn(entity);
            }
        }
        Ok(())
    });
    drop(me);
    let taken = all.take(&shared);
    world.insert_resource(all);
    if let Err(error) = result.and(taken) {
        wrong.get_or_insert_with(|| placed(file, plain(&error)));
    }
    Ok(wrong)
}

pub fn copy<T: Script>(world: &mut World, from: Entity, to: Entity) -> Result<()> {
    match world.get::<T>(from).map(twin).transpose()? {
        Some(mut part) => {
            (part.memory().fresh, part.memory().flows) = (COPIED, Vec::new());
            world.insert(to, (part,))
        }
        None => Ok(()),
    }
}

pub fn run<T: Script>(world: &mut World, kit: &'static Kit) -> Result<()> {
    let mut query = world.query::<(Entity, &T), ()>()?;
    let mine: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
    if mine.is_empty() {
        return Ok(());
    }
    let failed = |error: mlua::Error| Error::new("script.error", plain(&error));
    let mut engine = ENGINE.lock().unwrap_or_else(PoisonError::into_inner);
    if engine
        .as_ref()
        .is_none_or(|engine| !std::ptr::eq(engine.kit, kit))
    {
        *engine = Some(Engine::start(kit).map_err(failed)?);
    }
    let Some(engine) = engine.as_mut() else {
        return Ok(());
    };
    engine.look();
    let text = match &engine.machine.broken[T::file()] {
        Some(text) => Some(text.clone()),
        None => indexed(world, |world| work::<T>(engine, world, &mine)).map_err(failed)?,
    };
    match text {
        Some(text) if kit.live => Err(Error::new("script.error", text)),
        Some(text) => {
            if let Some(mut log) = world.resource_mut::<EventLog>() {
                log.push("script.error", text);
            }
            Ok(())
        }
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;

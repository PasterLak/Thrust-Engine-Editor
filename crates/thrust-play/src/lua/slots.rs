use super::{
    CopyPart, Done, Kit, Lua, Rows, Script, Table, Value as Held, copy, give, pull, push, run, take, width,
};
use crate::blocks::{self, Flow, Me, Memory, Program};
use std::sync::{Arc, PoisonError, RwLock};
use thrust_core::math::{Vec2, Vec3};
use thrust_core::{Error, Result};
use thrust_ecs::{Commands, Component, Resource, ScheduleBuilder, SystemId, World};
use thrust_reflect::{ComponentType, Reflect, Registry, Value, object, patch_fields};
use thrust_reload::Project;

mod cells;
pub use cells::Cells;
use cells::trade;

pub const MOST: usize = 64;
const MEMORY: &str = "memory";

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Flag(bool),
    Number(f32),
    Text(String),
    Flat(Vec2),
    Space(Vec3),
    List(Vec<String>),
}

pub type Fields = Vec<(&'static str, Cell)>;

pub trait Play: Send + Sync {
    fn code(&self) -> u32;
    fn flows(&self) -> usize;
    fn step(&self, cells: Cells, me: &mut Me, flows: &mut [Flow]);
}

#[derive(Clone)]
pub enum Work {
    Lua(usize),
    Blocks(Arc<dyn Play>),
}

pub struct SlotPart {
    pub name: &'static str,
    pub work: Work,
    pub fields: Fields,
}

pub struct Outline {
    pub parts: Vec<SlotPart>,
    pub shared: Fields,
    pub kit: &'static Kit,
}

static OUTLINE: RwLock<Option<Arc<Outline>>> = RwLock::new(None);

pub const PROJECT: Project = Project {
    types,
    systems,
    start,
};

pub fn wear(outline: Outline) {
    *OUTLINE.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(outline));
}

fn outline() -> Option<Arc<Outline>> {
    OUTLINE.read().unwrap_or_else(PoisonError::into_inner).clone()
}

macro_rules! inside {
    ($cell:expr, $value:ident => $work:expr) => {
        match $cell {
            Cell::Flag($value) => $work,
            Cell::Number($value) => $work,
            Cell::Text($value) => $work,
            Cell::Flat($value) => $work,
            Cell::Space($value) => $work,
            Cell::List($value) => $work,
        }
    };
}

fn kind_of<T: Reflect>(_: &T) -> String {
    T::kind()
}

fn renew<T: Reflect>(value: &mut T, old: &Value) {
    if let Ok(new) = T::adapt(Some(old)) {
        *value = new;
    }
}

fn read<T: Reflect>(value: &mut T, input: &mut &[u8]) -> Result<()> {
    *value = T::decode(input)?;
    Ok(())
}

fn kinds(fields: &Fields) -> Vec<String> {
    let kind = |(name, start): &(&str, Cell)| format!("{name}: {}", inside!(start, value => kind_of(value)));
    fields.iter().map(kind).collect()
}

fn started(fields: &Fields) -> Vec<Cell> {
    fields.iter().map(|(_, start)| start.clone()).collect()
}

fn shown(fields: &Fields, cells: &[Cell], memory: Option<&Memory>) -> Value {
    let mut all = object();
    for ((name, _), cell) in fields.iter().zip(cells) {
        all.insert((*name).to_owned(), inside!(cell, value => value.show()));
    }
    if let Some(memory) = memory {
        all.insert(MEMORY.to_owned(), memory.show());
    }
    Value::Object(all)
}

fn adapted(fields: &Fields, old: Option<&Value>) -> Vec<Cell> {
    let mut cells = started(fields);
    for ((name, _), cell) in fields.iter().zip(&mut cells) {
        if let Some(old) = old.and_then(|old| old.get(*name)) {
            inside!(cell, value => renew(value, old));
        }
    }
    cells
}

fn patched(
    fields: &Fields,
    cells: &[Cell],
    change: &Value,
    memory: Option<&mut Memory>,
) -> Result<Vec<Cell>> {
    let mut known: Vec<_> = fields.iter().map(|(name, _)| *name).collect();
    known.extend(memory.is_some().then_some(MEMORY));
    let mut next = cells.to_vec();
    let mut kept = memory.as_deref().cloned();
    patch_fields(change, &known, |name, change| {
        if let Some(place) = fields.iter().position(|(own, _)| *own == name) {
            return match next.get_mut(place) {
                Some(cell) => inside!(cell, value => value.patch(change)),
                None => Ok(()),
            };
        }
        kept.as_mut().map_or(Ok(()), |memory| memory.patch(change))
    })?;
    if let (Some(memory), Some(kept)) = (memory, kept) {
        *memory = kept;
    }
    Ok(next)
}

fn decoded(fields: &Fields, input: &mut &[u8]) -> Result<Vec<Cell>> {
    let mut cells = started(fields);
    for cell in &mut cells {
        inside!(cell, value => read(value, input))?;
    }
    Ok(cells)
}

fn handed(fields: &Fields, cells: &[Cell], lua: &Lua, row: &Table) -> Done<()> {
    for ((name, _), cell) in fields.iter().zip(cells) {
        inside!(cell, value => give(lua, row, name, value))?;
    }
    Ok(())
}

fn returned(fields: &Fields, cells: &mut [Cell], row: &Table) -> Done<()> {
    for ((name, _), cell) in fields.iter().zip(cells) {
        inside!(cell, value => take(row, name, value))?;
    }
    Ok(())
}

fn widths(fields: &Fields) -> Vec<(&'static str, usize)> {
    let one = |(name, start): &(&'static str, Cell)| (*name, inside!(start, value => width(value)));
    fields.iter().map(one).collect()
}

fn pushed(cells: &[Cell], lua: &Lua, out: &mut Vec<Held>) -> Done<()> {
    let mut cells = cells.iter();
    cells.try_for_each(|cell| inside!(cell, value => push(lua, value, out)))
}

fn pulled(cells: &mut [Cell], values: &mut std::vec::IntoIter<Held>) -> Option<()> {
    let mut cells = cells.iter_mut();
    cells.try_for_each(|cell| inside!(cell, value => pull(value, values)))
}

pub struct Slot<const N: usize> {
    cells: Vec<Cell>,
    memory: Memory,
}

fn with_part<const N: usize, R>(work: impl FnOnce(&Fields) -> R) -> R {
    let outline = outline();
    let part = outline.as_ref().and_then(|outline| outline.parts.get(N));
    let none = Vec::new();
    work(part.map_or(&none, |part| &part.fields))
}

fn work_of(place: usize) -> Option<Work> {
    Some(outline()?.parts.get(place)?.work.clone())
}

fn play_of(place: usize) -> Option<Arc<dyn Play>> {
    match work_of(place) {
        Some(Work::Blocks(play)) => Some(play),
        _ => None,
    }
}

impl<const N: usize> Component for Slot<N> {}

impl<const N: usize> Default for Slot<N> {
    fn default() -> Self {
        Self {
            cells: with_part::<N, _>(started),
            memory: Memory::default(),
        }
    }
}

impl<const N: usize> Reflect for Slot<N> {
    fn kind() -> String {
        let mut all = with_part::<N, _>(kinds);
        all.push(format!("{MEMORY}: {}", Memory::kind()));
        format!("{{{}}}", all.join(", "))
    }

    fn show(&self) -> Value {
        with_part::<N, _>(|fields| shown(fields, &self.cells, Some(&self.memory)))
    }

    fn pick(&self, path: &[&str]) -> Option<Value> {
        let Some((first, rest)) = path.split_first() else {
            return Some(self.show());
        };
        if *first == MEMORY {
            return self.memory.pick(rest);
        }
        let place = with_part::<N, _>(|fields| fields.iter().position(|(name, _)| name == first))?;
        inside!(self.cells.get(place)?, value => value.pick(rest))
    }

    fn parse(value: &Value) -> Result<Self> {
        let mut next = Self::default();
        next.patch(value)?;
        Ok(next)
    }

    fn encode(&self, out: &mut Vec<u8>) {
        for cell in &self.cells {
            inside!(cell, value => value.encode(out));
        }
        self.memory.encode(out);
    }

    fn decode(input: &mut &[u8]) -> Result<Self> {
        Ok(Self {
            cells: with_part::<N, _>(|fields| decoded(fields, input))?,
            memory: Memory::decode(input)?,
        })
    }

    fn adapt(old: Option<&Value>) -> Result<Self> {
        let mut memory = Memory::default();
        if let Some(old) = old.and_then(|old| old.get(MEMORY)) {
            renew(&mut memory, old);
        }
        Ok(Self {
            cells: with_part::<N, _>(|fields| adapted(fields, old)),
            memory,
        })
    }

    fn patch(&mut self, value: &Value) -> Result<()> {
        self.cells = with_part::<N, _>(|fields| patched(fields, &self.cells, value, Some(&mut self.memory)))?;
        Ok(())
    }
}

impl<const N: usize> Rows for Slot<N> {
    fn give(&self, lua: &Lua, row: &Table) -> Done<()> {
        with_part::<N, _>(|fields| handed(fields, &self.cells, lua, row))
    }

    fn take(&mut self, row: &Table) -> Done<()> {
        with_part::<N, _>(|fields| returned(fields, &mut self.cells, row))
    }

    fn widths() -> Vec<(&'static str, usize)> {
        with_part::<N, _>(widths)
    }

    fn push(&self, lua: &Lua, out: &mut Vec<Held>) -> Done<()> {
        pushed(&self.cells, lua, out)
    }

    fn pull(&mut self, values: &mut std::vec::IntoIter<Held>) -> Option<()> {
        pulled(&mut self.cells, values)
    }
}

impl<const N: usize> Script for Slot<N> {
    type Shared = Everyone;
    const FILE: usize = 0;
    const NAME: &'static str = "";

    fn file() -> usize {
        match work_of(N) {
            Some(Work::Lua(file)) => file,
            _ => 0,
        }
    }

    fn name() -> &'static str {
        outline()
            .and_then(|all| Some(all.parts.get(N)?.name))
            .unwrap_or_default()
    }

    fn memory(&mut self) -> &mut Memory {
        &mut self.memory
    }
}

impl<const N: usize> Program for Slot<N> {
    type Shared = Everyone;
    const CODE: u32 = 0;
    const FLOWS: usize = 0;

    fn code() -> u32 {
        play_of(N).map_or(0, |play| play.code())
    }

    fn flows() -> usize {
        play_of(N).map_or(0, |play| play.flows())
    }

    fn memory(&mut self) -> &mut Memory {
        &mut self.memory
    }

    fn step(&mut self, all: &mut Everyone, me: &mut Me, flows: &mut [Flow]) {
        if let Some(play) = play_of(N) {
            let cells = Cells {
                own: &mut self.cells,
                all: &mut all.cells,
                trade: trade::<N>,
            };
            play.step(cells, me, flows);
        }
    }
}

pub struct Everyone {
    cells: Vec<Cell>,
}

fn with_shared<R>(work: impl FnOnce(&Fields) -> R) -> R {
    let (outline, none) = (outline(), Vec::new());
    work(outline.as_ref().map_or(&none, |outline| &outline.shared))
}

impl Resource for Everyone {}

impl Default for Everyone {
    fn default() -> Self {
        Self {
            cells: with_shared(started),
        }
    }
}

impl Reflect for Everyone {
    fn kind() -> String {
        format!("{{{}}}", with_shared(kinds).join(", "))
    }

    fn show(&self) -> Value {
        with_shared(|fields| shown(fields, &self.cells, None))
    }

    fn parse(value: &Value) -> Result<Self> {
        let mut next = Self::default();
        next.patch(value)?;
        Ok(next)
    }

    fn encode(&self, out: &mut Vec<u8>) {
        for cell in &self.cells {
            inside!(cell, value => value.encode(out));
        }
    }

    fn decode(input: &mut &[u8]) -> Result<Self> {
        let cells = with_shared(|fields| decoded(fields, input))?;
        Ok(Self { cells })
    }

    fn adapt(old: Option<&Value>) -> Result<Self> {
        let cells = with_shared(|fields| adapted(fields, old));
        Ok(Self { cells })
    }

    fn patch(&mut self, value: &Value) -> Result<()> {
        self.cells = with_shared(|fields| patched(fields, &self.cells, value, None))?;
        Ok(())
    }
}

impl Rows for Everyone {
    fn give(&self, lua: &Lua, row: &Table) -> Done<()> {
        with_shared(|fields| handed(fields, &self.cells, lua, row))
    }

    fn take(&mut self, row: &Table) -> Done<()> {
        with_shared(|fields| returned(fields, &mut self.cells, row))
    }

    fn widths() -> Vec<(&'static str, usize)> {
        with_shared(widths)
    }

    fn push(&self, lua: &Lua, out: &mut Vec<Held>) -> Done<()> {
        pushed(&self.cells, lua, out)
    }

    fn pull(&mut self, values: &mut std::vec::IntoIter<Held>) -> Option<()> {
        pulled(&mut self.cells, values)
    }
}

fn run_slot<const N: usize>(mut commands: Commands) {
    if let Some(outline) = outline() {
        commands.run(move |world| match outline.parts.get(N).map(|part| &part.work) {
            Some(Work::Blocks(_)) => blocks::run::<Slot<N>>(world, outline.kit.copies),
            _ => run::<Slot<N>>(world, outline.kit),
        });
    }
}

fn register<const N: usize>(registry: &mut Registry) {
    registry.component::<Slot<N>>();
}

fn schedule<const N: usize>(builder: &mut ScheduleBuilder) -> SystemId {
    builder.add(run_slot::<N>)
}

macro_rules! each {
    ($work:ident: $($start:literal)+) => {
        [$(
            $work::<$start>, $work::<{ $start + 1 }>, $work::<{ $start + 2 }>, $work::<{ $start + 3 }>,
            $work::<{ $start + 4 }>, $work::<{ $start + 5 }>, $work::<{ $start + 6 }>, $work::<{ $start + 7 }>,
        )+]
    };
}

fn copy_slot<const N: usize>(
    world: &mut World,
    from: thrust_ecs::Entity,
    to: thrust_ecs::Entity,
) -> Result<()> {
    match work_of(N) {
        Some(Work::Blocks(_)) => blocks::copy_program::<Slot<N>>(world, from, to),
        _ => copy::<Slot<N>>(world, from, to),
    }
}

static COPIES: [CopyPart; MOST] = each!(copy_slot: 0 8 16 24 32 40 48 56);

pub fn copies(count: usize) -> &'static [CopyPart] {
    &COPIES[..count.min(MOST)]
}

pub fn types(registry: &mut Registry) {
    let all: [fn(&mut Registry); MOST] = each!(register: 0 8 16 24 32 40 48 56);
    crate::seek::learn(types);
    crate::engine_types(registry);
    registry.resource::<Everyone>();
    let count = outline().map_or(0, |outline| outline.parts.len());
    all.iter().take(count).for_each(|add| add(registry));
}

fn systems(builder: &mut ScheduleBuilder) {
    let all: [fn(&mut ScheduleBuilder) -> SystemId; MOST] = each!(schedule: 0 8 16 24 32 40 48 56);
    let count = outline().map_or(0, |outline| outline.parts.len());
    let order: Vec<_> = all.iter().take(count).map(|add| add(builder)).collect();
    builder.chain(&order);
}

fn start(world: &mut World) -> Result<()> {
    crate::begin(world)?;
    world.insert_resource(Everyone::default());
    Ok(())
}

fn slot_of(path: &str) -> Option<usize> {
    let path = path.strip_prefix("thrust_play::lua::slots::Slot<")?;
    path.strip_suffix('>')?.parse().ok()
}

pub fn is_loose(path: &str) -> bool {
    path.starts_with("thrust_play::lua::slots::")
}

pub fn part_name(kind: &ComponentType) -> &'static str {
    let place = slot_of(kind.path);
    let own = place.and_then(|place| Some(outline()?.parts.get(place)?.name));
    own.unwrap_or(kind.name)
}

pub fn find_part<'r>(registry: &'r Registry, name: &str) -> Result<&'r ComponentType> {
    let own = |kind: &&ComponentType| is_loose(kind.path) && part_name(kind) == name;
    if outline().is_some()
        && let Some(kind) = registry.components().iter().find(own)
    {
        return Ok(kind);
    }
    registry.find_component(name).map_err(|error| {
        if registry.components().iter().any(|kind| is_loose(kind.path)) {
            Error::new(error.code, format!("no part is called {name}"))
        } else {
            error
        }
    })
}

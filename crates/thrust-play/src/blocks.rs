mod deeds;
mod facts;
mod films;
mod hands;
mod me;
mod moment;
mod names;
mod numbers;
mod orders;
mod own;
mod sense;
mod sight;
mod talk;
mod turns;
mod ui;
mod values;
mod ways;

use crate::multiplayer::here;
pub use me::Me;
pub use moment::{Making, Moment};
pub use names::{Known, indexed, known_ids};
pub(crate) use names::{NameIndex, first_called, forget_names, look};
pub use numbers::{FIRST_COPY, FIRST_GUEST, give_numbers, is_numbered_copy};
pub use orders::{brief, brief_order, order};
pub use sense::is_called;
pub use sight::{Eyes, Sight, sees};
pub use talk::{TalkState, talk_of};
use thrust_core::Result;
use thrust_ecs::{Component, Entity, Resource, World};
use thrust_reflect::{Reflect, reflect};

pub(crate) const MADE: u32 = 1;
pub(crate) const COPIED: u32 = 2;
const DEEPEST: usize = 400;
const LONGEST: usize = 100_000;
pub const TURNS: u32 = 200_000;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Flow {
    pub at: u32,
    pub wait: f32,
    pub was: bool,
    pub base: u32,
    pub kept: Vec<f32>,
    pub calls: Vec<u32>,
    pub said: Vec<String>,
    pub near: Vec<Entity>,
    pub seen: String,
}
reflect!(struct Flow { at, wait, was, base, kept, calls, said, near, seen });

impl Flow {
    pub fn start(&mut self) {
        self.at = 1;
        self.wait = 0.0;
        self.base = 0;
        self.kept.clear();
        self.said.clear();
        self.calls.clear();
    }

    pub fn keep(&mut self, place: usize, value: f32) {
        let place = self.base as usize + place;
        if place >= self.kept.len() {
            self.kept.resize(place + 1, 0.0);
        }
        self.kept[place] = value;
    }

    pub fn kept(&self, place: usize) -> f32 {
        let value = self.kept.get(self.base as usize + place);
        value.copied().unwrap_or(0.0)
    }

    pub fn say(&mut self, place: usize, text: String) {
        let place = self.base as usize + place;
        if place >= self.said.len() {
            self.said.resize(place + 1, String::new());
        }
        self.said[place] = text;
    }

    pub fn said(&self, place: usize) -> &str {
        let text = self.said.get(self.base as usize + place);
        text.map_or("", String::as_str)
    }

    pub fn given(&self, place: usize) -> f32 {
        if self.calls.is_empty() {
            0.0
        } else {
            self.kept(place)
        }
    }

    pub fn call(&mut self, block: u32, after: u32, given: &[f32]) {
        if self.calls.len() >= DEEPEST * 2 {
            self.at = after;
            return;
        }
        self.calls.extend([after, self.base]);
        let base = self.kept.len().max(self.said.len());
        self.kept.resize(base, 0.0);
        self.base = base as u32;
        self.kept.extend_from_slice(given);
        self.at = block;
    }

    pub fn back(&mut self) {
        self.kept.truncate(self.base as usize);
        self.said.truncate(self.base as usize);
        self.base = self.calls.pop().unwrap_or(0);
        self.at = self.calls.pop().unwrap_or(0);
    }

    pub fn turned(&mut self, now: bool) -> bool {
        !std::mem::replace(&mut self.was, now) && now
    }

    pub fn eager(&self, now: bool, state: &str) -> bool {
        now && (self.at == 0 || !matches!(state, "held down" | "not held"))
    }

    pub fn mouse(&mut self, now: bool, what: &str) -> bool {
        match what {
            "pointed at" => self.turned(now),
            "left by the mouse" => std::mem::replace(&mut self.was, now) && !now,
            _ => self.eager(now, what),
        }
    }

    pub fn waits(&mut self, delta: f32) -> bool {
        self.wait -= delta;
        self.wait > 1e-5
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Memory {
    pub code: u32,
    pub fresh: u32,
    pub flows: Vec<Flow>,
}
reflect!(struct Memory { code, fresh, flows });

pub trait Program: Component + Reflect + Default {
    type Shared: Resource + Default;
    const CODE: u32;
    const FLOWS: usize;
    fn memory(&mut self) -> &mut Memory;
    fn step(&mut self, all: &mut Self::Shared, me: &mut Me, flows: &mut [Flow]);

    fn code() -> u32 {
        Self::CODE
    }

    fn flows() -> usize {
        Self::FLOWS
    }
}

pub fn trade<T: Program>(me: &mut Me, own: impl FnOnce(&mut T), all: impl FnOnce(&mut T::Shared)) {
    if let Some(mut part) = me.world.get_mut::<T>(me.own) {
        own(&mut part);
    }
    if let Some(mut shared) = me.world.resource_mut::<T::Shared>() {
        all(&mut shared);
    }
}

pub fn lent<T: Program, R>(
    own: &mut T,
    all: &mut T::Shared,
    me: &mut Me,
    work: impl FnOnce(&mut Me) -> R,
) -> R {
    let mut swap = |me: &mut Me| {
        trade::<T>(
            me,
            |part| std::mem::swap(part, own),
            |shared| std::mem::swap(shared, all),
        );
    };
    swap(me);
    let done = work(me);
    swap(me);
    done
}

pub type CopyPart = fn(&mut World, Entity, Entity) -> Result<()>;

pub(crate) fn twin<T: Reflect>(part: &T) -> Result<T> {
    let mut bytes = Vec::new();
    part.encode(&mut bytes);
    T::decode(&mut bytes.as_slice())
}

pub fn copy_part<T: Component + Reflect>(world: &mut World, from: Entity, to: Entity) -> Result<()> {
    match world.get::<T>(from).map(twin).transpose()? {
        Some(part) => world.insert(to, (part,)),
        None => Ok(()),
    }
}

fn restarted<T: Program>(mut program: T) -> T {
    *program.memory() = Memory {
        code: T::code(),
        fresh: COPIED,
        flows: Vec::new(),
    };
    program
}

pub fn copy_program<T: Program>(world: &mut World, from: Entity, to: Entity) -> Result<()> {
    match world.get::<T>(from).map(twin).transpose()? {
        Some(program) => world.insert(to, (restarted(program),)),
        None => Ok(()),
    }
}

pub fn run<T: Program>(world: &mut World, copies: &'static [CopyPart]) -> Result<()> {
    let mut query = world.query::<(Entity, &T), ()>()?;
    let mut mine: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
    here(world, &mut mine);
    if mine.is_empty() {
        return Ok(());
    }
    let (code, count) = (T::code(), T::flows());
    let shared = world.resource_mut::<T::Shared>();
    let mut all = shared
        .map(|mut shared| std::mem::take(&mut *shared))
        .unwrap_or_default();
    let done = indexed(world, |world| {
        let Some(first) = mine.first() else {
            return Ok(());
        };
        let mut spare = T::default();
        let mut me = Me::new(world, *first, copies, [false; 2]);
        mine.iter()
            .try_for_each(|entity| turn::<T>(&mut me, *entity, &mut spare, (code, count, &mut all)))
    });
    world.insert_resource(all);
    done
}

fn turn<T: Program>(
    me: &mut Me,
    entity: Entity,
    program: &mut T,
    (code, count, all): (u32, usize, &mut T::Shared),
) -> Result<()> {
    match me.world.get_mut::<T>(entity) {
        Some(mut own) => std::mem::swap(&mut *own, program),
        None => return Ok(()),
    }
    let memory = program.memory();
    if memory.code != code || memory.flows.len() != count {
        if memory.code != code {
            memory.fresh = MADE;
        }
        memory.code = code;
        memory.flows = vec![Flow::default(); count];
    }
    let (fresh, mut flows) = (
        std::mem::take(&mut memory.fresh),
        std::mem::take(&mut memory.flows),
    );
    me.turn_to(entity, [fresh == MADE, fresh == COPIED]);
    program.step(all, me, &mut flows);
    program.memory().flows = flows;
    for copy in std::mem::take(&mut me.twins) {
        me.world.insert(copy, (restarted(twin(program)?),))?;
    }
    if me.gone {
        me.world.despawn(entity);
        *program = T::default();
    } else if let Some(mut own) = me.world.get_mut::<T>(entity) {
        std::mem::swap(&mut *own, program);
    } else {
        *program = T::default();
    }
    Ok(())
}

pub fn number(text: &str) -> f32 {
    text.trim()
        .parse()
        .ok()
        .filter(|value: &f32| value.is_finite())
        .unwrap_or(0.0)
}

const WHOLE: f32 = 16_777_216.0;

fn shown(value: f32) -> f32 {
    let near = (value * 1000.0).round() / 1000.0;
    if near.is_finite() { near + 0.0 } else { 0.0 }
}

pub fn text(value: f32) -> String {
    let near = shown(value);
    if near.fract() == 0.0 && near.abs() < WHOLE {
        (near as i32).to_string()
    } else {
        near.to_string()
    }
}

#[inline]
pub fn alike(one: f32, other: f32) -> bool {
    shown(one) == shown(other)
}

pub fn divide(above: f32, below: f32) -> f32 {
    if below == 0.0 { 0.0 } else { above / below }
}

pub fn limit(value: f32, low: f32, high: f32) -> f32 {
    value.min(high).max(low)
}

pub fn mix(one: f32, other: f32, share: f32) -> f32 {
    one + (other - one) * share
}

pub fn closer(now: f32, goal: f32, step: f32) -> f32 {
    let step = step.abs();
    now + (goal - now).clamp(-step, step)
}

pub fn remainder(above: f32, below: f32) -> f32 {
    if below == 0.0 {
        0.0
    } else {
        above.rem_euclid(below)
    }
}

#[inline]
pub fn compare(one: f32, sign: &str, two: f32) -> bool {
    match sign {
        "≥" => one >= two,
        "≤" => one <= two,
        _ => (one - two).abs() > 1e-6,
    }
}

pub fn within(value: f32, low: f32, high: f32) -> bool {
    (low.min(high)..=low.max(high)).contains(&value)
}

pub fn moment(seconds: f32) -> f32 {
    seconds.max(1e-3)
}

pub fn times(count: f32) -> f32 {
    count.round().clamp(0.0, 1e7)
}

pub fn at_once(count: f32) -> u32 {
    count.round().clamp(0.0, 10_000.0) as u32
}

pub fn letter(place: f32, text: &str) -> String {
    let index = place.round() as usize;
    let found = index.checked_sub(1).and_then(|index| text.chars().nth(index));
    found.map(String::from).unwrap_or_default()
}

pub fn letters(text: &str) -> f32 {
    text.chars().count() as f32
}

pub fn root(value: f32) -> f32 {
    value.max(0.0).sqrt()
}

fn place_in(list: &[String], place: f32) -> Option<usize> {
    let index = place.round();
    (index >= 1.0 && index <= list.len() as f32).then(|| index as usize - 1)
}

pub fn add(list: &mut Vec<String>, item: &str) {
    if list.len() < LONGEST {
        list.push(item.to_owned());
    }
}

pub fn remove(list: &mut Vec<String>, place: f32) {
    if let Some(index) = place_in(list, place) {
        list.remove(index);
    }
}

pub fn replace(list: &mut [String], place: f32, item: &str) {
    if let Some(index) = place_in(list, place) {
        item.clone_into(&mut list[index]);
    }
}

pub fn item(list: &[String], place: f32) -> String {
    let index = place_in(list, place);
    index.map(|index| list[index].clone()).unwrap_or_default()
}

pub fn holds(list: &[String], item: &str) -> bool {
    list.iter().any(|known| known == item)
}

pub fn line(list: &[String]) -> String {
    list.join(", ")
}

pub fn list(text: &str) -> Vec<String> {
    let items = text.split(',').map(str::trim);
    items.filter(|item| !item.is_empty()).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_of_ones_own_returns_and_keeps_its_numbers() {
        let mut flow = Flow::default();
        flow.start();
        flow.keep(0, 7.0);
        assert_eq!(flow.given(0), 0.0);
        flow.call(5, 2, &[1.0, 2.0]);
        flow.keep(2, 9.0);
        flow.call(5, 6, &[3.0, 4.0]);
        assert_eq!([flow.at as f32, flow.given(0), flow.given(1)], [5.0, 3.0, 4.0]);
        flow.back();
        assert_eq!([flow.at as f32, flow.given(1), flow.kept(2)], [6.0, 2.0, 9.0]);
        flow.back();
        assert_eq!([flow.at as f32, flow.kept(0)], [2.0, 7.0]);
        flow.back();
        assert_eq!(flow.at, 0);
        for _ in 0..DEEPEST + 5 {
            flow.call(5, 6, &[0.0; 2]);
        }
        assert_eq!([flow.calls.len(), flow.at as usize], [DEEPEST * 2, 6]);
    }

    #[test]
    fn numbers_are_alike_when_their_texts_are() {
        let some = [
            0.0,
            -0.0,
            1.0,
            0.1,
            0.1004,
            0.1006,
            -2.5,
            1e-9,
            -1e-9,
            16_777_216.0,
            1e9,
            2e9,
            3e30,
            1e37,
            f32::NAN,
            f32::INFINITY,
            999_999_936.0,
            -1e9,
        ];
        for one in some {
            let near = (one * 1000.0_f32).round() / 1000.0;
            let old = if near.is_finite() {
                (near + 0.0).to_string()
            } else {
                "0".into()
            };
            assert_eq!(text(one), old);
            for other in some {
                assert_eq!(alike(one, other), text(one) == text(other), "{one} and {other}");
            }
        }
    }

    #[test]
    fn lists_count_from_one_and_forgive_wrong_places() {
        let mut names = list("fox, slime,, star ");
        add(&mut names, "coin");
        remove(&mut names, 2.0);
        remove(&mut names, 9.0);
        replace(&mut names, 1.0, "cat");
        replace(&mut names, 0.0, "dog");
        assert_eq!(line(&names), "cat, star, coin");
        assert_eq!([item(&names, 3.0), item(&names, f32::NAN)], ["coin", ""]);
        assert!(holds(&names, "star") && !holds(&names, "fox"));
    }
}

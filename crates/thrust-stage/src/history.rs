use std::collections::VecDeque;
use std::time::{Duration, Instant};
use thrust_core::{Error, Result};
use thrust_ecs::{Codecs, World};

const MOST_BYTES: usize = 192 << 20;
const FIRST_GAP: u32 = 6;
const LARGEST_GAP: u32 = 120;
const BUDGET: Duration = Duration::from_millis(2);

pub struct History {
    states: VecDeque<(u32, Vec<u8>)>,
    bytes: usize,
    gap: u32,
}

impl Default for History {
    fn default() -> Self {
        Self {
            states: VecDeque::new(),
            bytes: 0,
            gap: FIRST_GAP,
        }
    }
}

impl History {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn range(&self) -> [u32; 2] {
        let step = |state: Option<&(u32, Vec<u8>)>| state.map_or(0, |state| state.0);
        [step(self.states.front()), step(self.states.back())]
    }

    pub fn keep(&mut self, step: u32, world: &World, codecs: &Codecs) -> Result<()> {
        while self.states.back().is_some_and(|(last, _)| *last > step) {
            self.bytes -= self.states.pop_back().map_or(0, |(_, bytes)| bytes.len());
        }
        if self.states.back().is_some_and(|(last, _)| step < last + self.gap) {
            return Ok(());
        }
        let start = Instant::now();
        let bytes = world.save(codecs)?;
        if start.elapsed() > BUDGET {
            self.gap = (self.gap * 2).min(LARGEST_GAP);
        }
        self.bytes += bytes.len();
        self.states.push_back((step, bytes));
        while self.bytes > MOST_BYTES && self.states.len() > 1 {
            self.bytes -= self.states.pop_front().map_or(0, |(_, bytes)| bytes.len());
        }
        Ok(())
    }

    pub fn restore(&self, step: u32, world: &mut World, codecs: &Codecs) -> Result<()> {
        let before = self.states.iter().rev().find(|(kept, _)| *kept <= step);
        let (_, bytes) = before
            .or(self.states.front())
            .ok_or_else(|| Error::new("stage.history", "nothing has been played yet"))?;
        world.load(codecs, bytes)
    }
}

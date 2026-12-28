use serde_json::{Value, json};
use std::time::Instant;

pub const NAMES: [&str; 10] = [
    "keep", "widgets", "rules", "scripts", "formulas", "ways", "physics", "follow", "moves", "sounds",
];
const MOST: usize = 256;

pub struct Laps {
    last: Instant,
    now: [f32; NAMES.len()],
    steps: Vec<(u32, [f32; NAMES.len()])>,
    frames: Vec<[f32; 3]>,
}

impl Default for Laps {
    fn default() -> Self {
        Self {
            last: Instant::now(),
            now: [0.0; NAMES.len()],
            steps: Vec::new(),
            frames: Vec::new(),
        }
    }
}

fn short(value: f32) -> f64 {
    (f64::from(value) * 1000.0).round() / 1000.0
}

impl Laps {
    pub fn start(&mut self) {
        self.now = [0.0; NAMES.len()];
        self.last = Instant::now();
    }

    pub fn lap(&mut self, name: &str) {
        let now = Instant::now();
        if let Some(at) = NAMES.iter().position(|known| *known == name) {
            self.now[at] += (now - self.last).as_secs_f32() * 1000.0;
        }
        self.last = now;
    }

    pub fn finish(&mut self, step: u32) {
        if self.steps.len() < MOST {
            self.steps.push((step, self.now));
        }
    }

    pub fn frame(&mut self, draw: f32, read: f32, gpu: f32) {
        if self.frames.len() < MOST {
            self.frames.push([draw, read, gpu]);
        }
    }

    pub fn take(&mut self) -> Option<Value> {
        if self.steps.is_empty() && self.frames.is_empty() {
            return None;
        }
        let steps = self
            .steps
            .drain(..)
            .map(|(step, laps)| json!([step, laps.map(short)]));
        let steps: Vec<_> = steps.collect();
        let frames = self.frames.drain(..).map(|frame| json!(frame.map(short)));
        let frames: Vec<_> = frames.collect();
        Some(json!({ "say": "speed", "names": NAMES, "steps": steps, "frames": frames }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laps_are_told_once_and_never_pile_up() {
        let mut laps = Laps::default();
        for step in 0..1000 {
            laps.start();
            laps.lap("scripts");
            laps.finish(step);
        }
        let told = laps.take().unwrap();
        assert_eq!(told["steps"].as_array().unwrap().len(), MOST);
        assert_eq!(told["steps"][3][0], 3);
        assert!(laps.take().is_none());
    }
}

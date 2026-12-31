use super::{Driver, failed};
use serde_json::Value;
use std::time::{Duration, Instant};
use thrust_core::Result;
use thrust_ui::Finger;
use thrust_wire::numbers;

const HOLD: Duration = Duration::from_millis(520);
const APART: f32 = 60.0;
const STEPS: u32 = 10;

impl Driver {
    fn fingers(&mut self, places: &[[f32; 2]]) -> Result<()> {
        let fingers = (0..).zip(places).map(|(id, at)| Finger { id, at: *at });
        self.pointer.fingers = fingers.collect();
        if let Some(first) = places.first() {
            self.pointer.at = *first;
        }
        self.frame()
    }

    fn rest(&mut self, places: &[[f32; 2]], step: &Value) -> Result<()> {
        self.fingers(places)?;
        let began = Instant::now();
        while step.get("hold").and_then(Value::as_bool) == Some(true) && began.elapsed() < HOLD {
            self.fingers(places)?;
        }
        Ok(())
    }

    pub(super) fn finger(&mut self, step: &Value) -> Result<()> {
        if step["finger"].get(0).is_some_and(|first| !first.is_number()) {
            return self.swipe(step);
        }
        let at = self.place(step.get("finger"));
        let at = at.ok_or_else(|| failed("finger needs a point or two"))?;
        self.rest(&[at], step)?;
        self.fingers(&[])?;
        self.frames(3)
    }

    fn swipe(&mut self, step: &Value) -> Result<()> {
        let from = self.place(step["finger"].get(0));
        let to = self.place(step["finger"].get(1));
        let (Some(from), Some(to)) = (from, to) else {
            return Err(failed("finger needs a point or two"));
        };
        let wider = numbers::<1>(step.get("wider")).map_or(1.0, |[wider]| wider);
        let pair = step.get("pair").and_then(Value::as_bool) == Some(true);
        let places = |part: f32| -> Vec<[f32; 2]> {
            let at: [f32; 2] = std::array::from_fn(|axis| from[axis] + (to[axis] - from[axis]) * part);
            if !pair {
                return vec![at];
            }
            let apart = APART * (1.0 + (wider - 1.0) * part);
            vec![[at[0] - apart, at[1]], [at[0] + apart, at[1]]]
        };
        self.rest(&places(0.0), step)?;
        for part in 1..=STEPS {
            self.fingers(&places(part as f32 / STEPS as f32))?;
        }
        if let Some(path) = step.get("shot").and_then(Value::as_str) {
            self.shoot(path)?;
        }
        self.fingers(&[])?;
        self.frames(3)
    }
}

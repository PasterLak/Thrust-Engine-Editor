use super::{Driver, failed};
use serde_json::{Value, json};
use std::time::Instant;
use thrust_core::Result;
use thrust_ui::Rect;
use thrust_wire::{numbers, text};

const ROW: f32 = 6.0;

impl Driver {
    fn seen(&mut self, wanted: &str, step: &Value) -> Option<Rect> {
        let words = self.app.ui.draw.words.as_ref()?;
        let nth = step.get("nth").and_then(Value::as_u64).unwrap_or(0) as usize;
        let after = step.get("after").and_then(Value::as_str);
        let from = match after {
            Some(after) => words.iter().rposition(|(own, ..)| own == after)? + 1,
            None => 0,
        };
        let begins = step.get("begins").and_then(Value::as_bool) == Some(true);
        let is_wanted = |own: &str| own == wanted || begins && own.starts_with(wanted);
        let fits: Vec<_> = words[from..].iter().filter(|(own, ..)| is_wanted(own)).collect();
        let top = fits.iter().any(|(_, _, lifted)| *lifted);
        let mut fits = fits.into_iter().filter(|(_, _, lifted)| *lifted == top);
        fits.nth(nth).map(|(_, rect, _)| *rect)
    }

    pub(super) fn find(&mut self, wanted: &str, step: &Value) -> Result<Rect> {
        let limit = step.get("seconds").and_then(Value::as_f64).unwrap_or(5.0);
        let start = Instant::now();
        loop {
            self.pointer.at[0] += if self.times.len().is_multiple_of(2) {
                0.01
            } else {
                -0.01
            };
            self.frame()?;
            if let Some(rect) = self.seen(wanted, step) {
                return Ok(rect);
            }
            if start.elapsed().as_secs_f64() > limit {
                let words = self.written();
                return Err(failed(format!(
                    "`{wanted}` is not on the screen, which shows {words}"
                )));
            }
        }
    }

    pub(super) fn written(&mut self) -> String {
        let mut rows: Vec<(f32, String)> = Vec::new();
        for (word, rect, _) in self.app.ui.draw.words.iter().flatten() {
            match rows.last_mut() {
                Some((y, row)) if (*y - rect.y).abs() < ROW => {
                    row.push_str(" | ");
                    row.push_str(word);
                }
                _ => rows.push((rect.y, word.clone())),
            }
        }
        rows.into_iter().map(|(_, row)| format!("\n  {row}")).collect()
    }

    pub(super) fn press(&mut self, step: &Value) -> Result<()> {
        let rect = self.find(text(step, "press"), step)?;
        let [across, down] = numbers::<2>(step.get("aside")).unwrap_or_default();
        let at = if across == 0.0 {
            rect.center()[0]
        } else {
            rect.x + across
        };
        let mut click = step.clone();
        click["click"] = json!([at, rect.center()[1] + down]);
        self.click(&click)
    }
}

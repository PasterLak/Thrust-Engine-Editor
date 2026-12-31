use crate::session::STEP;
use std::time::{Duration, Instant};

const SILENCE: Duration = Duration::from_millis(100);
const NEAR: f32 = 0.03;
const SMOOTH: f32 = 0.1;

#[derive(Default)]
pub(crate) struct Beat {
    heard: Option<Instant>,
    counted: Option<Instant>,
    usual: f32,
}

impl Beat {
    pub fn hear(&mut self, now: Instant) {
        self.heard = Some(now);
    }

    pub fn passed(&mut self, last: Instant, now: Instant) -> Option<f32> {
        let real = (now - last).as_secs_f32();
        let Some(heard) = self.heard.filter(|heard| now - *heard < SILENCE) else {
            self.usual = 0.0;
            return Some(real);
        };
        if self.counted == Some(heard) {
            return None;
        }
        self.counted = Some(heard);
        self.usual += (real.min(STEP * 2.0) - self.usual) * SMOOTH;
        let steady = (self.usual - STEP).abs() < STEP * NEAR;
        let one = (STEP * 0.5..STEP * 1.5).contains(&real);
        Some(if steady && one { STEP } else { real })
    }
}

pub(crate) fn is_due(owed: f32) -> bool {
    owed >= STEP * 0.99
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(gaps: impl Iterator<Item = f32>) -> Vec<u32> {
        let (mut beat, start) = (Beat::default(), Instant::now());
        let (mut last, mut at, mut owed) = (start, 0.0, 0.0);
        let mut taken = Vec::new();
        for gap in gaps {
            at += gap;
            let now = start + Duration::from_secs_f32(at);
            beat.hear(now);
            owed += beat.passed(last, now).unwrap();
            assert_eq!(beat.passed(now, now), None);
            last = now;
            let mut count = 0;
            while is_due(owed) {
                owed -= STEP;
                count += 1;
            }
            taken.push(count);
        }
        taken
    }

    #[test]
    fn a_screen_of_about_sixty_pictures_gets_one_step_for_each() {
        for rate in [59.94, 60.0, 60.3] {
            let shaky = (0..2000).map(|beat| 1.0 / rate + if beat % 2 == 0 { 0.002 } else { -0.002 });
            assert!(steps(shaky).iter().skip(60).all(|count| *count == 1), "{rate}");
        }
    }

    #[test]
    fn a_faster_or_slower_screen_keeps_the_time_of_the_game() {
        for rate in [30.0, 48.0, 75.0, 144.0, 240.0] {
            let count = (rate * 10.0) as usize;
            let taken: u32 = steps((0..count).map(|_| 1.0 / rate)).iter().sum();
            assert!(taken.abs_diff(600) <= 2, "{rate}: {taken}");
        }
    }

    #[test]
    fn without_a_beat_the_clock_counts() {
        let (mut beat, start) = (Beat::default(), Instant::now());
        let later = start + Duration::from_millis(5);
        assert!((beat.passed(start, later).unwrap() - 0.005).abs() < 1e-6);
        beat.hear(later);
        assert!(beat.passed(start, later).is_some() && beat.passed(later, later).is_none());
        let silent = later + SILENCE;
        assert!(beat.passed(later, silent).is_some());
    }
}

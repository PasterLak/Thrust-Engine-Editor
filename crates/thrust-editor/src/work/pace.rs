use std::collections::VecDeque;

const SPAN: f64 = 1.0;
const PAUSE: f64 = 0.4;

#[derive(Default)]
pub struct Pace {
    times: VecDeque<f64>,
}

impl Pace {
    pub fn beat(&mut self, now: f64) {
        self.times.push_back(now);
        while self.times.front().is_some_and(|time| now - time > SPAN) {
            self.times.pop_front();
        }
    }

    pub fn rate(&self, now: f64) -> Option<f64> {
        let (first, last) = (self.times.front()?, self.times.back()?);
        let gaps = self.times.len() - 1;
        (gaps > 2 && now - last < PAUSE && last > first).then(|| gaps as f64 / (last - first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_is_that_of_the_last_second_and_ends_when_pictures_stop() {
        let mut pace = Pace::default();
        for beat in 0..200 {
            pace.beat(f64::from(beat) * 0.02);
        }
        let last = 199.0 * 0.02;
        assert!((pace.rate(last).unwrap() - 50.0).abs() < 0.1);
        assert_eq!(pace.rate(last + 1.0), None);
        for beat in 1..=10 {
            pace.beat(last + f64::from(beat) * 0.1);
        }
        assert!((pace.rate(last + 1.0).unwrap() - 10.0).abs() < 0.1);
    }
}

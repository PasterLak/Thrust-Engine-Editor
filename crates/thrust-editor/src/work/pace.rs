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

const MOST: usize = 2;
const PATIENCE: u32 = 60;

pub struct Queue<T> {
    waiting: VecDeque<T>,
    late: u32,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            late: 0,
        }
    }
}

impl<T> Queue<T> {
    pub fn add(&mut self, picture: T) {
        self.waiting.push_back(picture);
    }

    pub fn next(&mut self, in_turn: bool, mut passed_over: impl FnMut(T)) -> Option<T> {
        let most = if in_turn && self.late < PATIENCE { MOST } else { 1 };
        while self.waiting.len() > most {
            self.waiting.pop_front().into_iter().for_each(&mut passed_over);
        }
        let next = self.waiting.pop_front();
        self.late = if self.waiting.is_empty() { 0 } else { self.late + 1 };
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_that_come_unevenly_are_shown_in_turn() {
        let mut queue = Queue::default();
        let mut shown = Vec::new();
        let mut come = 0;
        for count in [1, 0, 2, 0, 2, 1, 0, 2, 0, 1] {
            for _ in 0..count {
                queue.add(come);
                come += 1;
            }
            shown.push(queue.next(true, |_| panic!("lost")));
        }
        let wanted = [0, -1, 1, 2, 3, 4, 5, 6, 7, 8].map(|own| (own >= 0).then_some(own));
        assert_eq!(shown, wanted);
    }

    #[test]
    fn a_picture_that_always_waits_is_passed_over_once() {
        let (mut queue, mut lost) = (Queue::default(), 0);
        queue.add(0);
        for picture in 1..300 {
            queue.add(picture);
            queue.next(true, |_| lost += 1);
        }
        assert_eq!(lost, 1);
        (0..3).for_each(|picture| queue.add(picture));
        assert_eq!(queue.next(false, |_| {}), Some(2));
    }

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

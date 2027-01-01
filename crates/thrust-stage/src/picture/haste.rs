use std::time::Instant;

const START: f32 = 0.82;
const LOWEST: f32 = 0.62;
const DROP: f32 = 0.04;
const RISE: f32 = 0.01;
const WINDOW: u32 = 72;
const MANY: u32 = 4;
const CALM: u32 = 10;
const BUSY: f32 = 0.55;
const PAUSE: f32 = 0.099;
const MISSED: f32 = 1.5;

pub(super) struct Haste {
    period: f32,
    share: f32,
    frames: u32,
    late: u32,
    busy: f32,
    calm: u32,
    last: Option<Instant>,
}

impl Haste {
    pub fn new(period: f32) -> Self {
        Self {
            period,
            share: START,
            frames: 0,
            late: 0,
            busy: 0.0,
            calm: 0,
            last: None,
        }
    }

    pub fn budget(&self) -> f32 {
        self.period * 1000.0 * self.share
    }

    pub fn tick(&mut self, milliseconds: f32) -> bool {
        let now = Instant::now();
        let last = self.last.replace(now);
        last.is_some_and(|last| self.add((now - last).as_secs_f32(), milliseconds))
    }

    fn add(&mut self, delta: f32, milliseconds: f32) -> bool {
        if delta >= PAUSE {
            return false;
        }
        self.frames += 1;
        self.late += u32::from(delta > self.period * MISSED);
        self.busy += milliseconds / (1000.0 * self.period);
        if self.frames < WINDOW {
            return false;
        }
        let before = self.share;
        let card_is_busy = self.busy / self.frames as f32 > BUSY;
        if self.late > MANY {
            self.calm = 0;
            if card_is_busy {
                self.share = (self.share - DROP).max(LOWEST);
            }
        } else {
            self.calm += 1;
            if self.calm > CALM {
                self.share = (self.share + RISE).min(START);
            }
        }
        (self.frames, self.late, self.busy) = (0, 0, 0.0);
        self.share != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERIOD: f32 = 1.0 / 72.0;

    fn play(haste: &mut Haste, seconds: u32, delta: f32, card: f32) {
        for _ in 0..seconds * WINDOW {
            haste.add(delta, card);
        }
    }

    #[test]
    fn late_frames_ask_for_more_room_until_they_are_in_time_again() {
        let mut haste = Haste::new(PERIOD);
        assert!((haste.budget() - 11.39).abs() < 0.01);
        play(&mut haste, 3, PERIOD * 2.0, 12.0);
        assert!((haste.share - (START - 3.0 * DROP)).abs() < 1e-4);
        play(&mut haste, 60, PERIOD * 2.0, 12.0);
        assert_eq!(haste.share, LOWEST);
        play(&mut haste, 60, PERIOD, 9.0);
        assert_eq!(haste.share, START);
    }

    #[test]
    fn a_slow_processor_or_a_pause_keeps_the_picture() {
        let mut haste = Haste::new(PERIOD);
        play(&mut haste, 5, PERIOD * 2.0, 5.0);
        play(&mut haste, 5, 0.1, 13.0);
        assert_eq!(haste.share, START);
    }
}

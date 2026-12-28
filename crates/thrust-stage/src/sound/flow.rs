use std::collections::VecDeque;
use thrust_audio::Frame;
use thrust_play::Stream;

const WANTED: usize = Stream::PER_STEP * 4;
const MOST: usize = Stream::PER_STEP * 18;
const BEND: f32 = 0.01;
const FADE: f32 = 0.01;

#[derive(Default)]
pub struct Flow {
    ready: VecDeque<Frame>,
    share: f32,
    runs: bool,
    exact: bool,
    level: f32,
    last: Frame,
}

impl Flow {
    pub fn exact() -> Self {
        Self {
            exact: true,
            ..Self::default()
        }
    }

    pub fn take(&mut self, frames: &[Frame]) {
        self.ready.extend(frames);
        if self.ready.len() > MOST {
            self.ready.drain(..self.ready.len() - WANTED);
            self.level = 0.0;
        }
    }

    pub fn quiet(&mut self) {
        self.ready.clear();
    }

    pub fn add(&mut self, frames: &mut [Frame], rate: f32) {
        if self.exact {
            for (frame, own) in frames.iter_mut().zip(self.ready.drain(..)) {
                *frame = [0, 1].map(|side| frame[side] + own[side]);
            }
            return;
        }
        self.runs |= self.ready.len() >= WANTED;
        let fade = 1.0 / (FADE * rate);
        let gap = self.ready.len() as f32 / WANTED as f32 - 1.0;
        let pace = Stream::RATE / rate * (1.0 + (gap * BEND).clamp(-BEND, BEND));
        for frame in frames {
            if self.runs && self.ready.len() < 2 {
                self.runs = false;
            }
            if self.runs {
                let (one, two) = (self.ready[0], self.ready[1]);
                self.last = [0, 1].map(|side| one[side] + (two[side] - one[side]) * self.share);
                self.share += pace;
                while self.share >= 1.0 && self.ready.len() > 1 {
                    self.share -= 1.0;
                    self.ready.pop_front();
                }
                self.share = self.share.min(1.0);
                self.level = (self.level + fade).min(1.0);
            } else {
                self.level = (self.level - fade).max(0.0);
            }
            for (sum, own) in frame.iter_mut().zip(self.last) {
                *sum += own * self.level;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_waits_for_some_frames_plays_evenly_and_fades_out() {
        let mut flow = Flow::default();
        let step = [[0.5, 0.25]; Stream::PER_STEP];
        let mut heard = vec![[0.0; 2]; 400];
        flow.take(&step);
        flow.add(&mut heard, Stream::RATE);
        assert_eq!(heard[399], [0.0; 2]);
        (0..5).for_each(|_| flow.take(&step));
        for _ in 0..200 {
            flow.take(&step);
            heard = vec![[0.0; 2]; Stream::PER_STEP];
            flow.add(&mut heard, Stream::RATE);
        }
        assert!((heard[0][0] - 0.5).abs() < 1e-3 && (heard[0][1] - 0.25).abs() < 1e-3);
        assert!(flow.ready.len().abs_diff(WANTED) < Stream::PER_STEP * 2);
        heard = vec![[0.0; 2]; Stream::PER_STEP * 10];
        flow.add(&mut heard, Stream::RATE);
        assert_eq!(heard.last(), Some(&[0.0; 2]));
        let jumps = heard.windows(2).map(|pair| (pair[1][0] - pair[0][0]).abs());
        assert!(jumps.fold(0.0, f32::max) < 0.01);
    }

    #[test]
    fn too_many_frames_do_not_pile_up() {
        let mut flow = Flow::default();
        (0..100).for_each(|_| flow.take(&[[0.1; 2]; Stream::PER_STEP]));
        assert!(flow.ready.len() <= MOST);
    }
}

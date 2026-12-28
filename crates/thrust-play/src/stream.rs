use crate::resource;
use thrust_core::math::Vec2;

const MOST: usize = Stream::PER_STEP * 30;

pub struct Stream {
    pub frames: Vec<Vec2>,
    pub wanted: u32,
}
resource!(Stream {
    frames: Vec::new(),
    wanted: Stream::PER_STEP as u32,
});

impl Stream {
    pub const RATE: f32 = 48_000.0;
    pub const PER_STEP: usize = 800;

    pub fn play(&mut self, mut frame: impl FnMut() -> Vec2) {
        if self.frames.len() > MOST {
            self.frames.clear();
        }
        self.frames.extend((0..self.wanted).map(|_| frame()));
    }
}

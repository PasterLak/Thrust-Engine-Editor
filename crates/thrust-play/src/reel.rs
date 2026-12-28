use crate::resource;

#[derive(Clone, PartialEq, Debug)]
pub struct Reel {
    pub rolling: bool,
    pub name: String,
    pub rate: u32,
    pub exposures: u32,
    pub fine: bool,
    pub start: f32,
    pub frames: u32,
    pub taken: u32,
    pub saved: String,
    pub trouble: String,
}
resource!(Reel {
    rolling: false,
    name: String::from("film"),
    rate: 24,
    exposures: 8,
    fine: false,
    start: -1.0,
    frames: 0,
    taken: 0,
    saved: String::new(),
    trouble: String::new(),
});

impl Reel {
    pub fn steps(&self) -> [u32; 2] {
        [self.rate.clamp(1, 240), self.exposures.clamp(1, 64)]
    }

    pub fn blur(&self, usual: f32) -> f32 {
        match self.exposures {
            _ if !self.rolling => usual,
            0..8 => usual.max(0.65),
            _ => 0.0,
        }
    }
}

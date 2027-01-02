use crate::part;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShatterHold {
    Bottom,
    Edges,
}
reflect!(
    enum ShatterHold {
        Bottom,
        Edges,
    }
);

pub struct Shatters {
    pub pieces: u32,
    pub strength: f32,
    pub around: f32,
    pub holds: ShatterHold,
    pub burst: f32,
    pub stays: f32,
    pub seed: u32,
    pub broken: bool,
    pub done: bool,
}
part!(Shatters {
    pieces: 16,
    strength: 2.0,
    around: 0.0,
    holds: ShatterHold::Bottom,
    burst: 1.0,
    stays: 0.0,
    seed: 1,
    broken: false,
    done: false,
});

pub struct ShatterPiece {
    pub whole: u32,
    pub stands: bool,
    pub pinned: bool,
    pub strength: f32,
    pub around: f32,
    pub stays: f32,
    pub gone: f32,
}
part!(ShatterPiece {
    whole: 0,
    stands: false,
    pinned: false,
    strength: 2.0,
    around: 0.0,
    stays: 0.0,
    gone: 0.0,
});

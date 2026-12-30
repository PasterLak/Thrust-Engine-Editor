use crate::{SCREEN, part};

pub const FEWEST_DOTS: f32 = 64.0;
pub const MOST_DOTS: f32 = 1600.0;

pub struct WorldPanel {
    pub span: f32,
    pub dots: u32,
    pub opacity: f32,
    pub reach: f32,
    pub over: bool,
}
part!(WorldPanel {
    span: 16.0,
    dots: 1000,
    opacity: 1.0,
    reach: 6.0,
    over: false,
});

impl WorldPanel {
    pub fn size(&self) -> [f32; 2] {
        let span = if self.span.is_finite() { self.span } else { SCREEN };
        [span.clamp(0.5, 200.0), SCREEN]
    }

    pub fn pixels(&self, metres: [f32; 2]) -> [u32; 2] {
        let longest = metres[0].max(metres[1]).max(1e-6);
        let most = (longest * self.dots as f32).clamp(FEWEST_DOTS, MOST_DOTS);
        metres.map(|side| ((side / longest * most).round() as u32).max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_keeps_its_shape_and_never_gets_too_many_dots() {
        let board = WorldPanel::default();
        assert_eq!(board.pixels([0.8, 0.5]), [800, 500]);
        assert_eq!(board.pixels([4.0, 1.0]), [1600, 400]);
        assert_eq!(board.pixels([0.0, 0.0]), [1, 1]);
        let odd = WorldPanel {
            span: f32::NAN,
            ..WorldPanel::default()
        };
        assert_eq!(odd.size(), [SCREEN, SCREEN]);
    }
}

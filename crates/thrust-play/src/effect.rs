use crate::part;
use thrust_core::math::Vec3;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Grain {
    Soft,
    Streak,
    Chip,
}
reflect!(
    enum Grain {
        Soft,
        Streak,
        Chip,
    }
);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Landing {
    Pass,
    Vanish,
    Stick,
    Bounce,
}
reflect!(
    enum Landing {
        Pass,
        Vanish,
        Stick,
        Bounce,
    }
);

pub struct Effect {
    pub playing: bool,
    pub rate: f32,
    pub burst: u32,
    pub burst_at: f32,
    pub life: f32,
    pub speed: f32,
    pub spread: f32,
    pub radius: f32,
    pub pull: f32,
    pub drag: f32,
    pub wind: f32,
    pub grain: Grain,
    pub landing: Landing,
    pub size: f32,
    pub last_size: f32,
    pub color: Vec3,
    pub last_color: Vec3,
    pub glow: f32,
    pub opacity: f32,
    pub fading: f32,
    pub streak: f32,
    pub whirl: f32,
    pub slowest: f32,
    pub quickest: f32,
    pub shortest: f32,
}
part!(Effect {
    playing: true,
    rate: 60.0,
    burst: 0,
    burst_at: 0.0,
    life: 1.2,
    speed: 4.0,
    spread: 25.0,
    radius: 0.05,
    pull: 1.0,
    drag: 0.2,
    wind: 0.0,
    grain: Grain::Soft,
    landing: Landing::Pass,
    size: 0.08,
    last_size: 0.02,
    color: Vec3::new(1.0, 0.8, 0.35),
    last_color: Vec3::new(1.0, 0.25, 0.08),
    glow: 3.0,
    opacity: 0.0,
    fading: 0.3,
    streak: 0.03,
    whirl: 6.0,
    slowest: 0.7,
    quickest: 1.2,
    shortest: 0.6,
});

impl Effect {
    pub const MOST: u32 = 4096;

    pub fn flash(&mut self, count: u32, time: f32) {
        self.burst = count.min(Self::MOST);
        self.burst_at = time;
    }

    pub fn between(&self, from: f32, to: f32) -> u32 {
        if to <= from {
            return 0;
        }
        let rate = if self.playing {
            f64::from(self.rate.clamp(0.0, 1e5))
        } else {
            0.0
        };
        let born = |time: f32| (f64::from(time.max(0.0)) * rate).floor() as u64;
        let flash = if from < self.burst_at && self.burst_at <= to {
            self.burst
        } else {
            0
        };
        (born(to) - born(from)).min(u64::from(Self::MOST)) as u32 + flash.min(Self::MOST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grains_are_counted_by_time_and_a_flash_comes_once() {
        let mut effect = Effect {
            rate: 90.0,
            ..Effect::default()
        };
        let whole: u32 = (0..60)
            .map(|step| effect.between(step as f32 / 60.0, (step + 1) as f32 / 60.0))
            .sum();
        assert_eq!(whole, 90);
        effect.rate = 0.0;
        effect.flash(40, 0.5);
        let steps = [(0.4, 0.5), (0.5, 0.6), (0.6, 0.5)];
        assert_eq!(steps.map(|(from, to)| effect.between(from, to)), [40, 0, 0]);
    }
}

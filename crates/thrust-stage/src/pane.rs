use std::time::{Duration, Instant};
use thrust_ecs::World;
use thrust_platform::Window;
use thrust_play::{Monitor, WindowMode};

const SLOWEST: u32 = 10;

pub struct Pane {
    usual: bool,
    mode: WindowMode,
}

fn rest(most: u32, spent: Duration) -> Option<Duration> {
    let goal = Duration::from_secs(1) / most.max(SLOWEST);
    (most > 0).then(|| goal.checked_sub(spent)).flatten()
}

impl Pane {
    pub fn new(usual: bool) -> Self {
        Self {
            usual,
            mode: WindowMode::Project,
        }
    }

    pub fn obey(&mut self, world: &World, window: &Window, last: Instant) {
        let Some(wanted) = world.resource::<Monitor>().map(|own| (own.mode, own.most_frames)) else {
            return;
        };
        if self.mode != wanted.0 {
            self.mode = wanted.0;
            window.set_fullscreen(match self.mode {
                WindowMode::Project => self.usual,
                WindowMode::Full => true,
                WindowMode::Framed => false,
            });
        }
        if let Some(left) = rest(wanted.1, last.elapsed()) {
            std::thread::sleep(left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_waits_only_for_what_is_left_of_a_frame() {
        let spent = Duration::from_millis(4);
        assert_eq!(rest(0, spent), None);
        assert_eq!(rest(100, spent), Some(Duration::from_millis(6)));
        assert_eq!(rest(100, Duration::from_millis(12)), None);
        assert_eq!(rest(1, Duration::ZERO), Some(Duration::from_millis(100)));
    }
}

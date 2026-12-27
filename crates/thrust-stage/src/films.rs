use std::collections::HashMap;
use thrust_core::Result;
use thrust_ecs::World;
use thrust_play::Screen;

#[derive(Default)]
pub struct Films {
    lengths: HashMap<String, f32>,
}

impl Films {
    pub fn learn(&mut self, file: String, seconds: f32) {
        self.lengths.insert(file, seconds);
    }

    pub fn step(&self, world: &mut World, delta: f32) -> Result<()> {
        let mut query = world.query::<&mut Screen, ()>()?;
        query.on(world)?.each(|screen| {
            if !screen.playing || !screen.watches.is_empty() {
                return;
            }
            let Some(length) = self.lengths.get(&screen.file) else {
                return;
            };
            screen.at += delta;
            if screen.at >= *length && !screen.again {
                (screen.at, screen.playing) = (*length, false);
            }
        });
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_film_stops_at_its_end_or_goes_on() {
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        let film = |again| Screen {
            file: "films/a.ivf".into(),
            again,
            ..Screen::default()
        };
        let [once, always] = [false, true].map(|again| world.spawn((film(again),)).unwrap());
        let mut films = Films::default();
        films.step(&mut world, 1.0).unwrap();
        assert_eq!(world.get::<Screen>(once).unwrap().at, 0.0);
        films.learn("films/a.ivf".into(), 2.5);
        for _ in 0..3 {
            films.step(&mut world, 1.0).unwrap();
        }
        let [once, always] = [once, always].map(|entity| world.get::<Screen>(entity).unwrap());
        assert_eq!((once.at, once.playing), (2.5, false));
        assert_eq!((always.at, always.playing), (3.0, true));
    }
}

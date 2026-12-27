use super::Me;
use crate::{Screen, Sound};
use std::path::Path;

fn belongs(sound: &Sound, film: &str) -> bool {
    !film.is_empty() && Path::new(&sound.file).with_extension("") == Path::new(film).with_extension("")
}

impl Me<'_> {
    fn roll(&mut self, playing: bool, at: Option<f32>) {
        let mut film = String::new();
        self.change::<Screen>(|screen| {
            screen.file.clone_into(&mut film);
            (screen.playing, screen.at) = (playing, at.unwrap_or(screen.at));
        });
        self.change::<Sound>(|sound| {
            if belongs(sound, &film) {
                (sound.playing, sound.at) = (playing, at.unwrap_or(sound.at));
            }
        });
    }

    pub fn start_film(&mut self) {
        self.roll(true, Some(0.0));
    }

    pub fn stop_film(&mut self) {
        self.roll(false, None);
    }

    pub fn film_to(&mut self, seconds: f32) {
        self.roll(true, Some(seconds.max(0.0)));
    }

    pub fn film_time(&self) -> f32 {
        self.world.get::<Screen>(self.own).map_or(0.0, |screen| screen.at)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use thrust_ecs::{World, WorldLimits};

    #[test]
    fn a_film_takes_only_its_own_sound_along() {
        let mut world = World::new(WorldLimits::default());
        let screen = || Screen {
            file: "films/a.ivf".into(),
            playing: false,
            at: 4.0,
            ..Screen::default()
        };
        let sound = |file: &str| Sound {
            file: file.into(),
            playing: false,
            ..Sound::default()
        };
        let [own, other] =
            ["films/a.ogg", "sounds/rain.ogg"].map(|file| world.spawn((screen(), sound(file))).unwrap());
        for entity in [own, other] {
            Me::new(&mut world, entity, &[], [false; 2]).film_to(2.0);
            let screen = world.get::<Screen>(entity).unwrap();
            assert_eq!((screen.playing, screen.at), (true, 2.0));
            let sound = world.get::<Sound>(entity).unwrap();
            let moved = entity == own;
            assert_eq!((sound.playing, sound.at), (moved, if moved { 2.0 } else { 0.0 }));
        }
        let mut me = Me::new(&mut world, own, &[], [false; 2]);
        me.stop_film();
        assert_eq!(me.film_time(), 2.0);
        assert!(!world.get::<Sound>(own).unwrap().playing);
    }
}

use super::Me;
use crate::{Bar, Level, Menu, Mix, Saves, Text, Tunes};

impl Me<'_> {
    pub fn set_value(&mut self, value: f32) {
        self.change::<Bar>(|bar| {
            let (low, high) = (bar.least.min(bar.most), bar.least.max(bar.most));
            bar.value = value.clamp(low, high);
        });
    }

    pub fn value(&self) -> f32 {
        self.world.get::<Bar>(self.own).map_or(0.0, |bar| bar.value)
    }

    pub fn words(&self) -> String {
        let text = self.world.get::<Text>(self.own);
        text.map(|text| text.words.clone()).unwrap_or_default()
    }

    pub fn open_menu(&mut self, name: &str, open: bool) {
        let entity = self.named(name).next();
        if let Some(mut menu) = entity.and_then(|entity| self.world.get_mut::<Menu>(entity)) {
            menu.open = open;
        }
    }

    pub fn tune(&mut self, what: &str, percent: f32) {
        let tunes = match what {
            "music" => Tunes::Music,
            "effects" => Tunes::Effects,
            _ => Tunes::Volume,
        };
        if let Some(mut mix) = self.world.resource_mut::<Mix>()
            && let Some(level) = mix.of(tunes)
        {
            *level = (percent / 100.0).clamp(0.0, 1.0);
        }
    }

    pub fn save_game(&mut self, name: &str) {
        if let Some(mut saves) = self.world.resource_mut::<Saves>() {
            saves.save(name);
        }
    }

    pub fn load_game(&mut self, name: &str) {
        if let Some(mut saves) = self.world.resource_mut::<Saves>() {
            saves.load(name);
        }
    }

    pub fn has_save(&self, name: &str) -> bool {
        self.world
            .resource::<Saves>()
            .is_some_and(|saves| saves.has(name))
    }

    pub fn remember(&mut self, name: &str, number: f32) {
        if let Some(mut saves) = self.world.resource_mut::<Saves>() {
            saves.remember(name, &number.to_string());
        }
    }

    pub fn recall(&self, name: &str) -> f32 {
        self.world
            .resource::<Saves>()
            .map_or(0.0, |saves| saves.number(name))
    }

    pub fn quit(&mut self) {
        if let Some(mut level) = self.world.resource_mut::<Level>() {
            level.quit = true;
        }
    }
}

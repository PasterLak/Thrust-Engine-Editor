use crate::session::Session;
use crate::settings::read;
use serde_json::Value;
use std::path::Path;
use std::sync::LazyLock;
use thrust_platform::{Button, Input, Key};
use thrust_play::{Bind, Binds, KEYS, PADS};
use thrust_reflect::Reflect;

static KNOWN: LazyLock<Vec<(Key, &str)>> = LazyLock::new(|| {
    let known = KEYS.iter();
    known
        .filter_map(|name| Some((Key::from_name(name)?, *name)))
        .collect()
});
static PADDED: LazyLock<Vec<(Button, &str)>> = LazyLock::new(|| {
    let known = PADS.iter();
    known
        .filter_map(|name| Some((Button::from_name(name)?, *name)))
        .collect()
});

pub fn down(input: &Input) -> Vec<&'static str> {
    let keys = KNOWN.iter();
    let keys = keys.filter(|(key, _)| input.held(*key) || input.pressed(*key));
    let pad = input.any_gamepad();
    let buttons = PADDED.iter();
    let buttons = buttons.filter(|(button, _)| pad.held(*button) || pad.pressed(*button));
    keys.map(|(_, name)| *name)
        .chain(buttons.map(|(_, name)| *name))
        .collect()
}

pub fn read_binds(value: Option<&Value>) -> Vec<Bind> {
    let rows = value.and_then(Value::as_array).into_iter().flatten();
    rows.filter_map(|row| Bind::parse(row).ok()).collect()
}

pub fn write_binds(binds: &[Bind]) -> Value {
    binds.iter().map(Reflect::show).collect()
}

pub fn of_project(root: &Path) -> Binds {
    let settings = read(&root.join("thrust.json")).unwrap_or_default();
    Binds::new(&read_binds(settings.get("keys")))
}

impl Session {
    pub fn awaits_key(&self) -> bool {
        let binds = self.world.resource::<Binds>();
        binds.is_some_and(|binds| binds.waits().is_some())
    }

    pub fn keys(&mut self, down: &[&str]) -> u32 {
        let binds = self.world.resource_mut::<Binds>();
        binds.map_or(0, |mut binds| binds.take(down))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_a_key_of_the_engine() {
        assert_eq!((KNOWN.len(), PADDED.len()), (KEYS.len(), PADS.len()));
        for (_, _, keys) in thrust_play::USUAL {
            assert!(keys.iter().all(|key| KEYS.contains(key) || PADS.contains(key)));
        }
    }

    #[test]
    fn keys_of_a_project_come_from_its_settings() {
        let value = serde_json::json!([{ "name": "Dash", "keys": ["Q", "North"] }, 7]);
        let binds = read_binds(Some(&value));
        assert_eq!((binds.len(), binds[0].keys.len()), (1, 2));
        assert_eq!(read_binds(Some(&write_binds(&binds))), binds);
    }
}

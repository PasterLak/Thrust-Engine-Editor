mod body;
mod effects;
mod flat;
mod gadgets;
mod graphics;
mod interface;
mod look;
mod material;
mod motion;
mod online;
mod settings;
mod world;

use super::Language;
use std::collections::HashMap;
use std::sync::LazyLock;

pub type Tip = (&'static str, &'static str, &'static str, &'static str);

const TIPS: [&[Tip]; 12] = [
    body::TIPS,
    effects::TIPS,
    flat::TIPS,
    gadgets::TIPS,
    graphics::TIPS,
    interface::TIPS,
    look::TIPS,
    material::TIPS,
    motion::TIPS,
    online::TIPS,
    settings::TIPS,
    world::TIPS,
];

static KNOWN: LazyLock<HashMap<&str, [&'static str; 3]>> = LazyLock::new(|| {
    let rows = TIPS.into_iter().flatten();
    rows.map(|(key, english, russian, german)| (*key, [*english, *russian, *german]))
        .collect()
});

pub fn find(language: Language, key: &str) -> Option<&'static str> {
    KNOWN.get(key).map(|row| row[language as usize])
}

#[cfg(test)]
pub fn keys() -> impl Iterator<Item = &'static str> {
    TIPS.into_iter().flatten().map(|(key, ..)| *key)
}

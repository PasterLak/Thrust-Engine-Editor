use serde_json::{Value, json};

pub const KINDS: [&str; 5] = ["fire", "smoke", "fountain", "column", "campfire"];

pub fn plume(kind: &str, mut plume: Value) -> Value {
    if kind == "campfire" {
        plume["reach"] = 1.2.into();
        plume["radius"] = 0.4.into();
        plume["widening"] = 0.0.into();
        plume["speed"] = 1.9.into();
        plume["lean"] = 0.3.into();
        plume["puffs"] = 0.0.into();
        plume["density"] = 2.2.into();
        plume["flame"] = 1.0.into();
        plume["glow"] = 5.0.into();
    }
    plume
}

pub fn preset(kind: &str, mut effect: Value) -> Value {
    let values = match kind {
        "fire" => json!({
            "rate": 90.0, "life": 0.9, "speed": 1.6, "spread": 14.0, "radius": 0.18, "pull": -0.15,
            "drag": 0.6, "wind": 0.3, "size": 0.32, "last_size": 0.05, "color": [1.0, 0.72, 0.28],
            "last_color": [0.9, 0.16, 0.03], "glow": 0.9, "opacity": 0.0,
        }),
        "smoke" => json!({
            "rate": 24.0, "life": 4.5, "speed": 0.9, "spread": 16.0, "radius": 0.15, "pull": -0.03,
            "drag": 0.3, "wind": 0.5, "size": 0.35, "last_size": 1.7, "color": [0.42, 0.42, 0.44],
            "last_color": [0.62, 0.62, 0.65], "glow": 0.0, "opacity": 0.35,
        }),
        _ => json!({
            "rate": 240.0, "life": 1.6, "speed": 5.5, "spread": 9.0, "radius": 0.04, "pull": 1.0,
            "drag": 0.1, "grain": "Streak", "landing": "Vanish", "size": 0.05, "last_size": 0.04,
            "color": [0.75, 0.88, 1.0], "last_color": [0.6, 0.8, 1.0], "glow": 0.0, "opacity": 0.6,
        }),
    };
    if let (Some(own), Value::Object(values)) = (effect.as_object_mut(), values) {
        own.extend(values);
    }
    effect
}

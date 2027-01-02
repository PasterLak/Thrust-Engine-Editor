use serde_json::{Value, json};

const HOUR: f64 = 24.0;

fn range(part: &str, field: &str) -> Option<[f64; 2]> {
    let share = [0.0, 1.0];
    let above = [0.0, f64::INFINITY];
    Some(match (part, field) {
        ("Weather", "clouds" | "rain" | "snow" | "autumn" | "rainbow") => share,
        ("Weather", "snowfall" | "wetness") => [-1.0, 1.0],
        ("Weather", "aurora") => [0.0, 2.0],
        ("Weather", "mist" | "wind") => above,
        ("Picture", "occlusion" | "softness" | "shafts" | "blur") => share,
        (
            "Studio",
            "around" | "light" | "lamps" | "haze" | "pit_glow" | "shadow_glow" | "beam" | "beam_height",
        ) => above,
        ("Air", "density" | "haze") => share,
        ("Air", "around" | "light") => above,
        ("Air", "exposure") => [0.0, 64.0],
        ("Indoors", "grain" | "fringe" | "relief") => share,
        ("Indoors", "vignette" | "saturation" | "bloom" | "bloom_from" | "glitter" | "fog" | "heat") => above,
        ("Outline", "width") => above,
        ("Picture", "warmth" | "tint") => [-1.0, 1.0],
        ("Picture", "contrast" | "saturation" | "vignette") => [0.0, 4.0],
        ("Picture", "exposure" | "sky_light") => [0.0, 64.0],
        (
            "Graphics",
            "scale" | "sharpness" | "depth_of_field" | "filter_strength" | "neural_scale" | "neural_strength",
        ) => share,
        ("Graphics", "fog" | "hdr_white" | "focus_distance") => above,
        ("Material", "subsurface" | "coat" | "sheen") => share,
        ("Material", "brushed") => [-1.0, 1.0],
        ("Material", "ior") => [1.0, 4.0],
        ("Material", "scatter" | "verge") => above,
        ("Look" | "Material", "roughness" | "metal") => share,
        ("Look" | "Material", "glow" | "tiles") => above,
        ("Camera", "angle") => [1.0, 170.0],
        ("Lamp", "outer" | "inner") => [0.0, 89.0],
        ("Lamp", "power" | "reach" | "bulb" | "clearance") => above,
        ("Body", "density" | "friction" | "drag" | "mass" | "buoyancy") => above,
        ("Body", "bounce") => share,
        ("Joint", "force" | "length" | "stiffness" | "damping" | "width" | "strength") => above,
        ("Shatters", "pieces") => [2.0, 64.0],
        ("Shatters", "strength" | "around" | "burst" | "stays" | "seed") => above,
        ("Car", "power" | "fastest" | "brake") => above,
        ("Multiplayer", "port") => [1.0, 65_000.0],
        ("Multiplayer", "seats") => [2.0, 64.0],
        ("Car", "steer") => [0.0, 80.0],
        ("Wheel", "grip" | "calm" | "travel") => above,
        ("Wheel", "radius") => [0.01, f64::INFINITY],
        ("Wheel", "springs") => [0.5, 6.0],
        ("Chase" | "CameraArm", "lag") | ("CameraArm", "length") => above,
        ("CharacterController", "stature" | "radius") | ("CameraArm", "radius") => [0.01, f64::INFINITY],
        ("CharacterController", "step_up" | "snap" | "push_force") => above,
        ("Effect", "slowest" | "quickest" | "streak") => above,
        ("Effect", "fading" | "shortest") => share,
        ("CharacterController", "slope") => [0.0, 89.0],
        ("Sound", "volume" | "pace" | "reach") => above,
        ("Soundtrack", "volume" | "level_2" | "level_3" | "level_4" | "glide" | "fade" | "bar") => above,
        ("Soundtrack", "speech") => share,
        ("Baked", "cell") => above,
        ("Scan" | "Screen", "opacity") => share,
        ("WorldPanel", "opacity") => share,
        ("WorldPanel", "span") => [0.5, 200.0],
        ("WorldPanel", "dots") => [1.0, 4000.0],
        ("WorldPanel", "reach") => above,
        ("Screen", "span") => [0.01, f64::INFINITY],
        ("Screen", "detail") => [36.0, 1152.0],
        ("Screen", "at") => above,
        ("Scan", "brightness") => [0.0, 16.0],
        ("Space", "light") => share,
        ("Sprite" | "Polygon" | "Sparks" | "Effect" | "Tiles", "opacity" | "last_opacity") => share,
        ("Sprite", "pace" | "border" | "corner") | ("Text", "size") => above,
        ("Plume", "puffs" | "flame") => share,
        ("Stir", _) => above,
        ("Cloth", "cells_out" | "cells_along") => [2.0, 64.0],
        ("Pinch", "reach") | ("Grasp", "reach" | "far") => above,
        ("Cloth", "weight") => [0.02, f64::INFINITY],
        ("Cloth", "bend" | "pole" | "turbulence" | "reach") => above,
        ("Plume", "reach" | "radius" | "speed" | "lean" | "density" | "glow") => above,
        ("Sparks" | "Effect", "rate" | "life" | "size" | "last_size" | "burst_at" | "radius" | "glow") => {
            above
        }
        ("Actor", "pace" | "fade" | "walk_speed" | "run_speed") => above,
        ("Walker", "wander" | "speed" | "near" | "radius") => above,
        ("Land", "grass") => above,
        ("Land", "steep") => [0.0, 90.0],
        _ => return None,
    })
}

pub fn keep(part: &str, field: &str, value: Value) -> Value {
    let Some(number) = value.as_f64() else {
        return value;
    };
    if (part, field) == ("Weather", "hour") {
        return json!(number.rem_euclid(HOUR));
    }
    match range(part, field) {
        Some([least, most]) if number < least || number > most => json!(number.clamp(least, most)),
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_of_the_engine_stay_where_they_mean_something() {
        assert_eq!(keep("Weather", "snow", json!(-10.3)), json!(0.0));
        assert_eq!(keep("Weather", "hour", json!(-1.0)), json!(23.0));
        assert_eq!(keep("Weather", "clouds", json!(0.4)), json!(0.4));
        assert_eq!(keep("Camera", "angle", json!(400.0)), json!(170.0));
        assert_eq!(keep("Sprite", "layer", json!(-3)), json!(-3));
        assert_eq!(keep("My Part", "snow", json!(-3.0)), json!(-3.0));
    }
}

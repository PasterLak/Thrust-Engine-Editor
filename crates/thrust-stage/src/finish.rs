use crate::loader::Surfaces;
use serde_json::{Map, Value};
use thrust_core::math::Vec3;
use thrust_gl::Material;
use thrust_play::Look;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Finish {
    texture: String,
    normal: String,
    arm: String,
    color: Vec3,
    roughness: f32,
    metal: f32,
    glow: f32,
    tiles: f32,
    pub shader: String,
    pub values: Map<String, Value>,
}

pub fn linear(color: Vec3) -> Vec3 {
    let curve = |value: f32| {
        if value <= 0.04045 {
            value.max(0.0) / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec3::new(curve(color.x), curve(color.y), curve(color.z))
}

fn path(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_owned())
}

impl Finish {
    pub fn of(look: &Look) -> Self {
        Self {
            texture: look.texture.clone(),
            normal: String::new(),
            arm: String::new(),
            color: look.color,
            roughness: look.roughness,
            metal: look.metal,
            glow: look.glow,
            tiles: look.tiles,
            shader: String::new(),
            values: Map::new(),
        }
    }

    pub fn read(value: &Value) -> Self {
        let word = |name: &str| {
            value
                .get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let number = |name: &str, usual: f64| {
            let found = value.get(name).and_then(Value::as_f64);
            found.unwrap_or(usual) as f32
        };
        let color = value.get("color").and_then(Value::as_array);
        let side = |index: usize| {
            let found = color.and_then(|color| color.get(index)?.as_f64());
            found.unwrap_or(1.0) as f32
        };
        Self {
            texture: word("texture"),
            normal: word("normal"),
            arm: word("arm"),
            color: Vec3::new(side(0), side(1), side(2)),
            roughness: number("roughness", 0.7),
            metal: number("metal", 0.0),
            glow: number("glow", 0.0),
            tiles: number("tiles", 1.0),
            shader: word("shader"),
            values: value
                .get("values")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        }
    }

    pub fn surfaces(&self) -> Surfaces {
        Surfaces {
            albedo: path(&self.texture),
            normal: path(&self.normal),
            arm: path(&self.arm),
            cutout: false,
        }
    }

    pub fn material(&self, textured: bool) -> Material {
        let maps = if textured {
            self.surfaces().material()
        } else {
            Material::default()
        };
        Material {
            color: linear(self.color).to_array(),
            roughness: self.roughness.clamp(0.02, 1.0),
            metal: self.metal.clamp(0.0, 1.0),
            emissive: self.glow.max(0.0),
            uv_scale: self.tiles.max(0.001),
            ..maps
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_file_gets_usual_values_and_maps_wait_until_loaded() {
        let value = serde_json::json!({ "texture": "a.jpg", "metal": 0.5 });
        let finish = Finish::read(&value);
        assert_eq!((finish.color, finish.tiles), (Vec3::ONE, 1.0));
        assert_eq!(finish.material(false).albedo, None);
        assert_eq!(finish.material(true).albedo.as_deref(), Some("a.jpg"));
        assert_eq!(finish.surfaces().normal, None);
    }
}

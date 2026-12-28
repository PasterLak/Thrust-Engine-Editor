use crate::loader::Surfaces;
use serde_json::{Map, Value};
use thrust_core::math::Vec3;
use thrust_gl::{Material, MaterialFlags, Visibility};
use thrust_play::{Look, TRAITS};

const WIDEST_SCATTER: f32 = 0.02;
const FLAGS: [MaterialFlags; TRAITS.len()] = [
    MaterialFlags::FOLIAGE,
    MaterialFlags::GRASS,
    MaterialFlags::NEEDLES,
    MaterialFlags::BIRCH,
    MaterialFlags::MOSS,
    MaterialFlags::TERRAIN,
    MaterialFlags::BLENDED,
    MaterialFlags::TARMAC,
    MaterialFlags::TILES,
    MaterialFlags::PUDDLES,
    MaterialFlags::SEA,
    MaterialFlags::WET,
    MaterialFlags::DRIP,
    MaterialFlags::RELIEF,
    MaterialFlags::WEATHERED,
    MaterialFlags::TINTED,
    MaterialFlags::TURNS,
    MaterialFlags::AGED,
    MaterialFlags::RUSTED,
    MaterialFlags::PAINT,
    MaterialFlags::LACQUER,
    MaterialFlags::VARNISH,
    MaterialFlags::GILDED,
    MaterialFlags::CLOTH,
    MaterialFlags::FABRIC,
    MaterialFlags::THIN,
    MaterialFlags::SHEER,
    MaterialFlags::SKIN,
    MaterialFlags::WAX,
    MaterialFlags::GLASS,
    MaterialFlags::PANE,
    MaterialFlags::FILM,
    MaterialFlags::WINDOW,
    MaterialFlags::LAMP,
    MaterialFlags::GLOW,
    MaterialFlags::FLAME,
    MaterialFlags::INK,
    MaterialFlags::PIT,
    MaterialFlags::WEB,
    MaterialFlags::VEIL,
    MaterialFlags::SHELL,
    MaterialFlags::PORTAL,
    MaterialFlags::PACKED,
];

#[derive(Clone, Copy, PartialEq, Debug)]
struct Layers {
    verge: f32,
    coat: f32,
    scatter: f32,
    sheen: f32,
    brushed: f32,
    ior: f32,
}

impl Default for Layers {
    fn default() -> Self {
        let usual = Material::default();
        Self {
            verge: usual.verge,
            coat: usual.coat,
            scatter: usual.scatter,
            sheen: usual.sheen,
            brushed: usual.brushed,
            ior: usual.ior,
        }
    }
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Finish {
    texture: String,
    normal: String,
    arm: String,
    color: Vec3,
    roughness: f32,
    metal: f32,
    glow: f32,
    subsurface: f32,
    tiles: f32,
    height: String,
    cutout: bool,
    shadeless: bool,
    hair: bool,
    traits: u64,
    layers: Layers,
    rooms: [usize; 2],
    pub base: String,
    pub behind: Vec<String>,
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

fn flag(name: &str) -> Option<MaterialFlags> {
    let place = TRAITS.iter().position(|known| *known == name)?;
    FLAGS.get(place).copied()
}

impl Finish {
    pub fn of(look: &Look) -> Self {
        Self {
            texture: look.texture.clone(),
            color: look.color,
            roughness: look.roughness,
            metal: look.metal,
            glow: look.glow,
            tiles: look.tiles,
            ..Self::default()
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
        let usual = Layers::default();
        let layer = |name: &str, usual: f32| number(name, f64::from(usual));
        let traits = value.get("traits").and_then(Value::as_array);
        let traits = traits.into_iter().flatten().filter_map(Value::as_str);
        let behind = value.get("layers").and_then(Value::as_array);
        let behind = behind.into_iter().flatten().filter_map(Value::as_str);
        let rooms = value.get("rooms").and_then(Value::as_array);
        let room = |index: usize| rooms.and_then(|rooms| rooms.get(index)?.as_f64()).unwrap_or(0.0) as usize;
        Self {
            height: word("height"),
            base: word("base"),
            behind: behind.map(str::to_owned).collect(),
            shadeless: value.get("shadow").and_then(Value::as_bool) == Some(false),
            cutout: value.get("cutout").and_then(Value::as_bool).unwrap_or(false),
            hair: value.get("hair").and_then(Value::as_bool).unwrap_or(false),
            traits: traits.filter_map(flag).fold(0, |all, flag| all | flag.0),
            layers: Layers {
                verge: layer("verge", usual.verge),
                coat: layer("coat", usual.coat),
                scatter: layer("scatter", usual.scatter),
                sheen: layer("sheen", usual.sheen),
                brushed: layer("brushed", usual.brushed),
                ior: layer("ior", usual.ior),
            },
            rooms: [room(0), room(1)],
            texture: word("texture"),
            normal: word("normal"),
            arm: word("arm"),
            color: Vec3::new(side(0), side(1), side(2)),
            roughness: number("roughness", 0.7),
            metal: number("metal", 0.0),
            glow: number("glow", 0.0),
            subsurface: number("subsurface", 0.0).clamp(0.0, 1.0),
            tiles: number("tiles", 1.0),
            shader: word("shader"),
            values: value
                .get("values")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        }
    }

    pub fn is_tied(&self) -> bool {
        !self.base.is_empty() || !self.behind.is_empty()
    }

    pub fn traits(&self) -> MaterialFlags {
        MaterialFlags(self.traits)
    }

    pub fn visibility(&self) -> Visibility {
        let has = |flag| self.traits().contains(flag);
        if has(MaterialFlags::GLASS) {
            Visibility::Glass
        } else if has(MaterialFlags::VEIL) {
            Visibility::Veil
        } else if self.shadeless {
            Visibility::Shadowless
        } else {
            Visibility::Solid
        }
    }

    pub fn surfaces(&self) -> Surfaces {
        Surfaces {
            albedo: path(&self.texture),
            normal: path(&self.normal),
            arm: path(&self.arm),
            height: path(&self.height),
            cutout: self.cutout,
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
            flags: if self.subsurface > 0.0 {
                self.traits() | MaterialFlags::SKIN
            } else {
                self.traits()
            },
            scatter: if self.subsurface > 0.0 {
                self.subsurface * self.subsurface * WIDEST_SCATTER
            } else {
                self.layers.scatter.max(0.0)
            },
            verge: self.layers.verge,
            coat: self.layers.coat.clamp(0.0, 1.0),
            sheen: self.layers.sheen.clamp(0.0, 1.0),
            brushed: self.layers.brushed.clamp(-1.0, 1.0),
            hair: self.hair,
            ior: self.layers.ior.max(1.0),
            rooms: self.rooms[0]..self.rooms[1].max(self.rooms[0]),
            uv_scale: self.tiles.max(0.001),
            ..maps
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hair_is_said_in_the_file() {
        let worn = |value| Finish::read(&value).material(false).hair;
        assert!(worn(serde_json::json!({ "hair": true })));
        assert!(!worn(serde_json::json!({ "traits": ["cloth"] })));
    }

    #[test]
    fn a_short_file_gets_usual_values_and_maps_wait_until_loaded() {
        let value = serde_json::json!({ "texture": "a.jpg", "metal": 0.5 });
        let finish = Finish::read(&value);
        assert_eq!((finish.color, finish.tiles), (Vec3::ONE, 1.0));
        assert_eq!(finish.material(false).albedo, None);
        assert_eq!(finish.material(true).albedo.as_deref(), Some("a.jpg"));
        assert_eq!(finish.surfaces().normal, None);
        assert_eq!(finish.material(false).flags, Material::default().flags);
    }

    #[test]
    fn traits_and_layers_come_from_the_file_and_strange_names_are_left_out() {
        let finish = Finish::read(&serde_json::json!({
            "traits": ["foliage", "wet", "layered", 4], "cutout": true, "height": "h.png",
            "coat": 0.4, "verge": 0.2, "ior": 1.33, "rooms": [2, 5]
        }));
        let material = finish.material(true);
        assert_eq!(material.flags, MaterialFlags::FOLIAGE | MaterialFlags::WET);
        assert_eq!((material.coat, material.verge, material.ior), (0.4, 0.2, 1.33));
        assert!(material.cutout && material.height.as_deref() == Some("h.png"));
        assert_eq!(material.rooms, 2..5);
        assert_eq!(finish.material(false).height, None);
        assert_eq!(finish.visibility(), Visibility::Solid);
        let bird = Finish::read(&serde_json::json!({ "shadow": false, "traits": ["packed"] }));
        assert_eq!(bird.visibility(), Visibility::Shadowless);
        assert_eq!(bird.material(false).flags, MaterialFlags::PACKED);
    }

    #[test]
    fn every_trait_has_its_own_flag() {
        let mut all: Vec<_> = TRAITS
            .iter()
            .filter_map(|name| flag(name))
            .map(|flag| flag.0)
            .collect();
        let named = |name: &str| flag(name).map(|flag| flag.0);
        assert_eq!(named("tarmac"), Some(MaterialFlags::TARMAC.0));
        assert_eq!(named("sheer"), Some(MaterialFlags::SHEER.0));
        assert_eq!(named("lamp"), Some(MaterialFlags::LAMP.0));
        assert_eq!(named("portal"), Some(MaterialFlags::PORTAL.0));
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), TRAITS.len());
    }

    #[test]
    fn colors_above_one_and_ties_to_other_materials_are_kept() {
        let finish = Finish::read(&serde_json::json!({
            "color": [1.2, 1.0, 0.5], "base": "grass", "layers": ["rock", "mud"]
        }));
        assert!(finish.material(false).color[0] > 1.4);
        assert!(finish.is_tied() && finish.base == "grass");
        assert_eq!(finish.behind, ["rock", "mud"]);
    }

    #[test]
    fn wax_and_skin_let_light_through() {
        let finish = Finish::read(&serde_json::json!({ "subsurface": 0.5 }));
        let material = finish.material(false);
        assert_eq!(material.flags, MaterialFlags::SKIN);
        assert!((material.scatter - 0.005).abs() < 1e-6);
    }
}

use crate::finish::Finish;
use crate::settings::{materials, read};
use serde_json::Value;
use std::borrow::Cow;
use std::path::Path;
use std::sync::Once;
use thrust_gl::{Material, MaterialFlags};

const ALWAYS: MaterialFlags =
    MaterialFlags(MaterialFlags::TEXTURED.0 | MaterialFlags::FOLIAGE.0 | MaterialFlags::GILDED.0);

pub fn is_indoors(flags: MaterialFlags) -> bool {
    flags == MaterialFlags::INDOOR
}

pub fn wants_rooms(folder: &Path) -> bool {
    let settings = read(&folder.join("thrust.json")).unwrap_or_default();
    settings.get("rooms").and_then(Value::as_bool) == Some(true)
}

pub fn of(folder: &Path) -> MaterialFlags {
    if wants_rooms(folder) {
        return MaterialFlags::INDOOR;
    }
    let materials = materials(folder).into_iter();
    let needs = materials.map(|(_, value)| Finish::read(&value).material(true).needs());
    needs.fold(ALWAYS, |all, needs| all | needs)
}

pub fn fitting(material: &Material, flags: MaterialFlags) -> Cow<'_, Material> {
    if flags.contains(material.needs()) {
        return Cow::Borrowed(material);
    }
    static TOLD: Once = Once::new();
    TOLD.call_once(|| {
        eprintln!(
            "a material needs more than the traced light of this game was exported for and is drawn plainer"
        );
    });
    let mut plain = material.clone();
    plain.flags = MaterialFlags(plain.flags.0 & flags.0);
    if !flags.contains(MaterialFlags::COATED) {
        (plain.coat, plain.sheen, plain.brushed) = (0.0, 0.0, 0.0);
        (plain.hair, plain.eye) = (false, None);
    }
    Cow::Owned(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::rays::Rays;
    use crate::settings::Fineness;
    use std::sync::Arc;
    use thrust_asset::{AssetStore, save_png};
    use thrust_core::math::{Affine3A, Quat, Vec3};
    use thrust_gl::{Environment, Instance, Motion, SceneDesc, SceneMesh, View, Visibility};
    use thrust_play::Shape;
    use thrust_scene::{MaterialId, MeshId};

    #[test]
    fn a_house_is_prepared_for_rooms() {
        let folder = std::env::temp_dir().join(format!("thrust-rooms-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("thrust.json"), "{}").unwrap();
        assert!(!is_indoors(of(&folder)));
        std::fs::write(folder.join("thrust.json"), r#"{ "rooms": true }"#).unwrap();
        assert!(is_indoors(of(&folder)));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_game_is_prepared_for_the_traits_of_its_materials() {
        let folder = std::env::temp_dir().join(format!("thrust-needs-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("materials")).unwrap();
        assert_eq!(of(&folder), ALWAYS);
        let write =
            |name: &str, text: &str| std::fs::write(folder.join("materials").join(name), text).unwrap();
        write("sea.json", r#"{ "traits": ["sea", "wet"] }"#);
        write("car.json", r#"{ "coat": 0.5 }"#);
        let flags = of(&folder);
        for flag in [MaterialFlags::SEA, MaterialFlags::WET, MaterialFlags::COATED] {
            assert!(flags.contains(flag));
        }
        assert!(!flags.contains(MaterialFlags::GLASS));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_strange_material_is_drawn_plainer() {
        let strange = Material {
            flags: MaterialFlags::GLASS | MaterialFlags::FOLIAGE,
            coat: 1.0,
            ..Material::default()
        };
        assert!(matches!(fitting(&strange, MaterialFlags::ALL), Cow::Borrowed(_)));
        let plain = fitting(&strange, ALWAYS);
        assert_eq!((plain.flags, plain.coat), (MaterialFlags::FOLIAGE, 0.0));
        assert!(ALWAYS.contains(plain.needs()));
    }

    const SIZE: [u32; 2] = [640, 360];
    const WORN: [(&str, &str); 9] = [
        ("moss", r#"{ "traits": ["moss"] }"#),
        ("glass", r#"{ "traits": ["glass"] }"#),
        ("wax", r#"{ "traits": ["wax"], "glow": 0.5 }"#),
        ("paint", r#"{ "traits": ["paint", "weathered"] }"#),
        ("cloth", r#"{ "traits": ["cloth"], "sheen": 0.6 }"#),
        ("wet", r#"{ "traits": ["wet"], "color": [0.2, 0.4, 0.6] }"#),
        ("coat", r#"{ "coat": 1.0, "color": [0.8, 0.1, 0.1] }"#),
        ("lamp", r#"{ "traits": ["lamp"], "glow": 2.0 }"#),
        ("steel", r#"{ "metal": 1.0, "roughness": 0.2 }"#),
    ];

    fn scene(folder: &Path) -> SceneDesc {
        let named = materials(folder).into_iter();
        let worn = named.map(|(_, value)| Finish::read(&value).material(false));
        let instance = |mesh, at: [f32; 3], size: [f32; 3]| Instance {
            mesh,
            transform: Affine3A::from_scale_rotation_translation(size.into(), Quat::IDENTITY, at.into()),
            visibility: Visibility::Solid,
            motion: Motion::Still,
        };
        let count = WORN.len();
        let balls = (0..count).map(|index| {
            let [across, up] = [index % 3, index / 3].map(|side| side as f32 * 1.4);
            instance(MeshId(index), [across - 1.4, up + 0.7, -5.0], [1.0; 3])
        });
        let ground = instance(MeshId(count), [0.0, -0.5, -5.0], [30.0, 1.0, 30.0]);
        let shape = |index| if index < count { Shape::Ball } else { Shape::Box };
        SceneDesc {
            materials: worn.chain([Material::default()]).collect(),
            meshes: (0..=count)
                .map(|index| SceneMesh {
                    parts: vec![(MaterialId(index), crate::shapes::build(shape(index)))],
                    flexible: false,
                })
                .collect(),
            instances: balls.chain([ground]).collect(),
            ..SceneDesc::default()
        }
    }

    fn picture(folder: &Path, flags: MaterialFlags) -> Vec<u8> {
        let store = Arc::new(AssetStore::folder(folder, &folder.join("cache")));
        let begun = std::time::Instant::now();
        let mut rays = Rays::new(SIZE, Fineness::default(), &store, Vec::new(), flags).unwrap();
        println!(
            "{:x}: ready after {:.1} s",
            flags.0,
            begun.elapsed().as_secs_f32()
        );
        rays.load_scene(&scene(folder), &store).unwrap();
        for frame in 0..40 {
            let view = View {
                eye: Vec3::new(0.0, 2.0, 1.0),
                forward: Vec3::NEG_Z,
                vertical_fov: 1.0,
                time: frame as f32 / 60.0,
                delta: 1.0 / 60.0,
                reset: frame == 0,
                debug: 0,
            };
            rays.render(&view, &Environment::default()).unwrap();
        }
        rays.read_picture().unwrap()
    }

    #[test]
    #[ignore = "needs a graphics card with ray tracing and the shader compiler"]
    fn fewer_shaders_draw_the_same_picture() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cache/needs");
        std::fs::create_dir_all(folder.join("materials")).unwrap();
        for (name, text) in WORN {
            std::fs::write(folder.join(format!("materials/{name}.json")), text).unwrap();
        }
        let few = of(&folder);
        assert_ne!(few, MaterialFlags::ALL);
        let pictures = [MaterialFlags::ALL, few].map(|flags| picture(&folder, flags));
        for (name, pixels) in ["all", "few"].into_iter().zip(&pictures) {
            save_png(&folder.join(format!("{name}.png")), SIZE, pixels).unwrap();
        }
        let pairs = pictures[0].iter().zip(&pictures[1]);
        let away: Vec<_> = pairs.map(|(one, two)| one.abs_diff(*two)).collect();
        let mean = away.iter().map(|away| f64::from(*away)).sum::<f64>() / away.len() as f64;
        println!("mean {mean:.3}, most {:?}", away.iter().max());
        assert!(mean < 1.0, "{mean}");
    }
}

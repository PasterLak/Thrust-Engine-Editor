use crate::finish::Finish;
use crate::loader::{Loaded, Loader, PACK, Surfaces, Wanted};
use crate::session::Session;
use crate::settings::materials;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;
use thrust_core::{Error, Result};
use thrust_play::places::Places;

const PAUSE: Duration = Duration::from_millis(2);
const PICTURES: [&str; 5] = ["png", "jpg", "jpeg", "webp", "tga"];
const LIST: &str = "packed.txt";

fn ending(name: &str) -> String {
    let end = name.rsplit_once('.').map_or("", |(_, end)| end);
    end.to_ascii_lowercase()
}

fn moves(file: &Path) -> bool {
    let bytes = std::fs::read(file).unwrap_or_default();
    let has = |word: &[u8]| bytes.windows(word.len()).any(|part| part == word);
    has(b"\"skins\"") || has(b"\"animations\"")
}

fn take(loader: &mut Loader, packed: &mut BTreeSet<String>) {
    while loader.is_busy() {
        let Some((wanted, outcome)) = loader.take() else {
            std::thread::sleep(PAUSE);
            continue;
        };
        match (wanted, outcome) {
            (wanted, Err(error)) => eprintln!("{wanted:?}: {error}"),
            (Wanted::Model(name), Ok(Loaded::Model(model))) => {
                packed.insert(name);
                let maps = model.materials.iter().map(Surfaces::of);
                packed.extend(maps.flat_map(|used| used.maps().cloned().collect::<Vec<_>>()));
            }
            (Wanted::Surfaces(used), Ok(_)) => packed.extend(used.maps().cloned()),
            _ => {}
        }
    }
}

pub fn make(folder: &Path, session: Session) -> Result<()> {
    let mut loader = Loader::over(super::load(folder, session)?, &Places::of(folder).home("assets"))?;
    gather(&mut loader, folder)
}

fn gather(loader: &mut Loader, folder: &Path) -> Result<()> {
    let places = Places::of(folder);
    let assets = places.home("assets");
    let files = places.files("assets");
    let names: Vec<_> = files.iter().map(|file| places.id("assets", file)).collect();
    let mut packed = BTreeSet::new();
    for name in names
        .iter()
        .filter(|name| matches!(&*ending(name), "gltf" | "glb"))
    {
        loader.ask(Wanted::Model(name.clone()));
        if moves(&assets.join(name)) {
            loader.ask(Wanted::Rig(name.clone()));
        }
    }
    for (_, value) in materials(folder) {
        let used = Finish::read(&value).surfaces();
        if !used.plain() {
            loader.ask(Wanted::Surfaces(used));
        }
    }
    take(loader, &mut packed);
    let whole = packed.clone();
    for name in names.iter().filter(|name| PICTURES.contains(&&*ending(name))) {
        if !packed.contains(name) && !name.ends_with(".alpha.png") {
            let mask = assets.join(name).with_extension("alpha.png");
            for cutout in std::iter::once(false).chain(mask.is_file().then_some(true)) {
                loader.ask(Wanted::Surfaces(Surfaces {
                    albedo: Some(name.clone()),
                    cutout,
                    ..Surfaces::default()
                }));
            }
        }
    }
    take(loader, &mut packed);
    for name in names.iter().filter(|name| ending(name) == "scatter") {
        loader.ask(Wanted::Field(name.clone()));
    }
    while loader.is_busy() {
        let Some((_, outcome)) = loader.take() else {
            std::thread::sleep(PAUSE);
            continue;
        };
        if let Ok(Loaded::Field(field)) = outcome {
            for level in 1..crate::coarse::LEVELS {
                loader.ask(Wanted::Model(crate::coarse::name(&field.model, level)));
            }
        }
    }
    loader.store.export(&folder.join(PACK))?;
    let list: String = whole.iter().map(|name| format!("{name}\n")).collect();
    let place = folder.join(LIST);
    std::fs::write(&place, list).map_err(Error::wrap("stage.ready", place.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_asset::{TextureJob, TextureKind, load_texture};

    #[test]
    fn a_game_reads_its_pictures_from_the_pack_when_the_files_are_gone() {
        let folder = std::env::temp_dir().join(format!("thrust-pack-{}", std::process::id()));
        let assets = folder.join("assets");
        std::fs::create_dir_all(&assets).unwrap();
        let mut loader = Loader::new(&assets, &folder.join("cache")).unwrap();
        thrust_asset::save_png(&assets.join("sign.png"), [8, 8], &[200; 256]).unwrap();
        thrust_asset::save_png(&assets.join("sign.alpha.png"), [8, 8], &[90; 256]).unwrap();
        gather(&mut loader, folder.as_path()).unwrap();
        std::fs::remove_dir_all(&assets).unwrap();
        let loader = Loader::new(&assets, &folder.join("none")).unwrap();
        for kind in [TextureKind::Color, TextureKind::ColorCutout] {
            let path = String::from("sign.png");
            load_texture(&TextureJob { path, kind }, &loader.store, 64).unwrap();
        }
        assert!(!folder.join("none").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn glb(picture: &[u8]) -> Vec<u8> {
        let points = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let mut data: Vec<u8> = points
            .iter()
            .flatten()
            .flat_map(|side| side.to_le_bytes())
            .collect();
        data.extend_from_slice(picture);
        data.resize(data.len().next_multiple_of(4), 0);
        let mut text = serde_json::json!({
            "asset": { "version": "2.0" }, "scene": 0, "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }], "buffers": [{ "byteLength": data.len() }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "material": 0 }] }],
            "bufferViews": [
                { "buffer": 0, "byteLength": 36 },
                { "buffer": 0, "byteOffset": 36, "byteLength": picture.len() }
            ],
            "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0, 0, 0], "max": [1, 1, 0] }],
            "images": [{ "bufferView": 1, "mimeType": "image/png" }], "textures": [{ "source": 0 }],
            "materials": [{ "pbrMetallicRoughness": {
                "baseColorTexture": { "index": 0 }, "baseColorFactor": [0.5, 0.25, 1.0, 1.0] } }]
        })
        .to_string()
        .into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut file = b"glTF".to_vec();
        let whole = 12 + 8 + text.len() + 8 + data.len();
        for number in [2, whole as u32, text.len() as u32, 0x4E4F_534A] {
            file.extend(number.to_le_bytes());
        }
        file.extend(text);
        for number in [data.len() as u32, 0x004E_4942] {
            file.extend(number.to_le_bytes());
        }
        file.extend(data);
        file
    }

    #[test]
    fn a_model_in_one_file_brings_its_picture_into_the_pack() {
        let folder = std::env::temp_dir().join(format!("thrust-glb-{}", std::process::id()));
        let assets = folder.join("assets");
        std::fs::create_dir_all(&assets).unwrap();
        let sign = folder.join("sign.png");
        thrust_asset::save_png(&sign, [8, 8], &[200; 256]).unwrap();
        std::fs::write(assets.join("sign.glb"), glb(&std::fs::read(&sign).unwrap())).unwrap();
        let mut loader = Loader::new(&assets, &folder.join("cache")).unwrap();
        gather(&mut loader, folder.as_path()).unwrap();
        drop(loader);
        std::fs::remove_dir_all(&assets).unwrap();
        let loader = Loader::new(&assets, &folder.join("none")).unwrap();
        let model = crate::coarse::load(&loader.store, "sign.glb").unwrap();
        let source = &model.materials[0];
        assert_eq!(source.color, [0.5, 0.25, 1.0]);
        let path = source.albedo.clone().unwrap();
        let kind = TextureKind::Color;
        let picture = load_texture(&TextureJob { path, kind }, &loader.store, 64).unwrap();
        assert_eq!(picture.source, [8, 8]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

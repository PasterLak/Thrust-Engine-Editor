use super::below;
use crate::finish::Finish;
use crate::loader::{Loaded, Loader, PACK, Surfaces, Wanted};
use crate::session::Session;
use crate::settings::materials;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;
use thrust_core::{Error, Result};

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
    let mut loader = Loader::over(super::load(folder, session)?, &folder.join("assets"))?;
    gather(&mut loader, folder)
}

fn gather(loader: &mut Loader, folder: &Path) -> Result<()> {
    let assets = folder.join("assets");
    let mut files = Vec::new();
    below(&assets, &mut files);
    let names = files.iter().filter_map(|file| file.strip_prefix(&assets).ok());
    let names: Vec<_> = names
        .map(|name| name.to_string_lossy().replace('\\', "/"))
        .collect();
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
}

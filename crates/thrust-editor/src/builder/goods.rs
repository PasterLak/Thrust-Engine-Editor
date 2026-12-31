use crate::library::needs;
use crate::palette::{is_model, is_picture};
use serde_json::Value;
use std::collections::HashSet;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use thrust_play::language::FOLDER;
use thrust_play::places::{Found, Places};
use thrust_play_build::blocks::packs;
use thrust_wire::{number, text};

const PACK: &str = "assets.pack";
const MOST_KEPT: u64 = 4;
const ROOM_KEPT: u64 = 64 << 20;
const KINDS: [&str; 7] = [
    "scenes",
    "materials",
    "prefabs",
    "scripts",
    "shaders",
    "rules",
    "minds",
];
const THANKS: [&str; 7] = [
    "license",
    "licence",
    "credits",
    "notice",
    "copying",
    "attribution",
    "sources",
];
const QUOTES: [char; 3] = ['"', '\'', '`'];
const HOLES: [char; 4] = ['{', '%', '$', '#'];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Care {
    Packed,
    Ready,
    Plain,
}

impl Care {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Packed, "packed"),
        (Self::Ready, "ready"),
        (Self::Plain, "plain"),
    ];

    pub fn read(own: &Value) -> Self {
        let name = text(own, "files");
        let known = Self::ALL.iter().find(|(_, own)| *own == name);
        known.map_or(Self::Packed, |(care, _)| *care)
    }
}

pub struct Wish {
    pub only_used: bool,
    pub care: Care,
    pub side: u32,
    pub icon: String,
}

impl Wish {
    pub fn read(settings: &Value) -> Self {
        let blank = Value::Null;
        let own = settings.get("export").unwrap_or(&blank);
        Self {
            only_used: own.get("only_used").and_then(Value::as_bool) != Some(false),
            care: Care::read(own),
            side: number(own, "side") as u32,
            icon: text(own, "icon").to_owned(),
        }
    }
}

fn words(root: &Path, kinds: &[&str]) -> Result<String> {
    let mut all = String::new();
    let census = Places::of(root).census();
    let own = |file: &&Found| kinds.contains(&file.kind) || packs::is_pack(&file.path);
    for file in census.files.iter().filter(own) {
        all.push_str(&String::from_utf8_lossy(&std::fs::read(&file.path)?));
        all.push('\n');
    }
    Ok(all)
}

pub fn assets(root: &Path) -> Vec<String> {
    let places = Places::of(root);
    let files = places.files("assets");
    files.iter().map(|path| places.id("assets", path)).collect()
}

fn is_near(words: &str, id: &str) -> bool {
    let folder = id.rsplit_once('/').map_or("", |(folder, _)| folder);
    !folder.ends_with("..") && words.contains(&format!("{folder}/"))
}

fn wanted(root: &Path) -> Result<Vec<String>> {
    let named: HashSet<_> = used(root)?.into_iter().collect();
    let words = words(root, &KINDS)?;
    let mut all = assets(root);
    all.retain(|id| !id.starts_with("../") || named.contains(id) || is_near(&words, id));
    Ok(all)
}

fn strewn(path: &Path) -> Option<String> {
    let mut line = String::new();
    std::io::BufRead::read_line(
        &mut std::io::BufReader::new(std::fs::File::open(path).ok()?),
        &mut line,
    )
    .ok()?;
    let head: Value = serde_json::from_str(&line).ok()?;
    head.get("model")?.as_str().map(str::to_owned)
}

fn mask_of(path: &str) -> Option<String> {
    let (stem, _) = path.rsplit_once('.').filter(|_| is_picture(path))?;
    Some(format!("{stem}.alpha.png"))
}

fn pieces(scripts: &str, all: &[String]) -> (Vec<String>, Vec<String>) {
    let ends: HashSet<_> = all
        .iter()
        .filter_map(|path| path.rsplit_once('.'))
        .map(|(_, end)| end)
        .collect();
    let (mut starts, mut endings) = (Vec::new(), Vec::new());
    for line in scripts.lines() {
        for word in line.split(QUOTES).skip(1) {
            let hole = word.find(HOLES);
            let start = &word[..hole.unwrap_or(word.len())];
            if start.contains('/') && !start.contains(' ') {
                starts.push(start.to_owned());
            }
            let end = word.rsplit_once('.');
            if let Some((before, end)) = end
                && ends.contains(end)
                && (before.is_empty() || hole.is_some() && !start.contains('/'))
            {
                endings.push(format!(".{end}"));
            }
        }
    }
    (starts, endings)
}

fn is_thanks(path: &str) -> bool {
    let is_text = |name: &str| {
        name.rsplit_once('.')
            .is_none_or(|(_, end)| ["txt", "md", "license", "pdf"].contains(&end))
    };
    let path = path.to_lowercase();
    let name = path.rsplit('/').next().unwrap_or(&path);
    is_text(name)
        && path
            .split('/')
            .any(|part| THANKS.iter().any(|word| part.starts_with(word)))
}

pub fn used(root: &Path) -> Result<Vec<String>> {
    let (mut all, words_of_scripts) = (assets(root), words(root, &["scripts"])?);
    let words = words(root, &KINDS)?;
    let assets = Places::of(root).home("assets");
    let named = |path: &&String| {
        let mut places = words.match_indices(path.as_str());
        places.any(|(at, _)| words[..at].ends_with(QUOTES))
    };
    let (starts, endings) = pieces(&words_of_scripts, &all);
    let made = |path: &String| {
        starts
            .iter()
            .any(|start| !all.contains(start) && path.starts_with(start.as_str()))
            || endings.iter().any(|end| path.ends_with(end.as_str()))
    };
    let spoken = |path: &str| path.split_once('/').is_some_and(|(top, _)| top == FOLDER);
    let mut keep: HashSet<String> = all
        .iter()
        .filter(|path| {
            named(path) || made(path) || spoken(path) || is_thanks(path) || packs::is_pack(Path::new(path))
        })
        .cloned()
        .collect();
    let fields = keep.iter().filter(|path| path.ends_with(".scatter"));
    let strewn: Vec<_> = fields.filter_map(|path| strewn(&assets.join(path))).collect();
    keep.extend(strewn);
    let models: Vec<_> = keep.iter().filter(|path| is_model(path)).cloned().collect();
    for model in models {
        let folder = model.rsplit_once('/').map_or("", |(folder, _)| folder);
        for need in needs(&assets.join(&model)) {
            keep.insert(if folder.is_empty() {
                need
            } else {
                format!("{folder}/{need}")
            });
        }
    }
    let masks: Vec<_> = keep.iter().filter_map(|path| mask_of(path)).collect();
    keep.extend(masks);
    all.retain(|path| keep.contains(path));
    Ok(all)
}

fn side_of(settings: &Value, path: &str, most: u32) -> u32 {
    let imports = settings.get("imports").and_then(Value::as_object);
    let own = imports.and_then(|imports| {
        let masked = |(name, own): (&String, _)| (mask_of(name).as_deref() == Some(path)).then_some(own);
        imports.get(path).or_else(|| imports.iter().find_map(masked))
    });
    let own = own.map_or(0, |own| number(own, "side") as u32);
    match (own, most) {
        (0, most) => most,
        (own, 0) => own,
        (own, most) => own.min(most),
    }
}

fn put(from: &Path, to: &Path, side: u32) -> Result<()> {
    std::fs::create_dir_all(to.parent().unwrap_or(to))?;
    let small = |from: &Path| image::image_dimensions(from).is_ok_and(|(wide, high)| wide.max(high) <= side);
    if side == 0 || !is_picture(&from.to_string_lossy()) || small(from) {
        std::fs::copy(from, to)?;
        let changed = std::fs::metadata(from)?.modified()?;
        let file = std::fs::File::options().write(true).open(to);
        let _ = file.and_then(|file| file.set_modified(changed));
        return Ok(());
    }
    let picture = image::open(from).map_err(Error::other)?;
    let picture = picture.resize(side, side, image::imageops::FilterType::Triangle);
    let end = from
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if end == "png" {
        return picture.save(to).map_err(Error::other);
    }
    let mut file = std::io::BufWriter::new(std::fs::File::create(to)?);
    let coder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 92);
    picture.to_rgb8().write_with_encoder(coder).map_err(Error::other)
}

pub fn deliver(root: &Path, data: &Path, settings: &Value) -> Result<Vec<String>> {
    let wish = Wish::read(settings);
    let (from, to) = (Places::with(root, settings), Places::with(data, settings));
    std::fs::create_dir_all(to.home("assets"))?;
    let goods = if wish.only_used {
        used(root)?
    } else {
        wanted(root)?
    };
    let taken: HashSet<_> = goods.iter().collect();
    let mut left = assets(root);
    left.retain(|path| !path.starts_with("../") && !taken.contains(path));
    let work = |path: &String| -> thrust_core::Result<()> {
        let side = side_of(settings, path, wish.side);
        put(&from.path("assets", path), &to.path("assets", path), side)
            .map_err(thrust_core::Error::wrap("editor.export", path))
    };
    thrust_core::parallel::map(&goods, work).map_err(|error| Error::other(error.message))?;
    Ok(left)
}

fn drop_packed(root: &Path, data: &Path) -> Result<()> {
    let list = data.join("packed.txt");
    let text = std::fs::read_to_string(&list)?;
    std::fs::remove_file(&list)?;
    let words = words(root, &["scenes", "prefabs", "scripts"])?;
    let assets = Places::of(data).home("assets");
    let mut gone = HashSet::new();
    for name in text.lines() {
        if is_model(name) {
            let folder = name
                .rsplit_once('/')
                .map_or(String::new(), |(folder, _)| format!("{folder}/"));
            let needs = needs(&assets.join(name)).into_iter();
            gone.extend(
                needs
                    .map(|need| format!("{folder}{need}"))
                    .filter(|need| !is_picture(need)),
            );
            gone.insert(name.to_owned());
        } else if !words.contains(name) {
            gone.insert(name.to_owned());
            gone.extend(mask_of(name));
        }
    }
    for path in gone
        .iter()
        .map(|name| assets.join(name))
        .filter(|path| path.is_file())
    {
        std::fs::remove_file(path)?;
    }
    if assets.is_dir() {
        drop_empty(&assets)?;
    }
    Ok(())
}

fn drop_empty(folder: &Path) -> Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            drop_empty(&entry.path())?;
        }
    }
    if std::fs::read_dir(folder)?.next().is_none() {
        std::fs::remove_dir(folder)?;
    }
    Ok(())
}

fn drop_cache(data: &Path) -> Result<()> {
    let cache = data.join("cache");
    if cache.is_dir() {
        std::fs::remove_dir_all(cache)?;
    }
    Ok(())
}

pub fn clear(data: &Path) -> Result<()> {
    drop_cache(data)?;
    for name in [PACK, "packed.txt"] {
        if data.join(name).is_file() {
            std::fs::remove_file(data.join(name))?;
        }
    }
    Ok(())
}

fn weighs_more(folder: &Path, most: u64) -> bool {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let sizes = files.filter_map(|file| Some(file.metadata().ok()?.len()));
    sizes.sum::<u64>() > most
}

pub fn pack(program: &Path, root: &Path, data: &Path, words: &[&str]) -> thrust_core::Result<String> {
    let wrap = || thrust_core::Error::wrap::<Error>("editor.ready", data.display());
    let kept = super::place::work(root).join("cooked");
    let cache = data.join("cache");
    if kept.is_dir() && !cache.exists() {
        let _ = std::fs::rename(&kept, &cache);
    }
    let told = order(program, &[&["--pack-all"], words].concat()).inspect_err(|_| {
        let _ = clear(data);
    })?;
    drop_packed(root, data).map_err(wrap())?;
    let packed = std::fs::metadata(data.join(PACK)).map_or(0, |file| file.len());
    let most = packed * MOST_KEPT + ROOM_KEPT;
    if !weighs_more(&cache, most) {
        let _ = std::fs::rename(&cache, &kept);
    }
    drop_cache(data).map_err(wrap())?;
    Ok(told)
}

pub fn prepare(program: &Path) -> thrust_core::Result<String> {
    order(program, &["--pack-assets"])
}

fn order(program: &Path, words: &[&str]) -> thrust_core::Result<String> {
    let mut command = std::process::Command::new(program);
    command
        .args(words)
        .current_dir(program.parent().unwrap_or(Path::new(".")));
    let done = super::quiet(&mut command)
        .output()
        .map_err(thrust_core::Error::wrap("editor.ready", program.display()))?;
    let text = String::from_utf8_lossy(&done.stderr).trim().to_owned();
    if done.status.success() {
        return Ok(text);
    }
    Err(thrust_core::Error::new("editor.ready", text))
}

pub fn signs(root: &Path, wish: &Wish) -> Result<Vec<(u32, Vec<u8>)>> {
    let picture = image::open(Places::of(root).path("assets", &wish.icon)).map_err(Error::other)?;
    let mut pictures = Vec::new();
    for side in super::badge::SIDES {
        let own = picture.resize(side, side, image::imageops::FilterType::Lanczos3);
        let mut whole = image::RgbaImage::new(side, side);
        let own = own.to_rgba8();
        let (x, y) = ((side - own.width()) / 2, (side - own.height()) / 2);
        image::imageops::replace(&mut whole, &own, x.into(), y.into());
        let mut bytes = std::io::Cursor::new(Vec::new());
        whole
            .write_to(&mut bytes, image::ImageFormat::Png)
            .map_err(Error::other)?;
        pictures.push((side, bytes.into_inner()));
    }
    Ok(pictures)
}

pub fn icon(root: &Path, wish: &Wish, to: &Path) -> Result<Option<PathBuf>> {
    if wish.icon.is_empty() {
        return Ok(None);
    }
    std::fs::create_dir_all(to.parent().unwrap_or(to))?;
    std::fs::write(to, super::badge::resource(&signs(root, wish)?))?;
    std::path::absolute(to).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn files(folder: &Path, own: &str, found: &mut Vec<String>) -> Result<()> {
        if !folder.is_dir() {
            return Ok(());
        }
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if own.is_empty() {
                name
            } else {
                format!("{own}/{name}")
            };
            if entry.file_type()?.is_dir() {
                files(&entry.path(), &path, found)?;
            } else {
                found.push(path);
            }
        }
        Ok(())
    }

    #[test]
    fn only_what_is_named_is_delivered_and_large_pictures_shrink() {
        let root = std::env::temp_dir().join(format!("thrust-goods-{}", std::process::id()));
        for folder in [
            "assets/models/lamp",
            "assets/textures",
            "assets/languages",
            "scenes",
            "scripts",
        ] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
        write(
            "assets/models/lamp/lamp.gltf",
            r#"{ "buffers": [{ "uri": "lamp.bin" }] }"#,
        );
        write("assets/models/lamp/lamp.bin", "x");
        write("assets/models/lamp/notes.txt", "x");
        write("assets/models/lamp/LICENSE.txt", "x");
        write("assets/languages/de.txt", "Start = Los");
        write(
            "scenes/main.scene.json",
            r#"{ "model": "models/lamp/lamp.gltf" }"#,
        );
        write(
            "scripts/a.lua",
            "local other = 'textures/wall.png' -- textures/old.png",
        );
        let picture = image::RgbImage::new(64, 32);
        for name in ["wall", "wall.alpha", "old", "old.alpha"] {
            picture
                .save(root.join(format!("assets/textures/{name}.png")))
                .unwrap();
        }
        let settings = json!({
            "export": { "only_used": true, "side": 48 },
            "imports": { "textures/wall.png": { "side": 16 } },
        });
        let data = root.join("data");
        let left = deliver(&root, &data, &settings).unwrap();
        let unused = [
            "models/lamp/notes.txt",
            "textures/old.alpha.png",
            "textures/old.png",
        ];
        assert_eq!(left, unused);
        let mut found = Vec::new();
        files(&data.join("assets"), "", &mut found).unwrap();
        found.sort();
        assert_eq!(
            found,
            [
                "languages/de.txt",
                "models/lamp/LICENSE.txt",
                "models/lamp/lamp.bin",
                "models/lamp/lamp.gltf",
                "textures/wall.alpha.png",
                "textures/wall.png"
            ]
        );
        for name in ["wall", "wall.alpha"] {
            let size = image::image_dimensions(data.join(format!("assets/textures/{name}.png"))).unwrap();
            assert_eq!(size, (16, 8));
        }
        for (script, kept) in [
            ("local a = 'textures/' .. name", true),
            ("local a = `textures/o{index}.png`", true),
            ("local a = name .. '.png'", true),
            ("local a = 'textures/w%d.png'", false),
        ] {
            write("scripts/b.lua", script);
            let used = used(&root).unwrap();
            assert_eq!(used.contains(&String::from("textures/old.png")), kept, "{script}");
        }
        write("scripts/b.lua", "");
        deliver(&root, &data, &json!({ "export": { "only_used": false } })).unwrap();
        let size = image::image_dimensions(data.join("assets/textures/old.png")).unwrap();
        assert_eq!(size, (64, 32));
        let list = "models/lamp/lamp.gltf\ntextures/wall.png\ntextures/old.png\n";
        std::fs::write(data.join("packed.txt"), list).unwrap();
        write("scenes/main.scene.json", r#"{ "picture": "textures/old.png" }"#);
        write("scripts/a.lua", "");
        drop_packed(&root, &data).unwrap();
        let mut found = Vec::new();
        files(&data.join("assets"), "", &mut found).unwrap();
        found.sort();
        assert_eq!(
            found,
            [
                "languages/de.txt",
                "models/lamp/LICENSE.txt",
                "models/lamp/notes.txt",
                "textures/old.alpha.png",
                "textures/old.png"
            ]
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

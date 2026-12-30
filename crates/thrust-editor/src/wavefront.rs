use crate::palette::is_picture;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use thrust_core::math::{Vec2, Vec3};
use thrust_core::{Error, Result};

type Corner = [Option<usize>; 3];

#[derive(Default)]
struct Piece {
    vertices: Vec<(Vec3, Vec3, Vec2)>,
    indices: Vec<u32>,
    known: HashMap<(Corner, u32), u32>,
    soft: Vec<(u32, u32, usize)>,
}

#[derive(Default)]
struct Paint {
    color: Option<[f32; 3]>,
    picture: Option<PathBuf>,
}

pub fn is_wavefront(path: &str) -> bool {
    path.to_lowercase().ends_with(".obj")
}

fn floats<const COUNT: usize>(words: &str) -> Option<[f32; COUNT]> {
    let mut found = [0.0; COUNT];
    let mut words = words.split_whitespace();
    for place in &mut found {
        *place = words
            .next()?
            .parse()
            .ok()
            .filter(|value: &f32| value.is_finite())?;
    }
    Some(found)
}

fn place(word: &str, count: usize) -> Option<usize> {
    let number: i64 = word.parse().ok()?;
    let index = if number < 0 {
        count as i64 + number
    } else {
        number - 1
    };
    usize::try_from(index).ok().filter(|index| *index < count)
}

fn read(text: &str) -> std::result::Result<BTreeMap<String, Piece>, String> {
    let (mut spots, mut sides, mut marks) = (Vec::new(), Vec::new(), Vec::new());
    let mut pieces: BTreeMap<String, Piece> = BTreeMap::new();
    let (mut paint, mut group, mut faces) = (String::new(), 0u32, 0u32);
    let text = text.replace("\\\r\n", " ").replace("\\\n", " ");
    for (number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let bad = || format!("line {}: `{line}`", number + 1);
        match word {
            "v" => spots.push(Vec3::from(floats::<3>(rest).ok_or_else(bad)?)),
            "vn" => sides.push(Vec3::from(floats::<3>(rest).ok_or_else(bad)?)),
            "vt" => {
                let [u, v] = floats::<2>(rest)
                    .or_else(|| floats::<1>(rest).map(|[u]| [u, 0.0]))
                    .ok_or_else(bad)?;
                marks.push(Vec2::new(u, 1.0 - v));
            }
            "usemtl" => paint = rest.trim().to_owned(),
            "s" => group = rest.trim().parse().unwrap_or(0),
            "f" => {
                faces += 1;
                let mut corners: Vec<Corner> = Vec::new();
                for corner in rest.split_whitespace() {
                    let mut parts = corner.split('/');
                    let mut next = |count: usize| match parts.next() {
                        None | Some("") => Ok(None),
                        Some(word) => place(word, count).map(Some).ok_or_else(bad),
                    };
                    let own = [next(spots.len())?, next(marks.len())?, next(sides.len())?];
                    if own[0].is_none() {
                        return Err(bad());
                    }
                    corners.push(own);
                }
                if corners.len() < 3 {
                    return Err(bad());
                }
                let spot = |corner: &Corner| corner[0].map_or(Vec3::ZERO, |index| spots[index]);
                let whole = (1..corners.len() - 1).map(|index| {
                    let (a, b, c) = (
                        spot(&corners[0]),
                        spot(&corners[index]),
                        spot(&corners[index + 1]),
                    );
                    (b - a).cross(c - a)
                });
                let flat = whole.sum::<Vec3>();
                let piece = pieces.entry(paint.clone()).or_default();
                let mut own = Vec::new();
                for corner in &corners {
                    let side = corner[2].map(|index| sides[index].normalize_or(Vec3::Y));
                    let share = if side.is_some() || group > 0 { 0 } else { faces };
                    let share = if side.is_none() && group > 0 {
                        u32::MAX - group
                    } else {
                        share
                    };
                    let fresh = piece.vertices.len() as u32;
                    let index = *piece.known.entry((*corner, share)).or_insert(fresh);
                    if index == fresh {
                        let mark = corner[1].map(|index| marks[index]);
                        let at = spot(corner);
                        let mark = mark.unwrap_or(Vec2::new(at.x + at.z, at.y));
                        piece.vertices.push((at, side.unwrap_or(flat), mark));
                        if side.is_none() && group > 0 {
                            piece.soft.push((index, group, corner[0].unwrap_or(0)));
                        }
                    } else if side.is_none() {
                        piece.vertices[index as usize].1 += flat;
                    }
                    own.push(index);
                }
                for index in 1..own.len() - 1 {
                    piece.indices.extend([own[0], own[index], own[index + 1]]);
                }
            }
            _ => {}
        }
    }
    let mut shared: HashMap<(u32, usize), Vec3> = HashMap::new();
    for piece in pieces.values() {
        for (index, group, spot) in &piece.soft {
            *shared.entry((*group, *spot)).or_default() += piece.vertices[*index as usize].1;
        }
    }
    for piece in pieces.values_mut() {
        for (index, group, spot) in &piece.soft {
            piece.vertices[*index as usize].1 = shared[&(*group, *spot)];
        }
        for vertex in &mut piece.vertices {
            vertex.1 = vertex.1.normalize_or(Vec3::Y);
        }
    }
    Ok(pieces)
}

fn file_of(words: &str, folder: &Path) -> Option<PathBuf> {
    let words = words.trim();
    let name = if words.starts_with('-') {
        words.split_whitespace().last()?
    } else {
        words
    };
    let name = name.replace('\\', "/");
    let own = folder.join(&name);
    let beside = || folder.join(name.rsplit('/').next().unwrap_or_default());
    let inside = !name.contains("..") && !name.contains(':') && !name.starts_with('/');
    let found = if inside && own.is_file() { own } else { beside() };
    found.is_file().then_some(found)
}

fn paints(text: &str, folder: &Path) -> HashMap<String, Paint> {
    let mut found: HashMap<String, Paint> = HashMap::new();
    for line in text.lines().filter_map(|line| line.trim().strip_prefix("mtllib")) {
        let Some(file) = file_of(line, folder) else {
            continue;
        };
        let text = std::fs::read(file).unwrap_or_default();
        let mut own = String::new();
        for line in String::from_utf8_lossy(&text).lines().map(str::trim) {
            let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            match word {
                "newmtl" => rest.trim().clone_into(&mut own),
                "Kd" => found.entry(own.clone()).or_default().color = floats::<3>(rest),
                "map_Kd" => {
                    let picture = file_of(rest, folder);
                    found.entry(own.clone()).or_default().picture =
                        picture.filter(|path| is_picture(&path.to_string_lossy()));
                }
                _ => {}
            }
        }
    }
    found
}

pub fn convert(file: &Path, folder: &Path, stem: &str) -> Result<String> {
    let failed = || Error::wrap::<std::io::Error>("editor.import", file.display());
    let text = std::fs::read(file).map_err(failed())?;
    let text = String::from_utf8_lossy(&text);
    let wrong = |error: String| Error::new("editor.import", format!("{}: {error}", file.display()));
    let pieces = read(&text).map_err(wrong)?;
    if pieces.is_empty() {
        return Err(wrong("no surfaces inside".into()));
    }
    let paints = paints(&text, file.parent().unwrap_or(file));
    std::fs::create_dir_all(folder).map_err(failed())?;
    let mut bytes: Vec<u8> = Vec::new();
    let (mut views, mut accessors, mut parts): (Vec<Value>, Vec<Value>, Vec<Value>) = Default::default();
    let (mut materials, mut images, mut textures): (Vec<Value>, Vec<Value>, Vec<Value>) = Default::default();
    let mut put = |data: Vec<u8>, mut accessor: Value| {
        views.push(json!({"buffer": 0, "byteOffset": bytes.len(), "byteLength": data.len()}));
        bytes.extend(data);
        accessor["bufferView"] = json!(views.len() - 1);
        accessors.push(accessor);
        accessors.len() - 1
    };
    for (name, piece) in &pieces {
        let count = piece.vertices.len();
        let spots = piece.vertices.iter().map(|vertex| vertex.0);
        let least = spots.clone().fold(Vec3::INFINITY, Vec3::min).to_array();
        let most = spots.clone().fold(Vec3::NEG_INFINITY, Vec3::max).to_array();
        let raw = |values: Vec<f32>| values.into_iter().flat_map(f32::to_le_bytes).collect();
        let place = put(
            raw(spots.flat_map(|spot| spot.to_array()).collect()),
            json!({"componentType": 5126, "count": count, "type": "VEC3", "min": least, "max": most}),
        );
        let sides = piece.vertices.iter().flat_map(|vertex| vertex.1.to_array());
        let side = put(
            raw(sides.collect()),
            json!({"componentType": 5126, "count": count, "type": "VEC3"}),
        );
        let marks = piece.vertices.iter().flat_map(|vertex| vertex.2.to_array());
        let mark = put(
            raw(marks.collect()),
            json!({"componentType": 5126, "count": count, "type": "VEC2"}),
        );
        let order = piece.indices.iter().flat_map(|index| index.to_le_bytes());
        let order = put(
            order.collect(),
            json!({"componentType": 5125, "count": piece.indices.len(), "type": "SCALAR"}),
        );
        let paint = paints.get(name);
        let color = paint.and_then(|paint| paint.color).unwrap_or([0.8; 3]);
        let picture = match paint.and_then(|paint| paint.picture.as_ref()) {
            Some(picture) => {
                let name = picture.file_name().unwrap_or_default().to_string_lossy();
                std::fs::copy(picture, folder.join(&*name)).map_err(failed())?;
                name.into_owned()
            }
            None => {
                let name = format!("{stem}-{}.png", images.len() + 1);
                let color = color.map(|side| (side.clamp(0.0, 1.0) * 255.0).round() as u8);
                image::RgbImage::from_pixel(4, 4, image::Rgb(color))
                    .save(folder.join(&name))
                    .map_err(|error| wrong(error.to_string()))?;
                name
            }
        };
        images.push(json!({"uri": picture.replace(' ', "%20")}));
        textures.push(json!({"source": images.len() - 1}));
        let surface = json!({
            "metallicFactor": 0.0, "roughnessFactor": 0.8, "baseColorTexture": {"index": images.len() - 1},
        });
        materials.push(json!({"name": name, "pbrMetallicRoughness": surface}));
        parts.push(json!({
            "attributes": {"POSITION": place, "NORMAL": side, "TEXCOORD_0": mark},
            "indices": order, "material": materials.len() - 1,
        }));
    }
    let data = format!("{stem}.bin");
    let whole = json!({
        "asset": {"version": "2.0", "generator": "ThrustEditor"},
        "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0, "name": stem}],
        "meshes": [{"primitives": parts}], "materials": materials, "accessors": accessors,
        "bufferViews": views, "images": images, "textures": textures,
        "buffers": [{"uri": data.replace(' ', "%20"), "byteLength": bytes.len()}],
    });
    std::fs::write(folder.join(&data), bytes).map_err(failed())?;
    let name = format!("{stem}.gltf");
    std::fs::write(folder.join(&name), whole.to_string()).map_err(failed())?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARES: &str = "mtllib my box.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 1 0 -1\nv 1 1 -1\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nusemtl red\nf 1/1 2/2 3/3 4/4\nusemtl wood\nf -5/1 -2/2 -1/3 -4/4\n";

    #[test]
    fn faces_become_triangles_and_edges_stay_sharp() {
        let pieces = read(SQUARES).unwrap();
        assert_eq!(pieces["red"].indices, [0, 1, 2, 0, 2, 3]);
        assert!(pieces["red"].vertices.iter().all(|vertex| vertex.1 == Vec3::Z));
        assert!(pieces["wood"].vertices.iter().all(|vertex| vertex.1 == Vec3::X));
        assert_eq!(pieces["red"].vertices[0].2, Vec2::new(0.0, 1.0));
    }

    #[test]
    fn smooth_groups_share_a_side_across_materials() {
        let pieces = read(&SQUARES.replace("usemtl red", "s 1\nusemtl red")).unwrap();
        let shared = Vec3::new(1.0, 0.0, 1.0).normalize();
        assert!(pieces["red"].vertices[1].1.distance(shared) < 1e-5);
        assert!(pieces["wood"].vertices[0].1.distance(shared) < 1e-5);
        assert!(pieces["red"].vertices[0].1.distance(Vec3::Z) < 1e-5);
    }

    #[test]
    fn broken_files_name_the_line() {
        assert!(read("v 0 0 0\nf 1 2 3").err().unwrap().contains("line 2"));
        assert!(read("v 0 0 zero").err().unwrap().contains("line 1"));
        assert!(read("v 0 0 0\nv 1 0 0\nf 1 2").is_err());
    }

    #[test]
    fn the_engine_reads_what_is_written() {
        let root = std::env::temp_dir().join(format!("thrust-wavefront-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.obj"), SQUARES).unwrap();
        std::fs::write(
            root.join("my box.mtl"),
            "newmtl red\nKd 1 0 0\nnewmtl wood\nmap_Kd C:\\art\\old wood.png\n",
        )
        .unwrap();
        std::fs::write(root.join("old wood.png"), "x").unwrap();
        let out = root.join("out");
        assert_eq!(convert(&root.join("a.obj"), &out, "a").unwrap(), "a.gltf");
        assert!(out.join("old wood.png").is_file());
        assert_eq!(
            crate::library::needs(&out.join("a.gltf")),
            ["a.bin", "a-1.png", "old wood.png"]
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}

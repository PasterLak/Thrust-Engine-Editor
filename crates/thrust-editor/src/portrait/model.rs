use super::{Cast, DEEP, Paint};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use thrust_core::math::{Affine3A, Mat4, Quat, Vec2, Vec3};
use thrust_play::places::Places;
use thrust_wire::numbers;

const PLACE: usize = 48;
const MOST_STREWN: usize = 40;
const LARGEST: u64 = 96 << 20;

pub(super) struct Model {
    text: Value,
    data: Vec<Vec<u8>>,
}

fn whole(own: &Value, name: &str) -> Option<usize> {
    own.get(name)?.as_u64()?.try_into().ok()
}

fn list<'a>(own: &'a Value, name: &str) -> &'a [Value] {
    own.get(name).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn small(path: &Path) -> Option<Vec<u8>> {
    (std::fs::metadata(path).ok()?.len() <= LARGEST).then_some(())?;
    std::fs::read(path).ok()
}

fn letters(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0);
    for letter in text.bytes() {
        let own = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        held = held << 6 | u32::from(own);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    out
}

fn open(path: &Path) -> Option<Model> {
    let bytes = small(path)?;
    let mut inner = None;
    let text: Value = if bytes.starts_with(b"glTF") {
        let size = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize);
        let first = size(12)?;
        let after = 20usize.checked_add(first)?;
        if let Some(second) = size(after) {
            inner = bytes.get(after + 8..(after + 8).checked_add(second)?);
        }
        serde_json::from_slice(bytes.get(20..after)?).ok()?
    } else {
        serde_json::from_slice(&bytes).ok()?
    };
    let read = |buffer: &Value| match buffer.get("uri").and_then(Value::as_str) {
        None => inner.map(<[u8]>::to_vec),
        Some(uri) if uri.starts_with("data:") => Some(letters(uri.split_once(',')?.1)),
        Some(uri) => small(&path.parent()?.join(uri.replace("%20", " "))),
    };
    let data = list(&text, "buffers").iter().map(read).collect::<Option<_>>()?;
    Some(Model { text, data })
}

impl Model {
    fn rows(&self, index: usize, sides: usize) -> Option<Vec<Vec<f32>>> {
        let own = list(&self.text, "accessors").get(index)?;
        let view = list(&self.text, "bufferViews").get(whole(own, "bufferView")?)?;
        let data = self.data.get(whole(view, "buffer")?)?;
        let from = whole(view, "byteOffset").unwrap_or(0) + whole(own, "byteOffset").unwrap_or(0);
        let kind = whole(own, "componentType")?;
        let wide = match kind {
            5121 => 1,
            5123 => 2,
            5125 | 5126 => 4,
            _ => return None,
        };
        let step = whole(view, "byteStride").unwrap_or(wide * sides);
        let read = |at: usize| {
            let own = data.get(at..at + wide)?;
            Some(match kind {
                5121 => f32::from(own[0]),
                5123 => f32::from(u16::from_le_bytes(own.try_into().ok()?)),
                5125 => u32::from_le_bytes(own.try_into().ok()?) as f32,
                _ => f32::from_le_bytes(own.try_into().ok()?),
            })
        };
        let count = whole(own, "count")?.min(data.len());
        (0..count)
            .map(|row| {
                (0..sides)
                    .map(|side| read(from + row * step + side * wide))
                    .collect()
            })
            .collect()
    }

    fn paint(&self, cast: &mut Cast, path: &Path, index: Option<usize>) -> Paint {
        let mut paint = Paint::plain(Vec3::splat(0.75));
        let material = index.and_then(|index| list(&self.text, "materials").get(index));
        let name = material.and_then(|own| own.get("name")?.as_str());
        let usual = || {
            path.ancestors()
                .find(|folder| folder.ends_with("assets"))?
                .parent()
        };
        let root = thrust_play::places::root_of(path).or_else(usual);
        if let (Some(name), Some(root)) = (name, root)
            && let Some(own) = cast.material(root, name)
        {
            return cast.dressed(root, &own);
        }
        let Some(base) = material.and_then(|own| own.get("pbrMetallicRoughness")) else {
            return paint;
        };
        let [red, green, blue, _] = numbers::<4>(base.get("baseColorFactor")).unwrap_or([1.0; 4]);
        paint.color = Vec3::new(red, green, blue).map(|side| side.max(0.0).powf(0.4545));
        let picture = || {
            let index = whole(base.get("baseColorTexture")?, "index")?;
            let source = whole(list(&self.text, "textures").get(index)?, "source")?;
            let uri = list(&self.text, "images").get(source)?.get("uri")?.as_str()?;
            Some(path.parent()?.join(uri.replace("%20", " ")))
        };
        paint.picture = picture().and_then(|file| cast.picture(&file, false));
        paint
    }

    fn mesh(&self, cast: &mut Cast, path: &Path, index: usize, place: &Affine3A) -> Option<()> {
        for part in list(list(&self.text, "meshes").get(index)?, "primitives") {
            if whole(part, "mode").unwrap_or(4) != 4 {
                continue;
            }
            let own = part.get("attributes")?;
            let Some(spots) = whole(own, "POSITION").and_then(|index| self.rows(index, 3)) else {
                continue;
            };
            let faces = whole(own, "TEXCOORD_0").and_then(|index| self.rows(index, 2));
            let order: Vec<usize> = match whole(part, "indices") {
                Some(index) => {
                    let rows = self.rows(index, 1)?;
                    rows.iter().map(|row| row[0] as usize).collect()
                }
                None => (0..spots.len()).collect(),
            };
            let paint = self.paint(cast, path, whole(part, "material"));
            let paint = cast.paint(paint);
            let corner = |index: usize| {
                let spot = spots.get(index)?;
                let face = faces.as_ref().and_then(|faces| faces.get(index));
                let face = face.map_or(Vec2::ZERO, |face| Vec2::new(face[0], face[1]));
                Some((Vec3::new(spot[0], spot[1], spot[2]), face))
            };
            for three in order.as_chunks::<3>().0 {
                if let [Some(a), Some(b), Some(c)] = [0, 1, 2].map(|index| corner(three[index])) {
                    cast.add([a, b, c], place, paint);
                }
            }
        }
        Some(())
    }

    fn node(&self, cast: &mut Cast, path: &Path, index: usize, above: &Affine3A, deep: usize) {
        let Some(node) = list(&self.text, "nodes").get(index).filter(|_| deep < DEEP) else {
            return;
        };
        let own = if let Some(sides) = numbers::<16>(node.get("matrix")) {
            Affine3A::from_mat4(Mat4::from_cols_array(&sides))
        } else {
            let read =
                |name: &str, usual: f32| Vec3::from(numbers::<3>(node.get(name)).unwrap_or([usual; 3]));
            let turn = numbers::<4>(node.get("rotation")).map_or(Quat::IDENTITY, Quat::from_array);
            Affine3A::from_scale_rotation_translation(read("scale", 1.0), turn, read("translation", 0.0))
        };
        let place = *above * own;
        if let Some(mesh) = whole(node, "mesh") {
            let _ = self.mesh(cast, path, mesh, &place);
        }
        for child in list(node, "children").iter().filter_map(Value::as_u64) {
            self.node(cast, path, child as usize, &place, deep + 1);
        }
    }
}

pub(super) fn strewn(cast: &mut Cast, root: &Path, file: &str, place: &Affine3A) -> Option<()> {
    let assets = Places::of(root).home("assets");
    let bytes = small(&assets.join(file))?;
    let end = bytes.iter().position(|byte| *byte == b'\n')?;
    let head: Value = serde_json::from_slice(&bytes[..end]).ok()?;
    let step = PLACE + list(&head, "fields").len() * 4;
    let model = assets.join(head.get("model")?.as_str()?);
    let rows = &bytes[end + 1..];
    let every = (rows.len() / step).div_ceil(MOST_STREWN).max(1);
    for row in rows.chunks_exact(step).step_by(every) {
        if cast.is_full() {
            break;
        }
        cast.group += 1;
        let side = |index: usize| {
            let own = row
                .get(index * 4..index * 4 + 4)
                .and_then(|own| own.try_into().ok());
            own.map_or(0.0, f32::from_le_bytes)
        };
        let own = Affine3A::from_cols_array(&std::array::from_fn(side));
        add(cast, &model, &(*place * own));
    }
    Some(())
}

pub fn add(cast: &mut Cast, path: &Path, place: &Affine3A) {
    let known = cast.models.get(path).cloned();
    let model = known.unwrap_or_else(|| open(path).map(Arc::new));
    cast.models.insert(path.to_owned(), model.clone());
    let Some(model) = model else { return };
    let scene = whole(&model.text, "scene").unwrap_or(0);
    let Some(scene) = list(&model.text, "scenes").get(scene) else {
        return;
    };
    for node in list(scene, "nodes").iter().filter_map(Value::as_u64) {
        model.node(cast, path, node as usize, place, 0);
    }
}

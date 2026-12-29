mod model;
mod shapes;

use image::RgbaImage;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thrust_core::math::{Affine3A, EulerRot, Mat3, Quat, Vec2, Vec3};
use thrust_play::places::Places;
use thrust_wire::numbers;

const FINE: u32 = 2;
const MOST: usize = 400_000;
const DEEP: usize = 64;
const SPARSE: f32 = 0.03;
const SIDE: u32 = 256;

#[derive(Clone)]
struct Paint {
    color: Vec3,
    alpha: f32,
    glow: f32,
    tiles: f32,
    cut: [f32; 4],
    picture: Option<Arc<RgbaImage>>,
    flat: Option<i32>,
}

impl Paint {
    fn plain(color: Vec3) -> Self {
        Self {
            color,
            alpha: 1.0,
            glow: 0.0,
            tiles: 1.0,
            cut: [0.0, 0.0, 1.0, 1.0],
            picture: None,
            flat: None,
        }
    }

    fn at(&self, spot: Vec2) -> [f32; 4] {
        let mut out = [self.color.x, self.color.y, self.color.z, self.alpha];
        if let Some(picture) = &self.picture {
            let spot = spot * self.tiles;
            let part = [spot.x, spot.y].map(|side| {
                if self.flat.is_some() {
                    side.clamp(0.0, 0.9999)
                } else {
                    side.rem_euclid(1.0)
                }
            });
            let [x, y, w, h] = self.cut;
            let side = |part: f32, from: f32, wide: f32, size: u32| {
                (((from + part * wide) * size as f32) as u32).min(size.saturating_sub(1))
            };
            let pixel = picture.get_pixel(
                side(part[0], x, w, picture.width()),
                side(part[1], y, h, picture.height()),
            );
            for (own, side) in out.iter_mut().zip(pixel.0) {
                *own *= f32::from(side) / 255.0;
            }
        }
        out
    }
}

type Corner = (Vec3, Vec2);

struct Piece {
    corners: [Corner; 3],
    paint: usize,
    group: usize,
}

#[derive(Default)]
struct Cast {
    pieces: Vec<Piece>,
    group: usize,
    paints: Vec<Paint>,
    pictures: HashMap<PathBuf, Option<Arc<RgbaImage>>>,
    models: HashMap<PathBuf, Option<Arc<model::Model>>>,
    materials: Option<BTreeMap<String, PathBuf>>,
}

impl Cast {
    fn picture(&mut self, path: &Path, whole: bool) -> Option<Arc<RgbaImage>> {
        let read = || {
            let picture = image::open(path).ok()?;
            let large = !whole && picture.width().max(picture.height()) > SIDE;
            let picture = if large {
                picture.thumbnail(SIDE, SIDE)
            } else {
                picture
            };
            let picture = picture.into_rgba8();
            (picture.width() > 0 && picture.height() > 0).then(|| Arc::new(picture))
        };
        self.pictures.entry(path.to_owned()).or_insert_with(read).clone()
    }

    fn material(&mut self, root: &Path, name: &str) -> Option<Value> {
        let files = self
            .materials
            .get_or_insert_with(|| crate::project::material_files(root));
        serde_json::from_slice(&std::fs::read(files.get(name)?).ok()?).ok()
    }

    fn dressed(&mut self, root: &Path, source: &Value) -> Paint {
        let mut paint = Paint::plain(color(source, 0.7));
        paint.glow = number(source, "glow", 0.0).min(1.0);
        paint.tiles = number(source, "tiles", 1.0);
        let texture = word(source, "texture");
        if !texture.is_empty() {
            paint.picture = self.picture(&Places::of(root).path("assets", texture), false);
        }
        paint
    }

    fn paint(&mut self, paint: Paint) -> usize {
        self.paints.push(paint);
        self.paints.len() - 1
    }

    fn add(&mut self, corners: [Corner; 3], own: &Affine3A, paint: usize) {
        if self.pieces.len() < MOST {
            let corners = corners.map(|(spot, face)| (own.transform_point3(spot), face));
            self.pieces.push(Piece {
                corners,
                paint,
                group: self.group,
            });
        }
    }

    fn add_all(&mut self, shape: &[[Corner; 3]], own: &Affine3A, paint: Paint) {
        let paint = self.paint(paint);
        for corners in shape {
            self.add(*corners, own, paint);
        }
    }

    fn is_full(&self) -> bool {
        self.pieces.len() >= MOST
    }

    fn largest(&mut self) {
        let mut sizes: HashMap<usize, (Vec3, Vec3)> = HashMap::new();
        for piece in &self.pieces {
            let own = sizes
                .entry(piece.group)
                .or_insert((Vec3::INFINITY, Vec3::NEG_INFINITY));
            for (spot, _) in piece.corners {
                *own = (own.0.min(spot), own.1.max(spot));
            }
        }
        let size = |own: &(Vec3, Vec3)| (own.1 - own.0).length();
        let found = sizes
            .iter()
            .max_by(|one, other| size(one.1).total_cmp(&size(other.1)).then(other.0.cmp(one.0)));
        if let Some(best) = found.map(|(group, _)| *group) {
            self.pieces.retain(|piece| piece.group == best);
        }
    }

    fn draw(&self, side: u32) -> Option<RgbaImage> {
        let solid = self
            .pieces
            .iter()
            .any(|piece| self.paints[piece.paint].flat.is_none());
        let from = if solid {
            Vec3::new(0.62, 0.5, 0.85).normalize()
        } else {
            Vec3::Z
        };
        let right = Vec3::Y.cross(from).normalize();
        let view = Mat3::from_cols(right, from.cross(right), from).transpose();
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for (spot, _) in self.pieces.iter().flat_map(|piece| piece.corners) {
            let spot = view * spot;
            (low, high) = (low.min(spot), high.max(spot));
        }
        let wide = (high.x - low.x).max(high.y - low.y);
        if !wide.is_finite() || wide <= 0.0 {
            return None;
        }
        let zoom = side as f32 * 0.88 / wide;
        let middle = (low + high) * 0.5;
        let light = (view * Vec3::new(0.35, 0.8, 0.5)).normalize();
        let mut order: Vec<&Piece> = self.pieces.iter().collect();
        order.sort_by_key(|piece| self.paints[piece.paint].flat.unwrap_or(i32::MIN));
        let mut far = vec![f32::NEG_INFINITY; (side * side) as usize];
        let mut out = vec![[0.0f32; 4]; (side * side) as usize];
        for piece in order {
            let paint = &self.paints[piece.paint];
            let spots = piece.corners.map(|(spot, _)| {
                let spot = (view * spot - middle) * zoom;
                Vec3::new(spot.x + side as f32 * 0.5, side as f32 * 0.5 - spot.y, spot.z)
            });
            let [a, b, c] = spots;
            let area = (b - a).truncate().perp_dot((c - a).truncate());
            if area.abs() < 1e-6 {
                continue;
            }
            let normal = (piece.corners[1].0 - piece.corners[0].0)
                .cross(piece.corners[2].0 - piece.corners[0].0)
                .normalize_or_zero();
            let normal = view * normal;
            let normal = if normal.z < 0.0 { -normal } else { normal };
            let bright = if paint.flat.is_some() {
                1.0
            } else {
                (0.42 + 0.68 * normal.dot(light).max(0.0) + paint.glow).min(1.6)
            };
            let (low, high) = (a.min(b).min(c), a.max(b).max(c));
            let edge = |side_: f32| (side_.max(0.0) as u32).min(side);
            for y in edge(low.y.floor())..edge(high.y.ceil() + 1.0) {
                for x in edge(low.x.floor())..edge(high.x.ceil() + 1.0) {
                    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let [a, b, c] = spots.map(|spot| spot.truncate() - at);
                    let parts = [b.perp_dot(c), c.perp_dot(a), a.perp_dot(b)].map(|part| part / area);
                    if parts.iter().any(|part| *part < 0.0) {
                        continue;
                    }
                    let place = (y * side + x) as usize;
                    let near: f32 = (0..3).map(|index| spots[index].z * parts[index]).sum();
                    if paint.flat.is_none() && near <= far[place] {
                        continue;
                    }
                    let face = (0..3).fold(Vec2::ZERO, |sum, index| {
                        sum + piece.corners[index].1 * parts[index]
                    });
                    let [red, green, blue, alpha] = paint.at(face);
                    if alpha < 0.02 || (paint.flat.is_none() && alpha < 0.4) {
                        continue;
                    }
                    let under = out[place];
                    let alpha = if paint.flat.is_none() { 1.0 } else { alpha };
                    let mix = |own: f32, under: f32| own * bright * alpha + under * (1.0 - alpha);
                    out[place] = [
                        mix(red, under[0]),
                        mix(green, under[1]),
                        mix(blue, under[2]),
                        alpha + under[3] * (1.0 - alpha),
                    ];
                    if paint.flat.is_none() {
                        far[place] = near;
                    }
                }
            }
        }
        Some(RgbaImage::from_fn(side / FINE, side / FINE, |x, y| {
            let mut sum = [0.0; 4];
            for spot in 0..FINE * FINE {
                let at = (y * FINE + spot / FINE) * side + x * FINE + spot % FINE;
                for (sum, own) in sum.iter_mut().zip(out[at as usize]) {
                    *sum += own;
                }
            }
            let alpha = sum[3].max(1e-4);
            let color = |own: f32| (own / alpha * 255.0).clamp(0.0, 255.0) as u8;
            let whole = sum[3] / (FINE * FINE) as f32 * 255.0;
            image::Rgba([color(sum[0]), color(sum[1]), color(sum[2]), whole as u8])
        }))
    }
}

fn place_of(parts: &Value) -> Affine3A {
    let own = parts.get("Place");
    let read = |name: &str, usual: f32| {
        let found = own.and_then(|own| numbers::<3>(own.get(name)));
        Vec3::from(found.unwrap_or([usual; 3]))
    };
    let turn = read("rotation", 0.0).to_array().map(f32::to_radians);
    let turn = Quat::from_euler(EulerRot::YXZ, turn[1], turn[0], turn[2]);
    Affine3A::from_scale_rotation_translation(read("scale", 1.0), turn, read("position", 0.0))
}

fn word<'a>(own: &'a Value, name: &str) -> &'a str {
    own.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn number(own: &Value, name: &str, usual: f32) -> f32 {
    let found = own.get(name).and_then(Value::as_f64);
    found.map_or(usual, |found| found as f32)
}

fn color(own: &Value, usual: f32) -> Vec3 {
    Vec3::from(numbers::<3>(own.get("color")).unwrap_or([usual; 3]))
}

fn is_hidden(own: &Value) -> bool {
    own.get("hidden").and_then(Value::as_bool).unwrap_or(false)
}

fn look(cast: &mut Cast, root: &Path, own: &Value, place: &Affine3A) {
    let assets = Places::of(root).home("assets");
    let shape = word(own, "shape");
    if shape == "Model" || (shape.is_empty() && !word(own, "model").is_empty()) {
        model::add(cast, &assets.join(word(own, "model")), place);
        return;
    }
    let name = word(own, "material");
    let material = if name.is_empty() {
        None
    } else {
        cast.material(root, name)
    };
    let paint = cast.dressed(root, material.as_ref().unwrap_or(own));
    cast.add_all(&shapes::solid(shape), place, paint);
}

fn sprite(cast: &mut Cast, root: &Path, own: &Value, place: &Affine3A) {
    let mut paint = Paint::plain(color(own, 1.0));
    paint.alpha = number(own, "opacity", 1.0);
    paint.flat = Some(number(own, "layer", 0.0) as i32);
    let picture = word(own, "picture");
    if !picture.is_empty() {
        paint.picture = cast.picture(&Places::of(root).path("assets", picture), true);
        let [columns, rows] = ["columns", "rows"].map(|name| number(own, name, 1.0).max(1.0));
        let frame = number(own, "frame", 0.0);
        let [wide, high] = [1.0 / columns, 1.0 / rows];
        let across = frame % columns;
        let down = (frame / columns).floor() % rows;
        paint.cut = [across * wide, down * high, wide, high];
    }
    let mirror = own.get("mirror").and_then(Value::as_bool).unwrap_or(false);
    let shape = shapes::figure(word(own, "figure"), mirror);
    cast.add_all(&shape, place, paint);
}

fn text(cast: &mut Cast, own: &Value, place: &Affine3A, is_inside: bool) {
    let size = number(own, "size", 0.6);
    let letters = word(own, "words").chars().take(24).count() as f32;
    let wide = Vec3::new(size * 0.5 * letters.max(1.0), size * 0.45, 1.0);
    let room = if is_inside {
        (1.0 - wide.x).max(0.0)
    } else {
        -wide.x
    };
    let shift = Vec3::X * crate::lists::align(own) * room * 0.5;
    let bar = Affine3A::from_scale_rotation_translation(wide, Quat::IDENTITY, shift);
    let mut paint = Paint::plain(color(own, 1.0));
    paint.flat = Some(number(own, "layer", 10.0) as i32);
    cast.add_all(&shapes::figure("Square", false), &(*place * bar), paint);
}

fn prefab(path: &Path) -> Option<Cast> {
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    let saved = thrust_play::copies::unfolded(path, saved);
    let root = thrust_play::copies::home_of(path)?;
    let things = saved.get("things")?.as_array()?;
    let id = |thing: &Value, name: &str| thing.get(name).and_then(Value::as_u64).unwrap_or(0);
    let nothing = Value::Null;
    let parts = |thing: &'_ Value| place_of(thing.get("parts").unwrap_or(&Value::Null));
    let known: HashMap<u64, (u64, Affine3A)> = things
        .iter()
        .map(|thing| (id(thing, "id"), (id(thing, "parent"), parts(thing))))
        .collect();
    let mut cast = Cast::default();
    for thing in things {
        if cast.is_full() {
            break;
        }
        cast.group += 1;
        let mut place = parts(thing);
        let mut above = id(thing, "parent");
        for _ in 0..DEEP {
            let Some((next, own)) = known.get(&above) else {
                break;
            };
            place = *own * place;
            above = *next;
        }
        let parts = thing.get("parts").unwrap_or(&nothing);
        let shown = |name: &str| parts.get(name).filter(|own| !is_hidden(own));
        if let Some(own) = shown("Look") {
            look(&mut cast, root, own, &place);
        }
        if let Some(own) = parts.get("Scatter") {
            let _ = model::strewn(&mut cast, root, word(own, "file"), &place);
        }
        if let Some(own) = shown("Sprite") {
            sprite(&mut cast, root, own, &place);
        }
        if let Some(own) = shown("Text") {
            text(&mut cast, own, &place, shown("Sprite").is_some());
        }
    }
    Some(cast)
}

pub fn fits(path: &Path) -> bool {
    let end = path.extension().and_then(|end| end.to_str());
    end.is_some_and(|end| ["json", "gltf", "glb"].contains(&end))
}

pub fn draw(path: &Path, side: u32) -> Option<RgbaImage> {
    let mut cast = if path.extension().is_some_and(|end| end == "json") {
        prefab(path)?
    } else {
        let mut cast = Cast::default();
        model::add(&mut cast, path, &Affine3A::IDENTITY);
        cast
    };
    let whole = cast.draw(side * FINE)?;
    let seen = whole.pixels().filter(|pixel| pixel.0[3] > 0).count();
    if seen as f32 >= (side * side) as f32 * SPARSE {
        return Some(whole);
    }
    cast.largest();
    cast.draw(side * FINE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("thrust-{name}-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("prefabs")).unwrap();
        folder
    }

    fn shown(name: &str, things: &Value) -> Option<RgbaImage> {
        let folder = folder(name);
        let file = folder.join("prefabs/own.json");
        std::fs::write(&file, serde_json::json!({ "things": things }).to_string()).unwrap();
        let picture = draw(&file, 64);
        std::fs::remove_dir_all(folder).unwrap();
        picture
    }

    #[test]
    fn a_prefab_shows_its_things_where_they_stand() {
        let red = serde_json::json!({ "figure": "Square", "color": [1, 0, 0] });
        let blue = serde_json::json!({ "figure": "Square", "color": [0, 0, 1] });
        let things = serde_json::json!([
            { "id": 1, "parent": 0, "parts": { "Sprite": red } },
            { "id": 2, "parent": 1, "parts": { "Sprite": blue, "Place": { "position": [2, 0, 0] } } },
        ]);
        let picture = shown("flat", &things).unwrap();
        assert_eq!(picture.get_pixel(10, 32).0, [255, 0, 0, 255]);
        assert_eq!(picture.get_pixel(54, 32).0, [0, 0, 255, 255]);
        assert_eq!(picture.get_pixel(32, 32).0[3], 0);
    }

    #[test]
    fn solid_shapes_have_light_and_dark_sides() {
        for shape in ["Box", "Ball", "Cylinder", "Cone"] {
            let look = serde_json::json!({ "shape": shape, "color": [0.8, 0.8, 0.8] });
            let things = serde_json::json!([{ "id": 1, "parent": 0, "parts": { "Look": look } }]);
            let picture = shown(shape, &things).unwrap();
            let own = picture.pixels().filter(|pixel| pixel.0[3] == 255);
            let own: Vec<u8> = own.map(|pixel| pixel.0[0]).collect();
            assert!(own.len() > 800, "{shape} {}", own.len());
            let (low, high) = (own.iter().min().unwrap(), own.iter().max().unwrap());
            assert!(high - low > 40, "{shape} {low} {high}");
        }
    }

    #[test]
    fn a_prefab_without_a_look_has_no_picture() {
        let things = serde_json::json!([{ "id": 1, "parent": 0, "parts": { "Name": { "text": "x" } } }]);
        assert!(shown("empty", &things).is_none());
    }
}

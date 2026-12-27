use crate::document::{STROKE, Thing};
use crate::palette::is_model;
use crate::view::Lens;
use crate::work::{Work, triple};
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::sync::Arc;
use thrust_core::math::{Affine3A, Vec3};
use thrust_play::Relief;
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, with_alpha};

const HIGHEST: f32 = 120.0;
const SHOWN: usize = 12;
const TRIES: u32 = 6;
const ABOVE: f32 = 0.1;
pub const LOOKS: [(&str, [u8; 4]); 5] = [
    ("grass", [92, 132, 52, 255]),
    ("earth", [122, 86, 58, 255]),
    ("sand", [206, 178, 126, 255]),
    ("stone", [128, 126, 122, 255]),
    ("snow", [236, 240, 246, 255]),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    Raise,
    Lower,
    Smooth,
    Level,
    Paint(u8),
    Scatter,
    Clear,
}

pub struct Brush {
    pub way: Option<Way>,
    pub radius: f32,
    pub strength: f32,
    pub gap: f32,
    pub model: String,
    level: f32,
    count: u32,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            way: None,
            radius: 6.0,
            strength: 0.5,
            gap: 3.0,
            model: String::new(),
            level: 0.0,
            count: 0,
        }
    }
}

fn chance(seed: u32) -> f32 {
    let mut value = seed.wrapping_mul(0x9E37_79B9) ^ 0x51ED_270B;
    value = (value ^ (value >> 15)).wrapping_mul(0x2C1B_3C6D);
    value = (value ^ (value >> 12)).wrapping_mul(0x297A_2D39);
    ((value ^ (value >> 15)) & 0xFFFF) as f32 / 65_536.0
}

pub fn dab(relief: &mut Relief, way: Way, at: Vec3, radius: f32, amount: f32, level: f32) {
    let before = relief.heights.clone();
    let side = relief.side;
    for index in 0..side * side {
        let (column, row) = (index % side, index / side);
        let point = relief.point(column, row);
        let away = (point - at).with_y(0.0).length() / radius.max(0.01);
        if away >= 1.0 {
            continue;
        }
        let soft = 1.0 - away * away * (3.0 - 2.0 * away);
        let own = before[index];
        let share = (amount * 6.0 * soft).min(1.0);
        let next = match way {
            Way::Raise => own + amount * 12.0 * soft,
            Way::Lower => own - amount * 12.0 * soft,
            Way::Level => own + (level - own) * share,
            Way::Smooth => {
                let around = [
                    index - usize::from(column > 0),
                    index + usize::from(column + 1 < side),
                    if row > 0 { index - side } else { index },
                    if row + 1 < side { index + side } else { index },
                ];
                let middle = around.map(|near| before[near]).iter().sum::<f32>() * 0.25;
                own + (middle - own) * (share * 2.0).min(1.0)
            }
            Way::Paint(layer) => {
                relief.paint[index] = layer;
                own
            }
            Way::Scatter | Way::Clear => own,
        };
        relief.heights[index] = next.clamp(-HIGHEST, HIGHEST);
    }
}

fn noise(x: f32, z: f32, seed: u32) -> f32 {
    let (column, row) = (x.floor(), z.floor());
    let soft = |part: f32| part * part * (3.0 - 2.0 * part);
    let (u, v) = (soft(x - column), soft(z - row));
    let corner = |right: i32, down: i32| {
        let across = (column as i32 + right).wrapping_mul(374_761);
        let along = (row as i32 + down).wrapping_mul(668_265);
        chance((across ^ along) as u32 ^ seed.wrapping_mul(7919))
    };
    let upper = corner(0, 0) * (1.0 - u) + corner(1, 0) * u;
    let lower = corner(0, 1) * (1.0 - u) + corner(1, 1) * u;
    upper * (1.0 - v) + lower * v
}

pub fn hills(relief: &mut Relief, seed: u32) {
    let (side, half) = (relief.side, relief.size * 0.5);
    let tall = (relief.size * 0.11).min(30.0);
    for index in 0..side * side {
        let point = relief.point(index % side, index / side);
        let mut height = 0.0;
        for (octave, share) in [(0, 0.62), (1, 0.25), (2, 0.09), (3, 0.04)] {
            let wide = 3.6 * f32::from(1u8 << octave) / relief.size;
            let [x, z] = [point.x, point.z].map(|place| (place + half) * wide + 31.0 * octave as f32);
            height += noise(x, z, seed + octave) * share;
        }
        let calm = ((point.with_y(0.0).length() / relief.size - 0.08) * 7.0).clamp(0.0, 1.0);
        let next = ((height - 0.42).max(0.0) * 2.2).powf(1.35) * tall * calm;
        relief.heights[index] = next;
        relief.paint[index] = match next / tall {
            high if high > 0.78 => 4,
            high if high > 0.6 => 3,
            _ if noise(point.x * 0.09, point.z * 0.09, seed + 9) > 0.74 => 1,
            _ => 0,
        };
    }
}

fn title_of(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let name = file.split('.').next().unwrap_or(file).replace('_', " ");
    let mut letters = name.chars();
    let first = letters.next().map(|letter| letter.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

fn relief_of(land: &Value) -> Relief {
    let word = |name: &str| land.get(name).and_then(Value::as_str).unwrap_or_default();
    let size = land.get("size").and_then(Value::as_f64).unwrap_or(96.0) as f32;
    let cells = land.get("cells").and_then(Value::as_u64).unwrap_or(96) as u32;
    Relief::read(size, cells, word("heights"), word("paint"))
}

impl Work {
    pub fn add_land(&mut self, title: &str) {
        let mut land = self.blank("Land");
        land["grass"] = 5.0.into();
        let mut body = self.blank("Body");
        body["motion"] = "Fixed".into();
        let parts = [("Land".to_owned(), land), ("Body".to_owned(), body)];
        self.add(title, parts.into_iter().collect(), Some(Vec3::Y * ABOVE), 0.0);
        self.ground.way = Some(Way::Raise);
    }

    fn write_land(&mut self, id: u32, relief: &Relief, merge: &str) {
        let Some(mut land) = self.part(id, "Land") else {
            return;
        };
        land["heights"] = relief.write_heights().into();
        land["paint"] = relief.write_paint().into();
        self.set_field(id, "Land", "", land, merge);
    }

    fn scattered(&self, land: u32) -> Vec<(u32, Vec3)> {
        let things = self.document.state.things.iter();
        let own = things.filter(|thing| thing.parent == land && thing.parts.contains_key("Look"));
        own.filter_map(|thing| {
            let place = thing.parts.get("Place")?;
            Some((thing.id, crate::work::local_of(place)[0]))
        })
        .collect()
    }

    fn scatter(&mut self, land: u32, relief: &Relief, at: Vec3, merge: &str) {
        if self.ground.model.is_empty() {
            return;
        }
        let mut taken: Vec<_> = self.scattered(land).into_iter().map(|(_, place)| place).collect();
        let half = relief.size * 0.5;
        let mut added = Vec::new();
        for _ in 0..TRIES {
            self.ground.count = self.ground.count.wrapping_add(1);
            let seed = self.ground.count.wrapping_mul(31).wrapping_add(land);
            let [turn, away, yaw, size] = [0, 1, 2, 3].map(|salt| chance(seed + salt * 7919));
            let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
            let away = away.sqrt() * self.ground.radius;
            let [x, z] = [at.x + cos * away, at.z + sin * away];
            let place = Vec3::new(x, relief.height(x, z) - 0.03, z);
            let near = |other: &Vec3| (*other - place).with_y(0.0).length() < self.ground.gap;
            if x.abs() > half || z.abs() > half || taken.iter().any(near) {
                continue;
            }
            taken.push(place);
            added.push((place, yaw * 360.0, 0.75 + size * 0.5));
        }
        if added.is_empty() {
            return;
        }
        let title = title_of(&self.ground.model);
        let mut names = crate::edits::Names::default();
        let (mut look, mut body) = (self.blank("Look"), self.blank("Body"));
        look["shape"] = "Model".into();
        look["model"] = self.ground.model.clone().into();
        body["motion"] = "Fixed".into();
        let mut things = Vec::new();
        for (position, yaw, size) in added {
            let mut place = self.blank("Place");
            place["position"] = triple(position);
            place["rotation"] = triple(Vec3::Y * yaw);
            place["scale"] = triple(Vec3::splat(size));
            let name = json!({ "text": self.free_name(&title, &mut names) });
            let parts = [
                ("Name", name),
                ("Place", place),
                ("Look", look.clone()),
                ("Body", body.clone()),
            ];
            things.push(Arc::new(Thing {
                id: self.document.fresh_id(),
                parent: land,
                parts: parts
                    .map(|(part, value)| (part.to_owned(), value))
                    .into_iter()
                    .collect::<Map<_, _>>(),
                link: None,
                order: Vec::new(),
            }));
        }
        self.edit(merge, |state| state.things.extend(things));
    }

    fn clear(&mut self, land: u32, at: Vec3, merge: &str) {
        let radius = self.ground.radius;
        let near = self.scattered(land).into_iter();
        let near = near.filter(|(_, place)| (*place - at).with_y(0.0).length() < radius);
        let gone: HashSet<_> = near.map(|(id, _)| id).collect();
        if !gone.is_empty() {
            self.edit(merge, |state| {
                state.things.retain(|thing| !gone.contains(&thing.id))
            });
        }
    }
}

pub fn brushes(ui: &mut Ui, work: &mut Work, rect: Rect) -> bool {
    if work.through_game || !work.has_part(work.selection, "Land") {
        work.ground.way = None;
        return false;
    }
    let spreads = work.ground.way == Some(Way::Scatter);
    let models: Vec<String> = work
        .assets
        .iter()
        .filter(|path| is_model(path))
        .cloned()
        .collect();
    let models: Vec<_> = models.into_iter().take(SHOWN).collect();
    if work.ground.model.is_empty()
        && let Some(first) = models.first()
    {
        work.ground.model.clone_from(first);
    }
    let rows = if spreads {
        models.len().max(1) as f32 * 28.0 + 4.0
    } else {
        0.0
    };
    let place = Rect::new(rect.x + 10.0, rect.y + 52.0, 436.0, 76.0 + rows);
    ui.draw.fill(place, 8.0, with_alpha(Theme::panel(), 230));
    let mut inner = place.inset(6.0, 6.0);
    let mut line = inner.take_top(30.0);
    let mut wanted = None;
    for (icon, way, key) in [
        (Icon::Move, None, "brush.move"),
        (Icon::Up, Some(Way::Raise), "land.raise"),
        (Icon::Down, Some(Way::Lower), "land.lower"),
        (Icon::Wide, Some(Way::Smooth), "land.smooth"),
        (Icon::Floor, Some(Way::Level), "land.level"),
        (Icon::Twin, Some(Way::Scatter), "land.scatter"),
        (Icon::Trash, Some(Way::Clear), "land.clear"),
    ] {
        let tone = if work.ground.way == way {
            Tone::Main
        } else {
            Tone::Quiet
        };
        if ui.icon_button(("land", key), line.take_left(30.0), icon, tone, work.t(key)) {
            wanted = Some(way);
        }
        line.take_left(2.0);
    }
    line.take_left(6.0);
    for (layer, (name, color)) in LOOKS.into_iter().enumerate() {
        let way = Some(Way::Paint(layer as u8));
        let button = line.take_left(28.0);
        let tone = if work.ground.way == way {
            Tone::Main
        } else {
            Tone::Quiet
        };
        if ui.icon_button(
            ("land-paint", layer),
            button,
            Icon::Dot,
            tone,
            &work.word("land", name),
        ) {
            wanted = Some(way);
        }
        ui.draw.fill(button.inset(5.0, 6.0), 5.0, color);
        line.take_left(2.0);
    }
    if let Some(way) = wanted {
        work.ground.way = way;
    }
    inner.take_top(6.0);
    let mut line = inner.take_top(28.0);
    let last = if spreads { "land.gap" } else { "land.strength" };
    for key in ["land.radius", last] {
        let label = work.t(key);
        let wide = ui.draw.width(label, Theme::SIZE) + 8.0;
        ui.draw
            .label(line.take_left(wide), label, Theme::SIZE, Theme::soft(), 0.0);
        let field = line.take_left(58.0);
        line.take_left(12.0);
        let (value, speed, most) = match key {
            "land.radius" => (&mut work.ground.radius, 0.1, 60.0),
            "land.gap" => (&mut work.ground.gap, 0.05, 40.0),
            _ => (&mut work.ground.strength, 0.01, 2.0),
        };
        if let Some(next) = ui.number(key, field, f64::from(*value), speed, None) {
            *value = (next as f32).clamp(0.05, most);
        }
    }
    let title = work.t("land.hills");
    let wide = ui.sign_width(title);
    if ui.sign_button(
        "land-hills",
        line.take_right(wide),
        Icon::Spark,
        title,
        Tone::Plain,
    ) {
        let id = work.selection;
        if let Some(land) = work.part(id, "Land") {
            let mut relief = relief_of(&land);
            let luck = std::hash::BuildHasher::hash_one(&std::hash::RandomState::new(), id);
            hills(&mut relief, (luck >> 36) as u32);
            work.write_land(id, &relief, "");
        }
    }
    if spreads {
        inner.take_top(4.0);
        if models.is_empty() {
            ui.draw.label(
                inner.take_top(26.0),
                work.t("land.none"),
                Theme::SIZE,
                Theme::soft(),
                0.0,
            );
        }
        for path in models {
            let tone = if work.ground.model == path {
                Tone::Main
            } else {
                Tone::Quiet
            };
            if ui.button(("land-model", &path), inner.take_top(26.0), &path, tone) {
                work.ground.model = path;
            }
            inner.take_top(2.0);
        }
    }
    ui.over(place)
}

fn ring(ui: &mut Ui, lens: &Lens, relief: &Relief, matrix: Affine3A, at: Vec3, radius: f32) {
    let points: Vec<_> = (0..=48)
        .map(|step| {
            let (sin, cos) = (step as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
            let [x, z] = [at.x + cos * radius, at.z + sin * radius];
            matrix.transform_point3(Vec3::new(x, relief.height(x, z) + 0.05, z))
        })
        .collect();
    for pair in points.windows(2) {
        if let Some([a, b]) = lens.segment(pair[0], pair[1]) {
            ui.draw.line(a, b, 2.0, Theme::accent());
        }
    }
}

pub fn stroke(ui: &mut Ui, work: &mut Work, lens: &Lens, usable: bool, delta: f32) -> bool {
    let Some(way) = work.ground.way.filter(|_| !work.through_game && !work.flat) else {
        return false;
    };
    let id = work.selection;
    let Some(land) = work.part(id, "Land") else {
        return false;
    };
    if !ui.pointer.down {
        work.stroke = None;
    }
    if !usable && work.stroke.is_none() {
        return false;
    }
    let mut relief = relief_of(&land);
    let matrix = work.global(id);
    let back = matrix.inverse();
    let (from, toward) = lens.ray(ui.pointer.at);
    let (from, toward) = (back.transform_point3(from), back.transform_vector3(toward));
    let Some(distance) = relief.hit(from, toward).filter(|distance| distance.is_finite()) else {
        return true;
    };
    let at = from + toward * distance;
    let radius = work.ground.radius;
    ring(ui, lens, &relief, matrix, at, radius);
    if ui.pressed() && usable {
        work.stroke = Some(work.document.changes);
        work.ground.level = at.y;
    }
    let Some(number) = work.stroke else {
        return usable;
    };
    let merge = format!("{STROKE}land {number}");
    match way {
        Way::Scatter => work.scatter(id, &relief, at, &merge),
        Way::Clear => work.clear(id, at, &merge),
        way => {
            let way = match way {
                Way::Raise if ui.pointer.modifiers.control => Way::Lower,
                Way::Lower if ui.pointer.modifiers.control => Way::Raise,
                way => way,
            };
            let before = (relief.heights.clone(), relief.paint.clone());
            let amount = work.ground.strength * delta.min(0.05);
            dab(&mut relief, way, at, radius, amount, work.ground.level);
            if before.0 != relief.heights || before.1 != relief.paint {
                work.write_land(id, &relief, &merge);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brushes_change_only_what_they_touch() {
        let mut relief = Relief::read(32.0, 32, "", "");
        dab(&mut relief, Way::Raise, Vec3::ZERO, 4.0, 0.1, 0.0);
        let top = relief.height(0.0, 0.0);
        assert!(top > 1.0 && relief.height(6.0, 0.0) == 0.0);
        dab(&mut relief, Way::Smooth, Vec3::ZERO, 4.0, 0.1, 0.0);
        assert!(relief.height(0.0, 0.0) < top);
        dab(&mut relief, Way::Level, Vec3::ZERO, 4.0, 1.0, 2.0);
        assert!((relief.height(0.0, 0.0) - 2.0).abs() < 1e-4);
        dab(
            &mut relief,
            Way::Paint(3),
            Vec3::new(8.0, 0.0, 8.0),
            2.0,
            0.1,
            0.0,
        );
        assert_eq!(relief.paint.iter().filter(|layer| **layer == 3).count(), 9);
    }

    #[test]
    fn hills_leave_a_calm_place_in_the_middle() {
        let mut relief = Relief::read(96.0, 96, "", "");
        hills(&mut relief, 5);
        let highest = relief.heights.iter().copied().fold(0.0, f32::max);
        assert!(relief.height(0.0, 0.0) == 0.0 && highest > 2.0, "{highest}");
        let mut other = relief.clone();
        hills(&mut other, 6);
        assert!(other != relief);
    }
}

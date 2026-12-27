use crate::document::Thing;
use crate::edits::one;
use crate::work::{Work, triple};
use serde_json::{Map, Value, json};
use thrust_core::math::Vec3;

const HIDDEN: [&str; 6] = ["swerve", "lift", "angle", "made", "rest", "rest_turn"];

pub fn shows(flat: bool, part: &str, value: &Value, field: &str) -> bool {
    if !["Car", "Wheel", "Chase"].contains(&part) {
        return true;
    }
    let on = |name: &str| value.get(name).and_then(Value::as_bool) == Some(true);
    match field {
        "steer" | "steers" | "turns" | "aims" => !flat,
        "turn" => !flat && !on("keys"),
        "above" => !flat && on("aims"),
        "drive" | "stop" => !on("keys"),
        "near_corner" | "far_corner" => on("bounded"),
        _ => !HIDDEN.contains(&field),
    }
}

pub fn targets(work: &Work) -> Vec<String> {
    let things = work.document.state.things.iter();
    let placed = things.filter(|thing| thing.id != work.selection && thing.parts.contains_key("Place"));
    let mut names: Vec<_> = placed.map(|thing| thing.name().to_owned()).collect();
    names.sort();
    names.dedup();
    std::iter::once(String::new()).chain(names).collect()
}

fn build(flat: bool) -> [f32; 2] {
    if flat { [0.85, 0.45] } else { [0.65, 0.35] }
}

impl Work {
    fn car_piece(&self, shape: &str, size: Vec3, color: [f32; 3]) -> Map<String, Value> {
        let mut place = self.blank("Place");
        place["scale"] = triple(size);
        let mut parts = one("Place", place);
        if self.flat {
            let mut sprite = self.blank("Sprite");
            sprite["figure"] = shape.into();
            sprite["color"] = json!(color);
            parts.insert("Sprite".into(), sprite);
        } else {
            let mut look = self.blank("Look");
            look["shape"] = shape.into();
            look["color"] = json!(color);
            look["roughness"] = json!(0.35);
            parts.insert("Look".into(), look);
        }
        parts
    }

    fn car_pieces(&self) -> Vec<(&'static str, Vec3, Map<String, Value>)> {
        let (red, glass, rubber, steel) = (
            [0.72, 0.09, 0.07],
            [0.06, 0.08, 0.11],
            [0.03, 0.03, 0.035],
            [0.7, 0.72, 0.75],
        );
        let [high, radius] = build(self.flat);
        let mut made = Vec::new();
        if self.flat {
            let shell = self.car_piece("Rounded", Vec3::new(3.2, 0.5, 1.0), red);
            let mut cabin = self.car_piece("Rounded", Vec3::new(1.8, 0.7, 1.0), glass);
            cabin["Sprite"]["layer"] = (-1).into();
            made.push(("shell", Vec3::ZERO, shell));
            made.push(("cabin", Vec3::new(-0.2, 0.5, 0.0), cabin));
        } else {
            made.push((
                "shell",
                Vec3::ZERO,
                self.car_piece("Box", Vec3::new(1.7, 0.5, 3.9), red),
            ));
            let cabin = self.car_piece("Box", Vec3::new(1.4, 0.48, 1.9), glass);
            made.push(("cabin", Vec3::new(0.0, 0.48, 0.2), cabin));
        }
        let spots: &[[f32; 2]] = if self.flat {
            &[[1.1, 0.0], [-1.1, 0.0]]
        } else {
            &[[-0.82, -1.25], [0.82, -1.25], [-0.82, 1.25], [0.82, 1.25]]
        };
        for [x, z] in spots {
            let mut wheel = self.blank("Wheel");
            wheel["radius"] = json!(radius);
            wheel["grip"] = json!(if self.flat { 1.6 } else { 1.1 });
            wheel["steers"] = (!self.flat && *z < 0.0).into();
            let wide = radius * 2.0;
            let mut parts = if self.flat {
                let mut parts = self.car_piece("Circle", Vec3::new(wide, wide, 1.0), rubber);
                parts["Sprite"]["layer"] = 1.into();
                parts
            } else {
                let mut parts = self.car_piece("Cylinder", Vec3::new(wide, 0.24, wide), rubber);
                parts["Place"]["rotation"] = json!([0.0, 0.0, 90.0]);
                parts
            };
            parts.insert("Wheel".into(), wheel);
            made.push(("wheel", Vec3::new(*x, radius - high, *z), parts));
            let cap = if self.flat {
                let mut cap = self.car_piece("Square", Vec3::new(0.75, 0.16, 1.0), steel);
                cap["Sprite"]["layer"] = 2.into();
                cap
            } else {
                self.car_piece("Box", Vec3::new(0.7, 1.06, 0.16), steel)
            };
            made.push(("cap", Vec3::ZERO, cap));
        }
        made
    }

    pub fn add_car(&mut self) {
        let title = self.t("add.car").to_owned();
        let mut own = self.blank("Car");
        if self.flat {
            own["size"] = json!([2.8, 0.45, 1.0]);
            own["power"] = json!(12.0);
        }
        let mut root = one("Name", json!({ "text": title }));
        root.insert("Place".into(), self.blank("Place"));
        root.insert("Body".into(), self.blank("Body"));
        root.insert("Car".into(), own);
        let mut things = vec![(0, root)];
        let mut last = 0;
        for (name, at, mut parts) in self.car_pieces() {
            parts["Place"]["position"] = triple(at);
            parts.insert("Name".into(), json!({ "text": self.word("add", name) }));
            things.push((if name == "cap" { last } else { 1 }, parts));
            last = things.len() as u32;
        }
        let things = things.into_iter().zip(1..).map(|((parent, parts), id)| Thing {
            id,
            parent,
            parts,
            link: None,
            order: Vec::new(),
        });
        let things: Vec<_> = things.collect();
        let spot = self.spot() + Vec3::Y * build(self.flat)[0];
        self.put(&things, spot);
        let car = self.selection;
        let name = self.document.state.find(car).map_or("", |thing| thing.name());
        let mut chase = self.blank("Chase");
        chase["to"] = name.into();
        self.lead_camera(chase, spot);
        self.select(car);
    }

    fn lead_camera(&mut self, chase: Value, spot: Vec3) {
        let things = self.document.state.things.iter();
        let mut cameras = things.filter(|thing| thing.parts.contains_key("Camera"));
        let known = cameras.next().map(|thing| (thing.id, thing.parts.len()));
        let away = if self.flat {
            Vec3::new(0.0, 1.5, 0.0)
        } else {
            Vec3::new(0.0, 2.2, 6.5)
        };
        if let Some((camera, parts)) = known {
            if parts > 3 {
                return;
            }
            let merge = format!("car {}", self.document.changes);
            let deep = self.part(camera, "Place").unwrap_or_default();
            let [old, ..] = crate::work::local_of(&deep);
            let at = if self.flat {
                (spot + away).with_z(old.z)
            } else {
                spot + away
            };
            self.set_field(camera, "Place", "position", triple(at), &merge);
            self.set_field(camera, "Place", "rotation", triple(Vec3::ZERO), &merge);
            self.set_field(camera, "Chase", "", chase, &merge);
            return;
        }
        let mut place = self.blank("Place");
        place["position"] = triple(spot + away);
        let mut parts = one("Place", place);
        parts.insert("Name".into(), json!({ "text": self.t("add.chaser") }));
        parts.insert("Camera".into(), self.blank("Camera"));
        parts.insert("Chase".into(), chase);
        let camera = Thing {
            id: u32::MAX,
            parent: 0,
            parts,
            link: None,
            order: Vec::new(),
        };
        self.put(&[camera], Vec3::ZERO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_car_shows_only_what_can_be_set() {
        let keys = json!({ "keys": true });
        assert!(shows(false, "Car", &keys, "power") && !shows(false, "Car", &keys, "drive"));
        assert!(shows(false, "Car", &json!({ "keys": false }), "turn"));
        assert!(!shows(true, "Wheel", &json!({}), "steers") && !shows(false, "Wheel", &json!({}), "rest"));
        assert!(!shows(
            false,
            "Chase",
            &json!({ "bounded": false }),
            "near_corner"
        ));
        assert!(shows(false, "Track", &json!({}), "made"));
    }
}

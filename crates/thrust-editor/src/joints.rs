use crate::document::Thing;
use crate::view::{Lens, on_plane};
use crate::work::{Mood, Work, triple};
use serde_json::{Map, Value, json};
use std::sync::Arc;
use thrust_core::math::{Affine3A, Vec3};
use thrust_ui::{Theme, Ui, with_alpha};
use thrust_wire::{numbers, text};

const NEAR: f32 = 9.0;
const QUARTER: f32 = 0.25;
const LINKS: usize = 7;
const LINK: f32 = 0.28;
const ALWAYS: [&str; 6] = ["kind", "to", "here", "strength", "broken", "load"];
const WAYS: [&str; 8] = [
    "axis", "limited", "low", "high", "motor", "speed", "force", "turned",
];

struct Ends {
    here: Vec3,
    there: Option<Vec3>,
    own: Affine3A,
    other: Affine3A,
}

const TIES: [&str; 7] = [
    "there",
    "length",
    "stiffness",
    "damping",
    "width",
    "lies",
    "color",
];

pub fn is_known(field: &str) -> bool {
    [&ALWAYS[..], &WAYS, &TIES]
        .iter()
        .any(|list| list.contains(&field))
}

pub fn shows(joint: &Value, field: &str) -> bool {
    let on = |name: &str| joint.get(name).and_then(Value::as_bool) == Some(true);
    if ALWAYS.contains(&field) {
        return true;
    }
    match text(joint, "kind") {
        "Hinge" | "Slider" if WAYS.contains(&field) => match field {
            "low" | "high" => on("limited"),
            "speed" | "force" => on("motor"),
            _ => true,
        },
        "Spring" => matches!(
            field,
            "there" | "length" | "stiffness" | "damping" | "width" | "color" | "turned"
        ),
        "Rope" => matches!(field, "there" | "length" | "width" | "lies" | "color" | "turned"),
        _ => false,
    }
}

fn vector(value: &Value, field: &str) -> Vec3 {
    Vec3::from(numbers::<3>(value.get(field)).unwrap_or_default())
}

fn nearest_side(own: &Affine3A, other: Vec3, flat: bool) -> Vec3 {
    let point = own.inverse().transform_point3(other);
    let point = point.clamp(Vec3::splat(-0.5), Vec3::splat(0.5));
    let point = if point.is_finite() { point } else { Vec3::ZERO };
    if flat { point.with_z(0.0) } else { point }
}

impl Work {
    fn solid_of(&self, shape: &str, size: Vec3, color: [f32; 3]) -> Map<String, Value> {
        let mut place = self.blank("Place");
        place["scale"] = triple(size);
        let mut parts = Map::new();
        if self.flat {
            let mut sprite = self.blank("Sprite");
            sprite["figure"] = if shape == "Ball" { "Circle" } else { "Square" }.into();
            sprite["color"] = json!(color);
            parts.insert("Sprite".into(), sprite);
        } else {
            let mut look = self.blank("Look");
            look["shape"] = shape.into();
            look["color"] = json!(color);
            parts.insert("Look".into(), look);
        }
        parts.insert("Place".into(), place);
        parts.insert("Body".into(), self.blank("Body"));
        parts
    }

    pub fn add_brittle(&mut self, title: &str) {
        let mut parts = self.solid_of("Box", Vec3::new(3.0, 2.0, 0.2), [0.62, 0.38, 0.3]);
        parts["Body"]["motion"] = "Fixed".into();
        let mut own = self.blank("Shatters");
        own["pieces"] = json!(32);
        own["around"] = json!(1.0);
        parts.insert("Shatters".into(), own);
        let at = self.nest.map_or_else(|| self.spot() + Vec3::Y, |_| Vec3::ZERO);
        parts["Place"]["position"] = triple(at);
        self.add(title, parts, None, 0.0);
    }

    pub fn add_joined(&mut self, kind: &str) {
        let title = self.word("add", kind);
        let from = self.spot();
        let mut joint = self.blank("Joint");
        let mut made = Vec::new();
        match kind {
            "door" => {
                joint["here"] = json!([-0.5, 0.0, 0.0]);
                joint["limited"] = true.into();
                (joint["low"], joint["high"]) = (json!(-100.0), json!(100.0));
                let size = Vec3::new(1.0, 2.0, 0.08);
                made.push((
                    self.solid_of("Box", size, [0.55, 0.36, 0.2]),
                    Vec3::Y * 1.05,
                    joint,
                ));
            }
            "swing" => {
                joint["kind"] = "Rope".into();
                joint["here"] = json!([0.0, 0.5, 0.0]);
                joint["there"] = json!([0.0, 2.0, 0.0]);
                let ball = self.solid_of("Ball", Vec3::splat(0.6), [0.85, 0.35, 0.2]);
                made.push((ball, Vec3::Y, joint));
            }
            "line" => {
                joint["kind"] = "Rope".into();
                joint["lies"] = true.into();
                joint["here"] = json!([0.0, 0.5, 0.0]);
                joint["there"] = json!([1.2, 2.0, 0.0]);
                joint["length"] = json!(2.6);
                let ball = self.solid_of("Ball", Vec3::splat(0.5), [0.3, 0.5, 0.35]);
                made.push((ball, Vec3::Y, joint));
            }
            "spring" => {
                joint["kind"] = "Spring".into();
                joint["here"] = json!([0.0, 0.5, 0.0]);
                joint["there"] = json!([0.0, 1.8, 0.0]);
                joint["color"] = json!([0.7, 0.72, 0.75]);
                let weight = self.solid_of("Box", Vec3::splat(0.5), [0.25, 0.45, 0.75]);
                made.push((weight, Vec3::Y, joint));
            }
            _ => {
                joint["kind"] = "Pivot".into();
                joint["here"] = json!([0.0, 0.5, 0.0]);
                let size = Vec3::new(0.09, LINK, 0.09);
                for index in 0..LINKS {
                    let link = self.solid_of("Cylinder", size, [0.6, 0.62, 0.66]);
                    let height = LINK * (LINKS - index) as f32 + 0.3;
                    made.push((link, Vec3::Y * height, joint.clone()));
                }
            }
        }
        let first = self.document.fresh_id();
        let mut taken = crate::edits::Names::default();
        let mut above = String::new();
        let mut things = Vec::new();
        for ((mut parts, away, mut joint), id) in made.into_iter().zip(first..) {
            let name = self.free_name(&title, &mut taken);
            joint["to"] = std::mem::replace(&mut above, name.clone()).into();
            parts["Place"]["position"] = triple(from + away);
            parts.insert("Name".into(), json!({ "text": name }));
            parts.insert("Joint".into(), joint);
            things.push(Arc::new(Thing {
                id,
                parent: 0,
                parts,
                link: None,
                order: Vec::new(),
            }));
        }
        let last = things.last().map_or(0, |thing| thing.id);
        self.edit("", |state| state.things.extend(things));
        self.select(last);
    }

    pub fn join(&mut self) {
        let main = self.selection;
        let placed = |id: &u32| self.has_part(*id, "Place");
        let others: Vec<_> = self.chosen().into_iter().filter(|id| *id != main).collect();
        let others: Vec<_> = others.into_iter().filter(placed).collect();
        if others.is_empty() || !self.has_part(main, "Place") {
            let words = self.t("join.two");
            self.tell(words, Mood::Bad);
            return;
        }
        let name = self.document.state.find(main).map_or("", |thing| thing.name());
        let name = name.to_owned();
        let middle = Vec3::from(self.global(main).translation);
        let merge = format!("join {}", self.document.changes);
        let mut post = self.blank("Body");
        post["motion"] = "Fixed".into();
        if !self.has_part(main, "Body") {
            self.set_field(main, "Body", "", post, &merge);
        }
        for id in others {
            if !self.has_part(id, "Body") {
                let body = self.blank("Body");
                self.set_field(id, "Body", "", body, &merge);
            }
            let mut joint = self.blank("Joint");
            joint["to"] = name.clone().into();
            joint["here"] = triple(nearest_side(&self.global(id), middle, self.flat));
            self.set_field(id, "Joint", "", joint, &merge);
            self.select(id);
        }
        let words = format!("{}: {name}", self.t("join.done"));
        self.tell(words, Mood::Good);
    }

    fn joint_ends(&self, id: u32, joint: &Value) -> Ends {
        let own = self.global(id);
        let at = own.transform_point3(vector(joint, "here"));
        let middle = Vec3::from(own.translation);
        let strand = matches!(text(joint, "kind"), "Spring" | "Rope");
        let far = vector(joint, "there");
        let made = joint.get("made").and_then(Value::as_bool) == Some(true);
        let to = text(joint, "to");
        if to.is_empty() {
            let rest = if made { vector(joint, "rest") } else { middle + far };
            return Ends {
                here: at,
                there: strand.then_some(rest),
                other: Affine3A::from_translation(middle),
                own,
            };
        }
        let things = self.document.state.things.iter();
        let named = things.filter(|thing| thing.id != id && crate::refs::means(thing, to));
        let places = named.map(|thing| self.global(thing.id));
        let away = |place: &Affine3A| Vec3::from(place.translation).distance_squared(middle);
        let nearest = places.min_by(|one, two| away(one).total_cmp(&away(two)));
        let there = nearest.map(|place| {
            if strand {
                place.transform_point3(far)
            } else {
                place.translation.into()
            }
        });
        Ends {
            here: at,
            there,
            other: nearest.unwrap_or(own),
            own,
        }
    }
}

fn tug(ui: &Ui, work: &mut Work, lens: &Lens, ends: &Ends, strand: bool, usable: bool) -> Option<bool> {
    let at = ui.pointer.at;
    let away = |point: Vec3| {
        let place = lens.show(point)?;
        Some((at[0] - place[0]).hypot(at[1] - place[1]) / ui.reach())
    };
    if !ui.pointer.down || work.running {
        work.tug = None;
    }
    if work.tug.is_none() {
        let free = away(ends.own.translation.into()).is_none_or(|away| away > NEAR);
        let near = |point: Option<Vec3>| point.and_then(away).is_some_and(|away| away < NEAR);
        let found = if near(ends.there.filter(|_| strand)) {
            Some(true)
        } else {
            near(Some(ends.here)).then_some(false)
        };
        let found = found.filter(|_| usable && free && !work.running)?;
        if ui.pressed() {
            work.tug = Some((found, work.document.changes));
        }
        return Some(found);
    }
    let (far, number) = work.tug?;
    if ui.movement() == [0.0; 2] {
        return Some(far);
    }
    let from = if far { ends.there? } else { ends.here };
    let normal = if work.flat { Vec3::Z } else { work.flight.forward() };
    let point = on_plane(normal, from, lens.ray(at))?;
    let exact = ui.pointer.modifiers.control != work.prefs.snap;
    let (field, matrix, step) = if far {
        ("there", &ends.other, work.prefs.steps[0])
    } else {
        ("here", &ends.own, QUARTER)
    };
    let mut own = matrix.inverse().transform_point3(point);
    if !far {
        own = own.clamp(Vec3::splat(-0.5), Vec3::splat(0.5));
    }
    if exact {
        own = (own / step).round() * step;
    }
    if work.flat {
        own.z = 0.0;
    }
    if own.is_finite() {
        let merge = format!("tug {number}");
        work.set_field(work.selection, "Joint", field, triple(own), &merge);
    }
    Some(far)
}

pub fn show(ui: &mut Ui, work: &mut Work, lens: &Lens, usable: bool) -> bool {
    let id = work.selection;
    if work.through_game || !work.has_part(id, "Joint") {
        work.tug = None;
        return false;
    }
    let Some(joint) = work.part(id, "Joint") else {
        return false;
    };
    let ink = if joint.get("broken").and_then(Value::as_bool) == Some(true) {
        Theme::warn()
    } else {
        Theme::live()
    };
    let ends = work.joint_ends(id, &joint);
    let kind = text(&joint, "kind");
    let strand = matches!(kind, "Spring" | "Rope");
    let held = tug(ui, work, lens, &ends, strand, usable);
    let at = ends.here;
    if let Some([from, to]) = ends.there.and_then(|end| lens.segment(at, end)) {
        ui.draw.line(from, to, 1.5, with_alpha(ink, 170));
        ui.draw.dot(to, if held == Some(true) { 7.0 } else { 4.5 }, ink);
    }
    if matches!(kind, "Hinge" | "Slider") {
        let own = vector(&joint, "axis");
        let axis = if work.flat && kind == "Hinge" {
            Vec3::Z
        } else {
            let turn = work.global(id).to_scale_rotation_translation().1;
            turn * own.normalize_or(Vec3::Y)
        };
        let long = axis * lens.size_of_pixel(at) * 46.0;
        if let Some([from, to]) = lens.segment(at - long, at + long) {
            ui.draw.line(from, to, 3.0, ink);
        }
    }
    if let Some(place) = lens.show(at) {
        ui.draw.dot(place, 7.0, [18, 19, 23, 230]);
        ui.draw
            .dot(place, if held == Some(false) { 7.0 } else { 5.0 }, ink);
    }
    held.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_dials_that_matter_are_shown() {
        let door = json!({ "kind": "Hinge", "limited": true, "motor": false });
        assert!(shows(&door, "low") && shows(&door, "axis"));
        assert!(!shows(&door, "speed") && !shows(&door, "length") && !shows(&door, "rest"));
        let rope = json!({ "kind": "Rope", "limited": true });
        assert!(
            shows(&rope, "there")
                && shows(&rope, "length")
                && !shows(&rope, "low")
                && !shows(&rope, "stiffness")
        );
    }

    #[test]
    fn things_are_joined_at_the_side_that_faces_the_other() {
        let own = Affine3A::from_scale(Vec3::new(2.0, 1.0, 1.0));
        let side = nearest_side(&own, Vec3::X * 5.0, false);
        assert_eq!(side, Vec3::X * 0.5);
    }
}

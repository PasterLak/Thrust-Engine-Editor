use crate::tongue::Tongue;
use crate::work::{Mood, Work};
use serde_json::{Map, Value, json};
use thrust_core::Error;

const KIND: &str = "Player";
const FACE: [f32; 3] = [0.3, 0.12, 0.2];

pub fn recipe(flat: bool) -> &'static str {
    if flat { "character_flat" } else { "character" }
}

impl Work {
    pub(crate) fn add_person(&mut self, title: &str) {
        let mut controller = self.blank("CharacterController");
        let mut parts = Map::new();
        if self.flat {
            for (field, value) in [("stature", 1.0), ("radius", 0.4), ("feet", -0.5)] {
                controller[field] = value.into();
            }
            let mut sprite = self.blank("Sprite");
            sprite["color"] = json!([1.0, 0.55, 0.25]);
            parts.insert("Sprite".into(), sprite);
        }
        parts.insert("CharacterController".into(), controller);
        parts.insert("Body".into(), self.blank("Body"));
        self.add(title, parts, None, 0.0);
        let own = self.selection;
        if !self.flat {
            self.add_figure(own);
        }
        let camera = self.film_person(own);
        self.select(own);
        self.steer_person(own, &camera);
    }

    fn add_figure(&mut self, own: u32) {
        let figure = |name: &'static str, spot: [f32; 3], size: [f32; 3], shape: &str, color: [f32; 3]| {
            let (mut place, mut look) = (self.blank("Place"), self.blank("Look"));
            place["position"] = json!(spot);
            place["scale"] = json!(size);
            look["shape"] = shape.into();
            look["color"] = json!(color);
            json!({ "Name": { "text": self.t(name) }, "Place": place, "Look": look })
        };
        let bodies = [
            figure(
                "add.figure",
                [0.0, 0.9, 0.0],
                [0.6, 1.8, 0.6],
                "Cylinder",
                [0.9, 0.5, 0.25],
            ),
            figure("add.face", [0.0, 1.5, 0.28], FACE, "Box", [0.12, 0.13, 0.15]),
        ];
        self.add_below(own, bodies);
    }

    fn film_person(&mut self, own: u32) -> String {
        let name = self.document.state.find(own).map(|thing| thing.name().to_owned());
        let part = if self.flat { "Chase" } else { "CameraArm" };
        let field = if self.flat { "to" } else { "target" };
        let mut follows = self.blank(part);
        follows[field] = name.clone().into();
        let [spot, ..] = crate::work::local_of(&self.part(own, "Place").unwrap_or_default());
        self.lead_camera((part, follows), spot);
        let name = name.unwrap_or_default();
        let mut things = self.document.state.things.iter();
        let camera = things.find(|thing| {
            let target = thing.parts.get(part).and_then(|part| part.get(field));
            target.and_then(Value::as_str) == Some(&name)
        });
        camera.map_or_else(|| "Camera".into(), |thing| thing.name().to_owned())
    }

    fn steer_person(&mut self, own: u32, camera: &str) {
        let kinds = self.catalogue.get("parts").and_then(Value::as_array);
        let mut kinds = kinds.into_iter().flatten();
        if kinds.any(|part| part.get("name").and_then(Value::as_str) == Some(KIND)) {
            let blank = self.blank(KIND);
            return self.set_field(own, KIND, "", blank, "");
        }
        let made = self
            .project
            .add_script("scripts", KIND, recipe(self.flat), Tongue::Lua)
            .and_then(|(path, _)| {
                let text = std::fs::read_to_string(&path)
                    .map_err(Error::wrap("editor.script", path.display()))?
                    .replace("@CAMERA@", camera);
                crate::home::write_through(&path, text.as_bytes())
            });
        match made {
            Ok(()) => {
                self.give_later(KIND.into(), vec![own]);
                self.tell(
                    format!("{}: scripts/player.lua", self.t("script.made")),
                    Mood::Good,
                );
            }
            Err(error) => self.tell(error.message, Mood::Bad),
        }
    }

    fn add_below(&mut self, above: u32, bodies: [Value; 2]) {
        let first = self.document.fresh_id();
        self.edit("", |state| {
            for (id, parts) in (first..).zip(bodies) {
                state.things.push(std::sync::Arc::new(crate::document::Thing {
                    id,
                    parent: above,
                    parts: parts.as_object().cloned().unwrap_or_default(),
                    link: None,
                    order: Vec::new(),
                }));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_of_a_new_person_is_a_file_of_the_project() {
        for flat in [false, true] {
            let file = crate::project::templates()
                .join("scripts")
                .join(format!("{}.lua", recipe(flat)));
            let text = std::fs::read_to_string(file).unwrap();
            assert!(text.contains("local @KIND@ = part {"));
            assert_eq!(text.contains("@CAMERA@"), !flat);
        }
    }
}

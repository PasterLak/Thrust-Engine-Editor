use super::*;
use crate::desk::Drawing;
use crate::project::slug_of;
use thrust_play::shade::{Dial, Shade};

pub struct Shader {
    pub path: PathBuf,
    pub shade: Option<Shade>,
}

fn is_shader(path: &std::path::Path) -> bool {
    Tongue::of(path) == Tongue::Shader
}

pub fn usual(dial: &Dial) -> Value {
    match dial.usual[..] {
        [number] => number.into(),
        _ => dial.usual.clone().into(),
    }
}

impl Work {
    pub(super) fn meet_shaders(&mut self, paths: Vec<PathBuf>) {
        let mut found = std::collections::BTreeMap::new();
        for path in paths.into_iter().filter(|path| is_shader(path)) {
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let old = self.shaders.remove(&name).and_then(|old| old.shade);
            let shade = Shade::read(&text).ok().or(old);
            found.insert(name, Shader { path, shade });
        }
        self.shaders = found;
        self.desk.refresh();
        self.say(json!({ "do": "shaders" }));
    }

    pub fn shader_worn(&self) -> Option<(&Shader, Value)> {
        let value = self.material_value()?;
        let shader = self.shaders.get(text(&value, "shader"))?;
        let own = value.get("values").cloned();
        Some((shader, own.unwrap_or_else(|| json!({}))))
    }

    pub fn shader_color(&self, material: &Value) -> Option<[f32; 3]> {
        let shade = self.shaders.get(text(material, "shader"))?.shade.as_ref()?;
        let mut colors = shade
            .dials
            .iter()
            .filter(|dial| crate::inspector::is_color(&dial.name));
        let dial = colors.find(|dial| dial.usual.len() == 3)?;
        let own = material.get("values").and_then(|own| own.get(&dial.name));
        let color = numbers::<3>(own).or_else(|| numbers::<3>(Some(&usual(dial))))?;
        let most = color.into_iter().fold(1.0, f32::max);
        Some(color.map(|side| side / most))
    }

    pub(super) fn turn_dial(&mut self, name: &str, value: Value, merge: &str) {
        let Some((_, mut own)) = self.shader_worn() else {
            return;
        };
        if value.is_null() {
            own.as_object_mut().and_then(|own| own.remove(name));
        } else {
            own[name] = value;
        }
        self.change_material("values", own, merge);
    }

    pub(super) fn make_shader(&mut self, name: &str, recipe: &str) {
        let name = slug_of(name);
        let made = self
            .project
            .add_shader(&self.folder_for("shaders"), &name, recipe);
        let path = match made {
            Ok(path) => path,
            Err(error) => return self.tell(error.message, Mood::Bad),
        };
        if self.material.is_some() {
            self.change_material("shader", name.clone().into(), "");
        }
        self.open_code(&path, 1);
        let text = format!("{}: {name}", self.t("shader.made"));
        self.tell(text, Mood::Good);
    }

    pub fn draw_shader(&mut self, drawing: Drawing, now: f64) {
        let Some(page) = self.desk.page() else { return };
        let graph = if drawing == Drawing::Changed {
            crate::shades::Graph::read(&page.text.text).map(|(graph, _)| graph)
        } else {
            crate::shades::wrapped(&page.text.text)
        };
        match graph {
            Some(graph) => page.put_whole(&crate::shades::painted(&graph), now),
            None => self.tell(self.t("shades.wrong").to_owned(), Mood::Bad),
        }
    }

    pub(super) fn keep_flaws(&self) -> Vec<Problem> {
        let own = |problem: &&Problem| {
            problem
                .file
                .as_deref()
                .is_some_and(|path| is_shader(path) || Tongue::of(path).is_text())
        };
        self.problems.iter().filter(own).cloned().collect()
    }

    pub(super) fn hear_flaws(&mut self, message: &Value) {
        let name = text(message, "name");
        let path = match self.shaders.get(name) {
            Some(shader) => shader.path.clone(),
            None => self.project.places.home("shaders").join(format!("{name}.glsl")),
        };
        self.problems
            .retain(|problem| problem.file.as_ref() != Some(&path));
        for flaw in message
            .get("flaws")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let text = flaw.get(1).and_then(Value::as_str).unwrap_or_default();
            self.problems.push(Problem {
                severe: true,
                text: text.to_owned(),
                detail: String::new(),
                file: Some(path.clone()),
                line: flaw.get(0).and_then(Value::as_u64).unwrap_or(1) as u32,
            });
        }
    }
}

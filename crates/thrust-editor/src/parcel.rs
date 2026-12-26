use crate::library::Cargo;
use crate::palette::{is_model, is_picture};
use crate::settings::Form;
use crate::work::{Act, Work};
use serde_json::{Map, Value, json};
use thrust_ui::{Icon, Rect, Theme, Tone};
use thrust_wire::text;

const SIDES: [u32; 5] = [0, 256, 512, 1024, 2048];
const FILTERS: [&str; 3] = ["scene", "sharp", "smooth"];
const SYSTEMS: [&str; 3] = ["windows", "linux", "macos"];

fn sides(work: &Work) -> Vec<String> {
    let name = |side: &u32| {
        if *side == 0 {
            work.t("set.as_is").to_owned()
        } else {
            side.to_string()
        }
    };
    SIDES.iter().map(name).collect()
}

fn side_of(own: &Value) -> usize {
    let side = own.get("side").and_then(Value::as_u64).unwrap_or(0);
    SIDES
        .iter()
        .position(|known| u64::from(*known) == side)
        .unwrap_or(0)
}

impl Work {
    pub fn import_of(&self, path: &str) -> Value {
        let imports = self.project.settings.get("imports");
        imports
            .and_then(|imports| imports.get(path))
            .cloned()
            .unwrap_or_else(|| json!({}))
    }

    pub fn set_import(&mut self, path: &str, name: &str, value: Value, usual: &Value) {
        let imports = self.project.settings.get("imports").and_then(Value::as_object);
        let mut imports: Map<String, Value> = imports.cloned().unwrap_or_default();
        let own = imports.entry(path).or_insert_with(|| json!({}));
        if let Some(own) = own.as_object_mut() {
            if value == *usual {
                own.remove(name);
            } else {
                own.insert(name.to_owned(), value);
            }
            if own.is_empty() {
                imports.remove(path);
            }
        }
        self.set_project("imports", Value::Object(imports));
    }

    fn set_export(&mut self, name: &str, value: Value) {
        let own = self.project.settings.get("export").and_then(Value::as_object);
        let mut own: Map<String, Value> = own.cloned().unwrap_or_default();
        own.insert(name.to_owned(), value);
        self.set_project("export", Value::Object(own));
    }
}

pub fn export(form: &mut Form, work: &mut Work) {
    let own = work.project.settings.get("export").cloned().unwrap_or_default();
    let on = |name: &str| own.get(name).and_then(Value::as_bool) == Some(true);
    form.head(Icon::Play, work.t("set.game"));
    let full = work.project.settings.get("fullscreen").and_then(Value::as_bool) == Some(true);
    if form.toggle(work.t("set.full"), full) {
        work.set_project("fullscreen", json!(!full));
    }
    let icon = text(&own, "icon").to_owned();
    if let Some(next) = form.text(work.t("set.icon"), &icon, work.t("set.icon.hint")) {
        work.set_export("icon", next.trim().into());
    }
    let known = icon.is_empty() || work.assets.contains(&icon) && is_picture(&icon);
    form.note(work.t(if known { "set.icon.where" } else { "set.icon.none" }));
    form.head(Icon::Folder, work.t("set.files"));
    let names = sides(work);
    if let Some(index) = form.choice(work.t("set.side"), &names, side_of(&own)) {
        work.set_export("side", json!(SIDES[index]));
    }
    if form.toggle(work.t("set.used"), on("only_used")) {
        work.set_export("only_used", json!(!on("only_used")));
    }
    form.note(work.t("set.used.hint"));
    form.head(Icon::Export, work.t("set.to"));
    let mut row = form.rest.take_top(36.0).inset(0.0, 3.0);
    for system in SYSTEMS {
        if crate::kit::Kit::of(system).is_none() {
            continue;
        }
        let name = match system {
            "windows" => "Windows",
            "macos" => "macOS",
            _ => "Linux",
        };
        let place = row.take_left(form.ui.sign_width(name).max(110.0));
        row.take_left(6.0);
        if form
            .ui
            .sign_button(("export", system), place, Icon::Export, name, Tone::Plain)
        {
            work.settings = None;
            work.act(Act::Export(system));
        }
    }
}

pub fn import(form: &mut Form, work: &mut Work) {
    let path = work.imported.clone();
    let own = work.import_of(&path);
    form.head(Icon::Folder, &path);
    if is_model(&path) {
        let number = |name: &str, usual: f64| own.get(name).and_then(Value::as_f64).unwrap_or(usual) as f32;
        let (scale, turn) = (number("scale", 1.0), number("turn", 0.0));
        if let Some(next) = form.number(work.t("set.scale.added"), scale, 0.01, [0.0001, 10_000.0]) {
            work.set_import(&path, "scale", json!(next), &json!(1.0));
        }
        if let Some(next) = form.number(work.t("set.turn.added"), turn, 1.0, [-360.0, 360.0]) {
            work.set_import(&path, "turn", json!(next), &json!(0.0));
        }
        form.note(work.t("set.model.hint"));
        return;
    }
    let row = form.rest.take_top(150.0);
    let place = Rect::new(row.x, row.y + 4.0, 140.0, 140.0);
    let file = work.project.root.join("assets").join(&path);
    form.ui.draw.fill(place, 8.0, Theme::field());
    if let Some(cell) = work.thumbs.get(&file) {
        form.ui.draw.thumb(place.inset(4.0, 4.0), cell);
    }
    let filter = text(&own, "filter");
    let chosen = FILTERS.iter().position(|known| *known == filter).unwrap_or(0);
    let names = FILTERS.map(|name| work.word("filter", name));
    if let Some(index) = form.choice(work.t("set.filter"), &names, chosen) {
        work.set_import(&path, "filter", FILTERS[index].into(), &"scene".into());
    }
    let names = sides(work);
    if let Some(index) = form.choice(work.t("set.side"), &names, side_of(&own)) {
        work.set_import(&path, "side", json!(SIDES[index]), &json!(0));
    }
    form.note(work.t("set.side.hint"));
    for (name, key) in [("mipmaps", "set.mipmaps"), ("atlas", "set.atlas")] {
        let on = own.get(name).and_then(Value::as_bool) != Some(false);
        if form.toggle(work.t(key), on) {
            work.set_import(&path, name, json!(!on), &json!(true));
        }
    }
    form.note(work.t("set.atlas.hint"));
    let mut row = form.rest.take_top(36.0).inset(0.0, 3.0);
    let name = work.t("folder.material");
    let place = row.take_left(form.ui.sign_width(name));
    if form
        .ui
        .sign_button("import-material", place, Icon::Ball, name, Tone::Plain)
    {
        work.settings = None;
        work.act(Act::MaterialFrom(path.clone()));
    }
    row.take_left(6.0);
    let name = work.t("folder.put");
    let place = row.take_left(form.ui.sign_width(name));
    if form
        .ui
        .sign_button("import-put", place, Icon::Plus, name, Tone::Plain)
    {
        work.settings = None;
        work.act(Act::Put(Cargo::Texture(path)));
    }
}

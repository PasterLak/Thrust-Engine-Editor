use crate::builder::goods::Care;
use crate::builder::{has_sharp, place};
use crate::dialogs::{self, Goal};
use crate::kit::Kit;
use crate::library::Cargo;
use crate::palette::{self, is_model};
use crate::settings::Form;
use crate::signs;
use crate::work::{Act, Mood, Work};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;
use thrust_ui::{Icon, Rect, Theme, Tone};
use thrust_wire::text;

const SIDES: [u32; 5] = [0, 256, 512, 1024, 2048];
const ICON_ROOM: f32 = 38.0;
const FILTERS: [&str; 3] = ["scene", "sharp", "smooth"];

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

    fn ask_path(&mut self, goal: Goal) {
        if self.asked.is_some() {
            return;
        }
        let (title, near) = match goal {
            Goal::Icon => ("set.icon", self.project.places.home("assets")),
            Goal::Games => ("set.games", self.games.clone()),
        };
        self.asked = Some(dialogs::ask(goal, self.t(title), near));
    }

    pub fn poll_asked(&mut self) -> bool {
        let Some(asked) = &self.asked else {
            return false;
        };
        let answer = match asked.answer.try_recv() {
            Err(TryRecvError::Empty) => return false,
            answer => answer.ok().flatten(),
        };
        let goal = asked.goal;
        self.asked = None;
        match (goal, answer) {
            (_, None) => {}
            (Goal::Games, Some(folder)) => self.keep_games(Some(&folder)),
            (Goal::Icon, Some(file)) => match self.take_icon(&file) {
                Ok(name) => self.set_export("icon", name.into()),
                Err(error) => self.tell(format!("{}: {error}", file.display()), Mood::Bad),
            },
        }
        true
    }

    fn keep_games(&mut self, folder: Option<&Path>) {
        if let Err(error) = place::choose(&self.project.root, folder) {
            self.tell(error.message, Mood::Bad);
        }
        self.games = place::base(&self.project.root, &self.project.name);
    }

    fn take_icon(&self, file: &Path) -> std::io::Result<String> {
        let places = &self.project.places;
        let assets = places.home("assets");
        let own = file
            .canonicalize()?
            .strip_prefix(assets.canonicalize().unwrap_or_default())
            .ok()
            .map(|short| short.to_string_lossy().replace('\\', "/"));
        if let Some(own) = own.filter(|own| !own.is_empty() && assets.is_dir()) {
            return Ok(places.id("assets", &assets.join(own)));
        }
        let bytes = std::fs::read(file)?;
        image::load_from_memory(&bytes).map_err(std::io::Error::other)?;
        let part = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
        let (stem, end) = (part(file.file_stem()), part(file.extension()).to_lowercase());
        let names = (1..).map(|count| match count {
            1 => format!("{stem}.{end}"),
            _ => format!("{stem}_{count}.{end}"),
        });
        let fits = |path: &PathBuf| !path.exists() || std::fs::read(path).is_ok_and(|old| old == bytes);
        let to = names.map(|name| assets.join(name)).find(fits).unwrap_or_default();
        std::fs::create_dir_all(&assets)?;
        std::fs::write(&to, &bytes)?;
        Ok(places.id("assets", &to))
    }

    fn set_export(&mut self, name: &str, value: Value) {
        let own = self.project.settings.get("export").and_then(Value::as_object);
        let mut own: Map<String, Value> = own.cloned().unwrap_or_default();
        own.insert(name.to_owned(), value);
        self.set_project("export", Value::Object(own));
    }
}

pub fn export(form: &mut Form, work: &mut Work) {
    systems(form, work);
    let own = work.project.settings.get("export").cloned().unwrap_or_default();
    form.head(Icon::Play, work.t("set.game"));
    let full = work.project.settings.get("fullscreen").and_then(Value::as_bool) == Some(true);
    if form.toggle("set.full", full) {
        work.set_project("fullscreen", json!(!full));
    }
    let only_used = own.get("only_used").and_then(Value::as_bool) != Some(false);
    icon(form, work, text(&own, "icon"));
    games(form, work);
    form.head(Icon::Folder, work.t("set.files"));
    let names = sides(work);
    if let Some(index) = form.choice("set.side", &names, side_of(&own)) {
        work.set_export("side", json!(SIDES[index]));
    }
    if form.toggle("set.used", only_used) {
        work.set_export("only_used", json!(!only_used));
    }
    form.note(work.t("set.used.hint"));
    let cares = ["set.care.packed", "set.care.ready", "set.care.plain"].map(|key| work.t(key).to_owned());
    let care = Care::ALL.iter().position(|(care, _)| *care == Care::read(&own));
    if let Some(index) = form.choice("set.care", &cares, care.unwrap_or(0)) {
        work.set_export("files", json!(Care::ALL[index].1));
    }
    let foot = form.rest.take_bottom(44.0);
    finish(form, work, foot);
}

fn neat(path: &Path) -> String {
    path.display()
        .to_string()
        .replace('/', std::path::MAIN_SEPARATOR_STR)
}

fn button(form: &mut Form, row: &mut Rect, (key, icon, name): (&'static str, Icon, &str)) -> bool {
    let place = row.take_left(form.ui.sign_width(name).min(row.w));
    row.take_left(6.0);
    form.ui.sign_button(key, place, icon, name, Tone::Plain)
}

fn icon(form: &mut Form, work: &mut Work, icon: &str) {
    let mut row = form.row("set.icon");
    let place = Rect::new(row.x, row.y, 64.0, 64.0);
    form.rest.take_top(ICON_ROOM);
    form.ui.draw.fill(place, 8.0, Theme::field());
    let file = work.project.places.path("assets", icon);
    if !icon.is_empty()
        && let Some(cell) = work.thumbs.get(&file)
    {
        form.ui.draw.thumb(place.inset(4.0, 4.0), cell);
    }
    row.take_left(74.0);
    if button(
        form,
        &mut row,
        ("icon-choose", Icon::Folder, work.t("set.choose")),
    ) {
        work.ask_path(Goal::Icon);
    }
    if !icon.is_empty() && button(form, &mut row, ("icon-none", Icon::Trash, work.t("set.icon.off"))) {
        work.set_export("icon", "".into());
    }
    let below = Rect::new(
        place.x + 74.0,
        place.y + 36.0,
        row.x + row.w - place.x - 74.0,
        24.0,
    );
    let words = match (icon.is_empty(), file.is_file()) {
        (true, _) => work.t("set.icon.hint"),
        (false, true) => icon,
        (false, false) => work.t("set.icon.none"),
    };
    form.ui.draw.label(below, words, Theme::SMALL, Theme::soft(), 0.0);
}

fn games(form: &mut Form, work: &mut Work) {
    let mut row = form.row("set.games");
    if button(
        form,
        &mut row,
        ("games-choose", Icon::Folder, work.t("set.choose")),
    ) {
        work.ask_path(Goal::Games);
    }
    let usual = work.project.root.join("dist");
    if work.games != usual
        && button(
            form,
            &mut row,
            ("games-usual", Icon::Undo, work.t("set.games.usual")),
        )
    {
        work.keep_games(None);
    }
    let folder = neat(&work.games);
    form.note(&folder);
}

fn systems(form: &mut Form, work: &mut Work) {
    form.head(Icon::Export, work.t("set.to"));
    let row = form.rest.take_top(76.0);
    let wide = row.w / palette::TARGETS.len().max(1) as f32;
    for (index, (system, title)) in palette::TARGETS.iter().enumerate() {
        let place = Rect::new(row.x + index as f32 * wide, row.y + 2.0, wide - 8.0, 66.0);
        let kit = Kit::of(system);
        let held = form.ui.touch(thrust_ui::id(("target", *system)), place);
        let chosen = work.target == *system;
        let ground = if chosen || (held.over && kit.is_some()) {
            Theme::hover()
        } else {
            Theme::raised()
        };
        form.ui.draw.fill(place, Theme::RADIUS, ground);
        if chosen {
            form.ui.draw.frame(place, Theme::RADIUS, 2.0, Theme::accent());
        }
        let ink = if kit.is_some() {
            Theme::text()
        } else {
            Theme::faint()
        };
        let mut inner = place.inset(10.0, 9.0);
        let mark = inner.take_left(34.0);
        inner.take_left(10.0);
        let tint = if chosen { Theme::accent() } else { ink };
        form.ui.icon(signs::of_system(system), mark.center(), 30.0, tint);
        form.ui.draw.label(inner.take_top(24.0), title, 15.0, ink, 0.0);
        let state = match &kit {
            None => work.t("target.none").to_owned(),
            Some(kit) if kit.is_own() => work.t("target.own").to_owned(),
            Some(kit) => match kit.download(has_sharp(&work.project.root)) {
                Some(size) => format!("{}: {size} MB", work.t("target.loads")),
                None => work.t("target.ready").to_owned(),
            },
        };
        form.ui.draw.label(inner, &state, 11.0, Theme::soft(), 0.0);
        if kit.is_none() {
            form.ui.tooltip(held, place, &work.word("target", system));
        }
        if held.clicked && kit.is_some() {
            work.target = system;
        }
    }
}

fn finish(form: &mut Form, work: &mut Work, foot: Rect) {
    let mut row = foot.inset(0.0, 5.0);
    let name = work.t("act.export");
    let wide = form.ui.sign_width(name).max(150.0);
    let ready = Kit::of(work.target).is_some() && work.building.job.is_none();
    let tone = if ready { Tone::Main } else { Tone::Quiet };
    let place = row.take_right(wide);
    if form.ui.sign_button("export-now", place, Icon::Export, name, tone) && ready {
        work.act(Act::Export(work.target));
    }
    row.take_right(8.0);
    let folder = work.games.join(work.target);
    if folder.is_dir() {
        let name = work.t("target.open");
        let place = row.take_right(form.ui.sign_width(name));
        if form
            .ui
            .sign_button("export-folder", place, Icon::Folder, name, Tone::Plain)
        {
            crate::launch::show(&folder);
        }
    }
    let words = match (&work.building.job, &work.exported) {
        (Some(job), _) => {
            let seconds = (work.now - work.building.since).max(0.0);
            format!("{job}  {}  {seconds:.0} s", work.building.name)
        }
        (None, Some(path)) => format!("{} {}", work.t("state.exported"), neat(path)),
        _ => neat(&folder),
    };
    form.ui.draw.label(row, &words, Theme::SMALL, Theme::soft(), 0.0);
}

pub fn import(form: &mut Form, work: &mut Work) {
    let path = work.imported.clone();
    let own = work.import_of(&path);
    form.head(Icon::Folder, &path);
    if is_model(&path) {
        let number = |name: &str, usual: f64| own.get(name).and_then(Value::as_f64).unwrap_or(usual) as f32;
        let (scale, turn) = (number("scale", 1.0), number("turn", 0.0));
        if let Some(next) = form.number("set.scale.added", scale, 0.01, [0.0001, 10_000.0]) {
            work.set_import(&path, "scale", json!(next), &json!(1.0));
        }
        if let Some(next) = form.number("set.turn.added", turn, 1.0, [-360.0, 360.0]) {
            work.set_import(&path, "turn", json!(next), &json!(0.0));
        }
        form.note(work.t("set.model.hint"));
        return;
    }
    let row = form.rest.take_top(150.0);
    let place = Rect::new(row.x, row.y + 4.0, 140.0, 140.0);
    let file = work.project.places.home("assets").join(&path);
    form.ui.draw.fill(place, 8.0, Theme::field());
    if let Some(cell) = work.thumbs.get(&file) {
        form.ui.draw.thumb(place.inset(4.0, 4.0), cell);
    }
    let filter = text(&own, "filter");
    let chosen = FILTERS.iter().position(|known| *known == filter).unwrap_or(0);
    let names = FILTERS.map(|name| work.word("filter", name));
    if let Some(index) = form.choice("set.filter", &names, chosen) {
        work.set_import(&path, "filter", FILTERS[index].into(), &"scene".into());
    }
    let names = sides(work);
    if let Some(index) = form.choice("set.side", &names, side_of(&own)) {
        work.set_import(&path, "side", json!(SIDES[index]), &json!(0));
    }
    form.note(work.t("set.side.hint"));
    for (name, key) in [("mipmaps", "set.mipmaps"), ("atlas", "set.atlas")] {
        let on = own.get(name).and_then(Value::as_bool) != Some(false);
        if form.toggle(key, on) {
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

use crate::arrange::ORDERS;
use crate::drawer::Tab;
use crate::kit::Kit;
use crate::library::Cargo;
use crate::making;
use crate::project::{DRAWN, RECIPES, SHADERS};
use crate::settings::Page;
use crate::signs;
use crate::tongue::Tongue;
use crate::words::{Language, in_english};
use crate::work::{Act, Deed, Spot, Work};
use serde_json::Value;
use thrust_ui::{Icon, Rect, Theme, Tone, Typed, Ui, id, with_alpha};
use thrust_wire::text;

const SHOWN: usize = 11;
const ROW: f32 = 34.0;
const LIST: &str = "palette-rows";
const USUAL: [&str; 12] = [
    "Body",
    "Look",
    "Sprite",
    "Text",
    "Lamp",
    "Camera",
    "Sound",
    "Collider",
    "CharacterController",
    "Actor",
    "Sparks",
    "Signals",
];
pub const SHAPES: [&str; 5] = ["Box", "Ball", "Cylinder", "Cone", "Plane"];
pub const TARGETS: [(&str, &str); 5] = [
    ("windows", "Windows"),
    ("linux", "Linux"),
    ("macos", "macOS"),
    ("android", "Android"),
    ("vr", "VR"),
];

#[derive(Clone, PartialEq, Debug)]
pub enum Mode {
    All,
    Add,
    Part,
    Script,
    Scene,
    SceneCopy,
    Material,
    Language,
    Shader,
    Rules,
    Check,
    Mind,
    Parent,
    Thing(String, String),
    File(String, String),
    Folder(String),
    Fresh(String),
    Name(Spot),
}

pub struct Palette {
    pub mode: Mode,
    chosen: usize,
    fresh: bool,
}

pub struct Entry {
    pub title: String,
    pub detail: String,
    pub act: Act,
}

impl Palette {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            chosen: 0,
            fresh: true,
        }
    }
}

pub fn score(title: &str, wanted: &str) -> Option<i32> {
    let title: Vec<char> = title.to_lowercase().chars().collect();
    let mut place = 0;
    let mut points = 0;
    let mut before = None;
    for letter in wanted
        .to_lowercase()
        .chars()
        .filter(|letter| !letter.is_whitespace())
    {
        let found = (place..title.len()).find(|index| title[*index] == letter)?;
        let starts = found == 0 || !title[found - 1].is_alphanumeric();
        points += if before == Some(found) {
            6
        } else if starts {
            4
        } else {
            -(found.min(8) as i32) / 4
        };
        place = found + 1;
        before = Some(place);
    }
    Some(points * 8 - title.len() as i32 / 4)
}

pub fn is_model(path: &str) -> bool {
    let path = path.to_lowercase();
    path.ends_with(".gltf") || path.ends_with(".glb")
}

pub fn is_picture(path: &str) -> bool {
    let path = path.to_lowercase();
    [".png", ".jpg", ".jpeg"].iter().any(|end| path.ends_with(end))
}

pub fn is_film(path: &str) -> bool {
    path.to_lowercase().ends_with(".ivf")
}

pub fn is_foreign_film(path: &str) -> bool {
    let kind = path.rsplit_once('.').map_or("", |(_, kind)| kind).to_lowercase();
    ["mp4", "m4v", "mov", "mkv", "webm", "avi"].contains(&kind.as_str())
}

pub fn is_scan(path: &str) -> bool {
    let path = path.to_lowercase();
    path.ends_with(".ply") || path.ends_with(".splat")
}

pub fn is_sky(path: &str) -> bool {
    path.to_lowercase().ends_with(".hdr")
}

pub fn is_sound(path: &str) -> bool {
    let path = path.to_lowercase();
    [".wav", ".ogg", ".mp3", ".flac"]
        .iter()
        .any(|end| path.ends_with(end))
}

fn additions(work: &Work, out: &mut Vec<Entry>) {
    let add = work.t("add");
    for (group, kind) in making::kinds(work.flat) {
        out.push(Entry {
            title: format!("{add}: {}", work.word("add", kind)),
            detail: group.map_or(String::new(), |group| work.word("group", group.name)),
            act: Act::Add(kind),
        });
    }
    for path in work.assets.iter().filter(|path| is_model(path)) {
        out.push(Entry {
            title: format!("{add}: {path}"),
            detail: String::new(),
            act: Act::Put(Cargo::Model(path.clone())),
        });
    }
    for path in &work.prefabs {
        let name = path
            .file_stem()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        out.push(Entry {
            title: format!("{add}: {name}"),
            detail: work.t("prefab").into(),
            act: Act::Put(Cargo::Prefab(path.clone())),
        });
    }
}

fn parts(work: &Work, among: bool, out: &mut Vec<Entry>) {
    let Some(thing) = work.selected() else { return };
    let add = work.t("inspector.add");
    let kinds = work.catalogue.get("parts").and_then(Value::as_array);
    let mut names: Vec<_> = kinds
        .into_iter()
        .flatten()
        .map(|kind| text(kind, "name"))
        .collect();
    let usual = |name: &str| {
        let place = USUAL.iter().position(|own| *own == name);
        place.unwrap_or(USUAL.len())
    };
    names.sort_by_key(|name| (usual(name), making::group_of(name)));
    for name in names {
        if !thing.parts.contains_key(name) {
            let title = work.word("part", name);
            out.push(Entry {
                title: if among {
                    format!("{add}: {title}")
                } else {
                    title.to_string()
                },
                detail: match making::group_of(name) {
                    Some(group) => format!("{} · {name}", work.word("group", making::GROUPS[group].name)),
                    None => name.to_owned(),
                },
                act: Act::AddPart(name.to_owned()),
            });
        }
    }
}

fn commands(work: &Work, out: &mut Vec<Entry>) {
    let play = if work.playing {
        work.t("act.pause")
    } else {
        work.t("act.play")
    };
    let rows = [
        (play, "F5", Act::Play),
        (work.t("act.here"), "Shift+F6", Act::PlayHere),
        (work.t("act.stop"), "Shift+F5", Act::Stop),
        (work.t("act.step"), "F10", Act::Step),
        (work.t("act.undo"), "Ctrl+Z", Act::Undo),
        (work.t("act.redo"), "Ctrl+Shift+Z", Act::Redo),
        (work.t("act.duplicate"), "Ctrl+D", Act::Duplicate),
        (work.t("act.rows"), "", Act::Rows),
        (work.t("act.join"), "", Act::Join),
        (work.t("act.wire"), "", Act::Wire),
        (work.t("act.drop"), "End", Act::Drop),
        (work.t("view.keep"), "", Act::KeepView),
        (work.t("act.copy"), "Ctrl+C", Act::Copy),
        (work.t("act.paste"), "Ctrl+V", Act::Paste),
        (work.t("act.all"), "Ctrl+A", Act::SelectAll),
        (work.t("act.prefab"), "", Act::SavePrefab),
        (work.t("act.delete"), "Delete", Act::Delete),
        (work.t("act.rename"), "F2", Act::Rename),
        (work.t("act.focus"), "F", Act::Focus),
        (work.t("act.game"), "F6", Act::Game),
        (work.t("board.open"), "", Act::Board(crate::board::Craft::Toggle)),
        (work.t("act.camera"), "", Act::Camera),
        (work.t("act.parent"), "", Act::Ask(Mode::Parent)),
        (work.t("act.unparent"), "", Act::SetParent(0)),
        (work.t("act.script"), "", Act::Ask(Mode::Script)),
        (work.t("make.shader"), "", Act::Ask(Mode::Shader)),
        (work.t("make.rules"), "", Act::Ask(Mode::Rules)),
        (work.t("make.check"), "", Act::Ask(Mode::Check)),
        (work.t("make.mind"), "", Act::Ask(Mode::Mind)),
        (work.t("make.scene"), "", Act::Ask(Mode::Scene)),
        (work.t("make.copy"), "", Act::Ask(Mode::SceneCopy)),
        (work.t("make.material"), "", Act::Ask(Mode::Material)),
        (work.t("make.language"), "", Act::Ask(Mode::Language)),
        (work.t("set.project"), "", Act::Settings(Page::Project)),
        (work.t("set.export"), "", Act::Settings(Page::Export)),
        (work.t("set.editor"), "Ctrl+,", Act::Settings(Page::Editor)),
        (work.t("act.save"), "Ctrl+S", Act::Save),
        (work.t("set.snap"), "Ctrl+G", Act::Snap),
        (work.t("set.grid"), "", Act::Grid),
        (work.t("buffers"), "", Act::Buffers),
        (work.t("keys"), "F1", Act::Keys),
        (work.t("side.top"), "", Act::LookFrom(0.0, -1.55)),
        (work.t("side.front"), "", Act::LookFrom(0.0, 0.0)),
        (
            work.t("side.right"),
            "",
            Act::LookFrom(std::f32::consts::FRAC_PI_2, 0.0),
        ),
        (work.t("act.code"), "F4", Act::OpenCode),
        (work.t("act.outside"), "", Act::OpenOutside),
        (work.t("act.agents"), "", Act::Agents),
        (work.t("act.assets"), "", Act::OpenAssets),
        (work.t("act.build"), "F7", Act::Build),
        (work.t("act.try"), "", Act::Try),
        (work.t("act.bake"), "", Act::Bake),
        (work.t("act.unbake"), "", Act::Unbake),
        (work.t("act.stop_bake"), "", Act::StopBake),
        (work.t("act.shape"), "", Act::Shape),
        (work.t("set.render"), "", Act::Settings(Page::Render)),
        (work.t("act.render"), "", Act::Render),
        (work.t("set.keys"), "", Act::Settings(Page::Keys)),
        (work.t("set.headset"), "", Act::Settings(Page::Headset)),
        (work.t("act.wear"), "", Act::Wear),
        (work.t("act.together"), "", Act::Together),
        (work.t("act.log"), "F8", Act::Log),
        (work.t("drawer.search"), "Ctrl+Shift+F", Act::Search),
        (work.t("drawer.files"), "F9", Act::Open(Tab::Files)),
        (work.t("drawer.library"), "", Act::Open(Tab::Library)),
        (work.t("things.open"), "", Act::FoldAll(false)),
        (work.t("things.fold"), "", Act::FoldAll(true)),
        (work.t("drawer.motion"), "", Act::Open(Tab::Motion)),
        (work.t("act.key"), "I", Act::Key),
        (work.t("act.unkey"), "Alt+I", Act::Unkey),
        (work.t("drawer.speed"), "", Act::Open(Tab::Speed)),
        (work.t("drawer.history"), "", Act::Open(Tab::History)),
        (work.t("drawer.versions"), "", Act::Open(Tab::Versions)),
        (work.t("act.restart"), "", Act::Restart),
        (work.t("act.stop.build"), "", Act::StopBuild),
        (work.t("pane.usual"), "", Act::UsualLayout),
        (work.t("act.language"), "", Act::Language),
        (work.t("act.close"), "", Act::Close),
    ];
    for (title, keys, act) in rows {
        out.push(Entry {
            title: title.into(),
            detail: keys.into(),
            act,
        });
    }
    if work.selected().is_some() {
        out.extend(ORDERS.iter().map(|(order, key)| Entry {
            title: work.t(key).into(),
            detail: String::new(),
            act: Act::Arrange(*order),
        }));
    }
    for (system, title) in TARGETS {
        let kit = Kit::of(system);
        out.push(Entry {
            title: format!("{}: {title}", work.t("act.export")),
            detail: match kit.map(|kit| kit.download(false)) {
                Some(Some(size)) => format!("{}: {size} MB", work.t("target.download")),
                Some(None) => work.t("target.here").into(),
                None => work.word("target", system),
            },
            act: Act::ExportTo(system),
        });
    }
}

fn scenes(work: &Work, out: &mut Vec<Entry>) {
    for name in work.scenes.iter().filter(|name| **name != work.scene) {
        out.push(Entry {
            title: format!("{}: {name}", work.t("scene.open")),
            detail: String::new(),
            act: Act::OpenScene(name.clone()),
        });
    }
}

fn things(work: &Work, out: &mut Vec<Entry>, act: fn(u32) -> Act) {
    for thing in &work.document.state.things {
        out.push(Entry {
            title: thing.name().to_owned(),
            detail: work.t("things").into(),
            act: act(thing.id),
        });
    }
}

fn named(work: &Work, mode: &Mode, name: &str) -> Vec<Entry> {
    if name.is_empty() {
        return Vec::new();
    }
    let entry = |title: String, act: Act| Entry {
        title: format!("{title}: {name}"),
        detail: String::new(),
        act,
    };
    let own = name.to_owned();
    match mode {
        Mode::Script => {
            let mut tongues = Tongue::ALL;
            if let Some(own) = work.own_tongue() {
                tongues.sort_by_key(|tongue| *tongue != own);
            }
            let plain = tongues.map(|tongue| (tongue, RECIPES[0]));
            let filled = tongues.into_iter();
            let filled = filled.flat_map(|tongue| RECIPES[1..].iter().map(move |recipe| (tongue, *recipe)));
            let all = plain.into_iter().chain(filled);
            let made = all.map(|(tongue, recipe)| Entry {
                detail: tongue.title().to_owned(),
                ..entry(
                    work.word("recipe", recipe).to_owned(),
                    Act::MakeScript(own.clone(), recipe, tongue),
                )
            });
            made.collect()
        }
        Mode::Shader => {
            let all = DRAWN.iter().chain(&SHADERS).copied();
            let made = all.map(|recipe| Entry {
                detail: if DRAWN.contains(&recipe) { "" } else { "GLSL" }.into(),
                ..entry(work.word("shader", recipe), Act::MakeShader(own.clone(), recipe))
            });
            made.collect()
        }
        Mode::Rules => vec![entry(
            work.t("make.rules").into(),
            Act::MakeText(Tongue::Rules, own),
        )],
        Mode::Check => vec![entry(work.t("make.check").into(), Act::MakeCheck(own))],
        Mode::Mind => vec![entry(
            work.t("make.mind").into(),
            Act::MakeText(Tongue::Minds, own),
        )],
        Mode::Scene => vec![entry(work.t("make.scene").into(), Act::NewScene(own, false))],
        Mode::Language => vec![entry(work.t("make.language").into(), Act::Translate(own))],
        Mode::Folder(folder) => vec![entry(
            work.t("folder.new").into(),
            Act::NewFolder(folder.clone(), own),
        )],
        Mode::Fresh(folder) => vec![entry(
            work.t("file.new").into(),
            Act::NewFile(folder.clone(), own),
        )],
        Mode::Name(spot) => vec![entry(
            work.t("act.rename").into(),
            Act::Disk(Deed::Name(own), spot.clone()),
        )],
        Mode::SceneCopy => vec![entry(work.t("make.copy").into(), Act::NewScene(own, true))],
        _ => vec![entry(work.t("make.material").into(), Act::NewMaterial(own))],
    }
}

pub fn entries(work: &Work, mode: &Mode, wanted: &str) -> Vec<Entry> {
    let mut all = Vec::new();
    match mode {
        Mode::All => {
            commands(work, &mut all);
            additions(work, &mut all);
            parts(work, true, &mut all);
            scenes(work, &mut all);
            if !wanted.is_empty() {
                things(work, &mut all, Act::Select);
            }
        }
        Mode::Add => additions(work, &mut all),
        Mode::Part => parts(work, false, &mut all),
        Mode::Script
        | Mode::Shader
        | Mode::Rules
        | Mode::Check
        | Mode::Mind
        | Mode::Scene
        | Mode::SceneCopy
        | Mode::Material
        | Mode::Language
        | Mode::Folder(_)
        | Mode::Fresh(_)
        | Mode::Name(_) => {
            return named(work, mode, wanted.trim());
        }
        Mode::Parent => things(work, &mut all, Act::SetParent),
        Mode::Thing(part, field) => {
            all.push(Entry {
                title: work.t("refs.none").into(),
                detail: String::new(),
                act: Act::SetField(part.clone(), field.clone(), "".into()),
            });
            let things = crate::refs::choices(work, part, field).into_iter();
            all.extend(things.map(|(id, title)| Entry {
                title,
                detail: String::new(),
                act: Act::PointAt(part.clone(), field.clone(), id),
            }));
        }
        Mode::File(part, field) if matches!(field.as_str(), "material" | "snow_material") => {
            let names = work.document.state.materials.keys();
            all.extend(names.map(|name| Entry {
                title: name.replace('_', " "),
                detail: String::new(),
                act: Act::SetField(part.clone(), field.clone(), name.clone().into()),
            }));
        }
        Mode::File(part, field) => {
            let fits = match field.as_str() {
                "model" => is_model,
                "file" if part == "Scan" => is_scan,
                "file" if part == "Screen" => is_film,
                "file" if part == "Scatter" => |path: &str| path.ends_with(".scatter"),
                "file" if matches!(part.as_str(), "Decals" | "Rooms") => |path: &str| path.ends_with(".json"),
                "light" => |path: &str| path.ends_with(".bin") || path.ends_with(".light"),
                "file" if part == "Profile" => |path: &str| path.to_lowercase().ends_with(".ies"),
                "file" => is_sound,
                "over_sound" | "click_sound" | "song" | "layer_2" | "layer_3" | "layer_4" => is_sound,
                "sky" => is_sky,
                _ => is_picture,
            };
            let files = work.assets.iter().filter(|path| fits(path));
            all.extend(files.map(|path| Entry {
                title: path.clone(),
                detail: String::new(),
                act: Act::SetField(part.clone(), field.clone(), path.clone().into()),
            }));
        }
    }
    let mut ranked: Vec<_> = all
        .into_iter()
        .filter_map(|entry| {
            let whole = entry.title.to_lowercase() == wanted.trim().to_lowercase();
            let own = score(&entry.title, wanted);
            let points = own.or_else(|| {
                let foreign = work.language != Language::English;
                foreign.then(|| score(&in_english(work.language, &entry.title), wanted))?
            });
            Some((points? + 100 * i32::from(whole), entry))
        })
        .collect();
    if !wanted.is_empty() {
        ranked.sort_by_key(|(points, _)| -points);
    }
    ranked.into_iter().map(|(_, entry)| entry).collect()
}

pub fn show(ui: &mut Ui, work: &mut Work) {
    let Some(mut palette) = work.palette.take() else {
        return;
    };
    let name = "palette-field";
    if std::mem::take(&mut palette.fresh) {
        let known = match &palette.mode {
            Mode::Name(spot) => work.label_of(spot),
            mode => crate::names::suggested(work, mode),
        };
        ui.focus(name, &known);
        ui.scroll_to(LIST, 0.0);
    }
    let width = 620f32.min(ui.screen.w - 40.0);
    let place = Rect::new(
        (ui.screen.w - width) * 0.5,
        ui.screen.h * 0.14,
        width,
        56.0 + ROW * SHOWN as f32,
    );
    let started = ui.pressed() && !place.contains(ui.pointer.at) || ui.right_pressed();
    if ui.take(Typed::Escape) || started {
        ui.stop_typing();
        ui.open_modal(place);
        ui.close_modal();
        return;
    }
    let (up, down, enter) = (ui.take(Typed::Up), ui.take(Typed::Down), ui.take(Typed::Enter));
    ui.open_modal(place);
    ui.draw.fill(ui.screen, 0.0, [0, 0, 0, 90]);
    ui.draw.shadow(place, 12.0, 24.0);
    ui.draw.fill(place, 12.0, Theme::panel());
    ui.draw.frame(place, 12.0, 1.0, Theme::edge());
    let mut rest = place.inset(10.0, 10.0);
    let hint = match palette.mode {
        Mode::Script => work.t("palette.script"),
        Mode::Shader => work.t("palette.shader"),
        Mode::Rules => work.t("palette.rules"),
        Mode::Check => work.t("palette.check"),
        Mode::Mind => work.t("palette.mind"),
        Mode::Scene | Mode::SceneCopy => work.t("palette.scene"),
        Mode::Material => work.t("palette.material"),
        Mode::Language => work.t("palette.language"),
        Mode::Folder(_) | Mode::Name(_) => work.t("palette.name"),
        Mode::Fresh(_) => work.t("palette.file"),
        Mode::File(_, ref field) if field == "material" => work.t("palette.finish"),
        Mode::File(..) => work.t("palette.pick"),
        Mode::Parent => work.t("palette.parent"),
        Mode::Thing(..) => work.t("refs.tip"),
        _ => work.t("palette.hint"),
    };
    if ui.live_field(name, rest.take_top(36.0), hint) {
        palette.chosen = 0;
        ui.scroll_to(LIST, 0.0);
    }
    let wanted = ui.typed_in(name).unwrap_or_default().to_owned();
    let entries = entries(work, &palette.mode, &wanted);
    let last = entries.len().saturating_sub(1);
    if down {
        palette.chosen = (palette.chosen + 1).min(last);
    }
    if up {
        palette.chosen = palette.chosen.saturating_sub(1);
    }
    palette.chosen = palette.chosen.min(last);
    let mut picked = enter.then_some(palette.chosen);
    rest.take_top(6.0);
    let view = Rect::new(rest.x, rest.y, rest.w, ROW * (SHOWN - 1) as f32);
    if up || down {
        let (top, own) = (ui.scrolled(LIST), palette.chosen as f32 * ROW);
        ui.scroll_to(LIST, top.min(own).max(own + ROW - view.h));
    }
    let offset = ui.scroll(LIST, view, entries.len() as f32 * ROW);
    ui.draw.push_clip(view);
    rest = Rect::new(view.x, view.y - offset, view.w, view.h + offset + ROW);
    let naming = matches!(
        palette.mode,
        Mode::Script
            | Mode::Shader
            | Mode::Rules
            | Mode::Check
            | Mode::Mind
            | Mode::Scene
            | Mode::SceneCopy
            | Mode::Material
            | Mode::Language
            | Mode::Folder(_)
            | Mode::Fresh(_)
            | Mode::Name(_)
    );
    if entries.is_empty() && !naming {
        ui.draw.label(
            rest.take_top(ROW),
            work.t("palette.empty"),
            Theme::SIZE,
            Theme::faint(),
            0.5,
        );
    }
    for (index, entry) in entries.iter().enumerate() {
        let row = rest.take_top(ROW);
        if row.bottom() < view.y || row.y > view.bottom() {
            continue;
        }
        let held = if ui.over(view) {
            ui.touch(
                id(("palette", index)),
                Rect::new(row.x, row.y, row.w - 12.0, row.h),
            )
        } else {
            thrust_ui::Held::default()
        };
        if held.over && ui.movement() != [0.0; 2] {
            palette.chosen = index;
        }
        if index == palette.chosen {
            ui.draw.fill(row, Theme::RADIUS, with_alpha(Theme::accent(), 46));
        }
        if held.clicked {
            picked = Some(index);
        }
        let mut line = row.inset(12.0, 0.0);
        let mark = line.take_left(18.0);
        if let Some(icon) = signs::of_act(&entry.act) {
            let ink = if index == palette.chosen {
                Theme::accent()
            } else {
                Theme::soft()
            };
            ui.icon(icon, mark.center(), 14.0, ink);
        }
        line.take_left(10.0);
        let wide = ui.draw.width(&entry.detail, Theme::SMALL).min(line.w * 0.5);
        let detail = line.take_right(wide + 1.0);
        ui.draw
            .label(detail, &entry.detail, Theme::SMALL, Theme::faint(), 1.0);
        ui.draw.label(line, &entry.title, Theme::SIZE, Theme::text(), 0.0);
    }
    ui.draw.pop_clip();
    ui.close_modal();
    match picked.and_then(|index| entries.into_iter().nth(index)) {
        Some(entry) => {
            ui.stop_typing();
            work.act(entry.act);
        }
        None => work.palette = Some(palette),
    }
}

pub fn open_button(ui: &mut Ui, work: &mut Work, rect: Rect) {
    let text = format!("{}   Ctrl K", work.t("act.palette"));
    if ui.sign_button("open-palette", rect, Icon::Search, &text, Tone::Plain) {
        work.act(Act::Ask(Mode::All));
    }
    let held = ui.touch(thrust_ui::id("open-palette"), rect);
    ui.tooltip(held, rect, work.t("hint.palette"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_starts_and_runs_win() {
        assert!(score("Add: Box", "box") > score("Rebuild on exit", "box"));
        assert!(score("Дублировать", "дуб").is_some());
        assert!(score("Play", "plq").is_none());
    }
}

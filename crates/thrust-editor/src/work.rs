mod acts;
mod bakery;
mod bonds;
mod disk;
mod extra;
mod files;
mod link;
mod minds;
mod opening;
mod pace;
mod packs;
mod recovery;
mod rules;
pub use rules::wrong;
mod safe;
mod scene;
mod shades;
mod shelf;
pub mod swap;
mod tries;
mod turns;

use crate::builder::{Builder, Job, News, Problem};
use crate::colors::Picker;
use crate::desk::Desk;
use crate::desk::disk::CLASH;
use crate::dock::Pane;
use crate::document::{Document, State, Thing};
use crate::drawer::Tab;
use crate::graphs::Graph;
use crate::home::Prefs;
pub use crate::library::Aim;
use crate::library::{Cargo, Library};
use crate::menu::{Menu, for_selection};
use crate::palette::{Mode, Palette};
use crate::project::{DAMAGED, Project};
use crate::reel::Reel;
use crate::remarks::Remarks;
use crate::rendering::Rendering;
use crate::rows::Rows;
use crate::saver::Saver;
use crate::settings::Page;
use crate::speed::Speed;
use crate::stage::{Spare, Stage};
use crate::terminal::{Terminal, Voice};
use crate::thumbs::Thumbs;
use crate::tongue::Tongue;
use crate::tree::{Crowd, Listed};
use crate::view::{Flight, matrix};
use crate::watch::{Changes, watch};
use crate::words::{Language, find};
use crate::{gizmo, launch};
pub use bonds::Bond;
pub use disk::{Deed, Spot, above, inside, last};
pub use files::{MATERIAL, blank_material};
pub use opening::{Materials, Opened};
use serde_json::{Map, Value, json};
pub use shades::usual as usual_of;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use thrust_core::Result;
use thrust_core::math::{Affine3A, Vec3};
use thrust_ui::{Finger, Rect};
use thrust_wire::{Message, Picture, View, number, numbers, text};

const COVER_WAIT: f64 = 6.0;
const COVER_PAUSE: f64 = 30.0;
const SAVE_PAUSE: f64 = 0.4;
const SAVE_AGAIN: f64 = 5.0;
const NOTICE: f64 = 4.0;
const YOUNG: f32 = 3.0;

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Play,
    PlayHere,
    Full,
    Desk(thrust_ui::Stroke),
    Hunt(String),
    Stop,
    Step,
    Rewind(u32),
    Undo,
    Redo,
    Delete,
    Duplicate,
    Rows,
    Join,
    Wire,
    Unwire(&'static str, usize),
    MoreWire(&'static str),
    Drop,
    Bake,
    Unbake,
    StopBake,
    Shape,
    Render,
    RenderEnough,
    Together,
    Wear,
    TakeOff,
    Peek(usize),
    Focus,
    Rename,
    RenameHere,
    Game,
    Ask(Mode),
    MakeScript(String, &'static str, Tongue),
    NewScene(String, bool),
    OpenScene(String),
    StartWith(String),
    NewMaterial(String),
    Translate(String),
    EditMaterial(String),
    DeleteMaterial(String),
    Settings(Page),
    Import(String),
    MakeText(Tongue, String),
    MakeCheck(String),
    Agents,
    Try,
    Replay(usize),
    Show(crate::checks::Place),
    MakeShader(String, &'static str),
    Save,
    Snap,
    Grid,
    LookFrom(f32, f32),
    KeepView,
    GoView(usize),
    ForgetViews,
    OpenAssets,
    NewFolder(String, String),
    NewFile(String, String),
    Enter(String),
    Back,
    Disk(Deed, Spot),
    Restore,
    Reveal(PathBuf),
    MaterialFrom(String),
    Fetch(Cargo, Aim),
    CopyLog,
    CopyText(String),
    ClearLog,
    Arranging,
    FoldAll(bool),
    Key,
    Unkey,
    KeyField(String, String),
    Curve(thrust_play::Curve),
    Bond(Bond),
    Arrange(crate::arrange::Order),
    Keys,
    Widen(Pane),
    Shut(Pane),
    OpenCode,
    OpenOutside,
    OpenFile(PathBuf, u32),
    NewBlock,
    Turn(PathBuf),
    Build,
    Close,
    Language,
    Log,
    Open(Tab),
    Pane(Pane),
    UsualLayout,
    SetParent(u32),
    Board(crate::board::Craft),
    Answer(crate::question::Answer),
    Restart,
    StopBuild,
    Versions(crate::versions::Deed),
    Camera,
    Export(&'static str),
    ExportTo(&'static str),
    Limb(crate::limbs::Limb),
    Shell(crate::shell::Deed),
    OpenShell,
    Search,
    PointAt(String, String, u32),
    Shelf(crate::shelves::Shelf),
    Buffers,
    Buffer(&'static str),
    Add(&'static str),
    AddInside(&'static str),
    Nested(thrust_ui::Icon),
    Hide(bool),
    Put(Cargo),
    Copy,
    Paste,
    SavePrefab,
    SelectAll,
    Speed(f32),
    AddPart(String),
    RemovePart(String),
    SetField(String, String, Value),
    Reset(String, String),
    Graph(String, String),
    Jump(usize),
    Select(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Good,
    Bad,
}

#[derive(Default)]
pub struct Building {
    pub job: Option<Job>,
    pub name: String,
    pub count: u32,
    pub since: f64,
    pub failed: bool,
}

type Planned = ((u64, u32), HashMap<u32, thrust_play::Laid>);

pub struct Work {
    pub project: Project,
    pub document: Document,
    pub language: Language,
    saver: Saver,
    builder: Builder,
    pub(crate) stage: Option<Stage>,
    spare: Option<Spare>,
    changes: Receiver<Changes>,
    pub doing: (String, u64),
    pub asked_stage: f64,
    pub catalogue: Value,
    pub moves: std::collections::HashMap<String, Vec<String>>,
    pub joints: std::collections::HashMap<String, Vec<String>>,
    pub light: String,
    pub baked: String,
    pub bakery: bakery::Bakery,
    pub tries: tries::Tries,
    pub light_trouble: String,
    pub rendering: Rendering,
    pub goggles: crate::goggles::Goggles,
    pub pair: crate::pair::Pair,
    pub newest: u32,
    pub hauled: Option<(u32, [f32; 2], [f32; 2])>,
    pub laid: std::collections::HashMap<u32, thrust_play::Laid>,
    pub over_game: bool,
    pub added: Option<String>,
    pub status: Value,
    pub live: Value,
    pub selection: u32,
    pub focusing: bool,
    pub also: Vec<u32>,
    pub problems: Vec<Problem>,
    lines: thrust_play::minds::Lines,
    pub plans: Vec<crate::plans::Plan>,
    pub terminal: Terminal,
    pub building: Building,
    pub flight: Flight,
    pub through_game: bool,
    pub captured: bool,
    pub typed: String,
    pub playing: bool,
    pub running: bool,
    pub assets: Vec<String>,
    pub folders: Vec<String>,
    pub material_places: std::collections::HashMap<String, String>,
    pub folder: String,
    pub binned: Vec<(PathBuf, PathBuf)>,
    steps: disk::Steps,
    pub clip: Option<String>,
    pub tab_acts: Vec<Act>,
    renamed: bool,
    scripts: Vec<(PathBuf, Vec<String>)>,
    pub remarks: Remarks,
    pub ranges: crate::ranges::Ranges,
    pub scene: String,
    pub folded: HashSet<u32>,
    pub bared: HashSet<u32>,
    pub trail: Vec<String>,
    pub opened: HashSet<Crowd>,
    pub listed: Listed,
    pub marks: (u64, Vec<(u32, thrust_ui::Icon, bool)>),
    pub scenes: Vec<String>,
    pub material: Option<String>,
    pub settings: Option<Page>,
    pub shaders: std::collections::BTreeMap<String, shades::Shader>,
    pub rules: Vec<PathBuf>,
    pub minds: Vec<PathBuf>,
    pub tests: Vec<PathBuf>,
    pub imported: String,
    pub prefs: Prefs,
    pub desk: Desk,
    pub bench: crate::blocks::Bench,
    pub easel: crate::shades::Easel,
    pub rooms: crate::rooms::Rooms,
    pub hunt: crate::hunt::Hunt,
    translating: Option<Receiver<crate::phrases::Told>>,
    pub checks: crate::checks::Checks,
    pub board: Option<crate::board::Board>,
    pub graphs: Vec<Graph>,
    pub rows: Option<Rows>,
    pub views: Map<String, Value>,
    pub away: bool,
    watching: bool,
    pending: Option<(String, Vec<u32>)>,
    fresh: bool,
    starting: Option<Receiver<Result<Stage>>>,
    pub palette: Option<Palette>,
    pub reveals: Vec<(Pane, bool)>,
    pub usual_layout: bool,
    pub nest: Option<u32>,
    pub aimed: bool,
    pub menu: Option<Menu>,
    pub picker: Option<Picker>,
    pub bow: Option<crate::bow::Bow>,
    pub library: Library,
    pub thumbs: Thumbs,
    pub prefabs: Vec<PathBuf>,
    pub copies: Vec<Thing>,
    pub cargo: Option<(Cargo, String)>,
    dropping: Option<Cargo>,
    pub catching: Option<usize>,
    pub last_down: Vec<&'static str>,
    pub menu_at: [f32; 2],
    pub speed: f32,
    pub picture: Option<Picture>,
    pub shown: Option<View>,
    pub size: [u32; 2],
    told: Option<(View, [u32; 2], bool)>,
    saved: u64,
    ordered: u64,
    changed_at: f64,
    pub notice: Option<(String, f64, Mood)>,
    pub grab: Option<gizmo::Grab>,
    pub tug: Option<(bool, u64)>,
    pub shaping: Option<u32>,
    pub mould: Option<crate::colliders::Mould>,
    pub pace: pace::Pace,
    queue: pace::Queue<thrust_wire::Picture>,
    pub pull: Option<crate::corners::Pull>,
    pub warmth: crate::baking::Warmth,
    pub grasp: Option<crate::grasp::Grasp>,
    pub hushed: bool,
    pub reel: Reel,
    pub speeds: Speed,
    sources: HashMap<String, Option<Arc<Vec<Thing>>>>,
    fetching: Option<(String, bonds::Fetched)>,
    counted: ((u64, u32), Option<Option<usize>>),
    pub helping: bool,
    pub framing: bool,
    pub boxing: Option<[f32; 2]>,
    pub circling: Option<Vec3>,
    pub rename: Option<u32>,
    pub closing: bool,
    pub question: Option<crate::question::Question>,
    pub versions: crate::versions::Versions,
    clash: bool,
    journal: crate::journal::Journal,
    abandoned: bool,
    pub trusted: bool,
    pub looking: bool,
    pulse: safe::Pulse,
    pub(crate) planned: Option<Planned>,
    pub speak: Option<Language>,
    pub now: f64,
    pub pictures: u64,
    pub(crate) covered: f64,
    pub(crate) bare: bool,
    pub reloads: u64,
    pub exported: Option<PathBuf>,
    pub games: PathBuf,
    pub asked: Option<crate::dialogs::Asked>,
    pub target: &'static str,
    pub buffer: &'static str,
    pub copying: bool,
    pub shells: crate::shell::Shells,
    pub shell_deed: Option<crate::shell::Deed>,
    pub flips: bool,
    pub pointing: Option<(String, String)>,
    pub only: Option<crate::shelves::Kind>,
    pub facts: std::collections::HashMap<PathBuf, Option<crate::shelves::Fact>>,
    pub limb: Option<(String, serde_json::Value)>,
    pub recent_colors: Vec<[f32; 3]>,
    controls: (Vec<&'static str>, bool, [f32; 2]),
    stick: [f32; 4],
    pub mouse: [f32; 2],
    pub glass: Rect,
    touched: Value,
    pub flat: bool,
    pub brush: Option<char>,
    pub bricks: Option<crate::bricks::Bricks>,
    pub tiling: crate::tiling::Tiling,
    pub stroke: Option<u64>,
    pub ground: crate::ground::Brush,
}

pub fn vector(value: &Value, name: &str, fallback: Vec3) -> Vec3 {
    numbers::<3>(value.get(name)).map_or(fallback, Vec3::from)
}

pub fn triple(value: Vec3) -> Value {
    let round = |value: f32| (f64::from(value) * 1000.0).round() / 1000.0;
    json!(value.to_array().map(round))
}

pub fn local_of(place: &Value) -> [Vec3; 3] {
    [
        vector(place, "position", Vec3::ZERO),
        vector(place, "rotation", Vec3::ZERO),
        vector(place, "scale", Vec3::ONE),
    ]
}

impl Work {
    pub fn open(
        opened: Opened,
        language: Language,
        library: PathBuf,
        prefs: Prefs,
        now: f64,
        spare: Option<Spare>,
        trusted: bool,
    ) -> Result<Self> {
        let Opened {
            project,
            document,
            seen,
            broken,
            versions,
            built,
        } = opened;
        let project_scene = project.scene_name();
        let builder = Builder::new(&project.root, &project.slug, &project.name)?;
        thrust_play_build::blocks::packs::load(&project.root);
        let desk = Desk::new(&project.root, prefs.autosave, prefs.letters);
        let tries = tries::Tries::open(&project.root);
        let journal = crate::journal::Journal::new(&project.root);
        let games = crate::builder::place::base(&project.root, &project.name);
        let mut work = Self {
            saver: Saver::new(
                project.scene.clone(),
                seen,
                &project.root,
                document.state.materials.clone(),
            )?,
            changes: watch(&project.root)?,
            checks: crate::checks::Checks::new(&project.root),
            builder,
            document,
            project,
            language,
            stage: None,
            spare,
            doing: (String::new(), 0),
            asked_stage: 0.0,
            catalogue: Value::Null,
            moves: std::collections::HashMap::new(),
            joints: std::collections::HashMap::new(),
            light: String::new(),
            baked: String::new(),
            bakery: bakery::Bakery::default(),
            tries,
            light_trouble: String::new(),
            rendering: Rendering::default(),
            goggles: crate::goggles::Goggles::default(),
            pair: crate::pair::Pair::default(),
            newest: 0,
            hauled: None,
            laid: std::collections::HashMap::new(),
            over_game: false,
            added: None,
            status: Value::Null,
            live: Value::Null,
            selection: 0,
            focusing: false,
            also: Vec::new(),
            problems: Vec::new(),
            lines: thrust_play::minds::Lines::default(),
            plans: Vec::new(),
            terminal: Terminal::default(),
            building: Building {
                since: now,
                job: Some(Job::Live),
                ..Building::default()
            },
            flight: Flight::default(),
            through_game: false,
            board: None,
            captured: false,
            typed: String::new(),
            playing: false,
            running: false,
            assets: Vec::new(),
            folders: Vec::new(),
            material_places: std::collections::HashMap::new(),
            folder: String::new(),
            binned: Vec::new(),
            steps: disk::Steps::default(),
            clip: None,
            tab_acts: Vec::new(),
            renamed: false,
            scripts: Vec::new(),
            remarks: Remarks::new(),
            ranges: crate::ranges::Ranges::default(),
            scene: project_scene,
            folded: HashSet::new(),
            bared: HashSet::new(),
            trail: Vec::new(),
            opened: HashSet::new(),
            listed: Listed::default(),
            marks: (0, Vec::new()),
            scenes: Vec::new(),
            material: None,
            settings: None,
            shaders: std::collections::BTreeMap::new(),
            rules: Vec::new(),
            tests: Vec::new(),
            minds: Vec::new(),
            imported: String::new(),
            desk,
            prefs,
            graphs: Vec::new(),
            rows: None,
            views: Map::new(),
            away: false,
            watching: false,
            pending: None,
            fresh: false,
            starting: None,
            palette: None,
            reveals: Vec::new(),
            usual_layout: false,
            nest: None,
            aimed: false,
            menu: None,
            picker: None,
            bow: None,
            library: Library::new(library),
            thumbs: Thumbs::new()?,
            prefabs: Vec::new(),
            copies: Vec::new(),
            cargo: None,
            catching: None,
            last_down: Vec::new(),
            dropping: None,
            menu_at: [0.0; 2],
            speed: 1.0,
            picture: None,
            shown: None,
            size: [640, 360],
            told: None,
            saved: 0,
            ordered: 0,
            changed_at: 0.0,
            notice: None,
            grab: None,
            tug: None,
            shaping: None,
            mould: None,
            pace: pace::Pace::default(),
            queue: pace::Queue::default(),
            pull: None,
            warmth: crate::baking::Warmth::default(),
            grasp: None,
            hushed: false,
            reel: Reel::default(),
            speeds: Speed::default(),
            sources: HashMap::new(),
            fetching: None,
            counted: ((0, 0), None),
            helping: false,
            framing: false,
            boxing: None,
            circling: None,
            rename: None,
            closing: false,
            question: None,
            versions,
            clash: false,
            journal,
            abandoned: false,
            trusted,
            looking: false,
            pulse: safe::Pulse::default(),
            planned: None,
            speak: None,
            now,
            pictures: 0,
            covered: now + COVER_WAIT,
            bare: true,
            reloads: 0,
            exported: None,
            games,
            asked: None,
            target: std::env::consts::OS,
            buffer: "",
            copying: false,
            shells: crate::shell::Shells::default(),
            shell_deed: None,
            flips: false,
            pointing: None,
            only: None,
            facts: std::collections::HashMap::new(),
            limb: None,
            recent_colors: Vec::new(),
            controls: (Vec::new(), false, [0.5; 2]),
            stick: [0.0; 4],
            mouse: [0.5; 2],
            glass: Rect::new(0.0, 0.0, 1.0, 1.0),
            touched: json!([]),
            flat: false,
            bench: crate::blocks::Bench::default(),
            easel: crate::shades::Easel::default(),
            rooms: crate::rooms::Rooms::default(),
            hunt: crate::hunt::Hunt::default(),
            translating: None,
            brush: None,
            bricks: None,
            tiling: crate::tiling::Tiling::default(),
            ground: crate::ground::Brush::default(),
            stroke: None,
        };
        work.order(Job::Live);
        if built && !work.is_foreign() {
            work.start_stage();
        }
        work.flag_materials(broken);
        Ok(work)
    }

    pub fn t(&self, key: &'static str) -> &'static str {
        find(self.language, key).unwrap_or(key)
    }

    pub fn word(&self, group: &str, name: &str) -> String {
        find(self.language, &format!("{group}.{name}")).map_or_else(|| name.replace('_', " "), str::to_owned)
    }

    pub fn field(&self, part: &str, field: &str) -> String {
        let own = find(self.language, &format!("field.{part}.{field}"));
        own.map_or_else(|| self.word("field", field), str::to_owned)
    }

    pub fn tell(&mut self, text: impl Into<String>, mood: Mood) {
        self.notice = Some((text.into(), self.now + NOTICE, mood));
    }

    pub(crate) fn event(&mut self, bad: bool, text: String) {
        self.hear_line(Voice::Editor, bad, &text, 1);
    }

    pub(crate) fn hear_line(&mut self, voice: Voice, bad: bool, text: &str, count: u32) {
        self.terminal.put(voice, bad, text, count, self.now);
    }

    pub fn has_stage(&self) -> bool {
        self.shown.is_some()
    }

    pub fn say(&mut self, message: Value) {
        if let Some(stage) = &mut self.stage {
            stage.say(message);
        }
    }

    fn say_later(&mut self, making: impl FnOnce() -> Value + Send + 'static) {
        if let Some(stage) = &mut self.stage {
            stage.say_later(Box::new(making));
        }
    }

    fn send_scene(&mut self) {
        self.away = false;
        self.put_out();
        let (state, name) = (self.document.state.clone(), self.scene.clone());
        self.say_later(move || json!({ "do": "scene", "scene": state.show(), "name": name }));
        self.watch();
        self.tell_graphs();
        self.show_buffer(self.buffer);
        self.say(json!({ "do": "time", "mode": "speed", "speed": self.speed }));
    }

    fn start_stage(&mut self) {
        if self.is_foreign() {
            return self.ask_trust();
        }
        if self.goggles.needs_the_card() {
            return;
        }
        self.stage = None;
        self.playing = false;
        self.running = false;
        self.captured = false;
        self.light.clear();
        self.light_trouble.clear();
        self.baked.clear();
        self.rendering.state.clear();
        self.told = None;
        self.fresh = false;
        self.doing = (String::new(), 0);
        self.asked_stage = self.now;
        self.status = Value::Null;
        self.live = Value::Null;
        let (root, slug) = (self.project.root.clone(), self.project.slug.clone());
        let spare = self.spare.take();
        let (deliver, starting) = channel();
        self.starting = Some(starting);
        std::thread::spawn(move || {
            let _ = deliver.send(Stage::start(spare, &root, &slug));
        });
    }

    fn poll_start(&mut self) {
        let Some(outcome) = self
            .starting
            .as_ref()
            .and_then(|starting| starting.try_recv().ok())
        else {
            return;
        };
        self.starting = None;
        match outcome {
            Ok(stage) => {
                self.stage = Some(stage);
                self.material_messages();
                self.send_scene();
            }
            Err(error) => self.event(true, error.to_string()),
        }
    }

    pub(crate) fn revive(&mut self) {
        let gone = self.stage.is_none() && self.starting.is_none();
        if gone && self.building.job.is_none() && !self.building.failed {
            self.start_stage();
        }
    }

    pub fn commit(&mut self, messages: Vec<Value>) {
        if messages.is_empty() {
            return;
        }
        self.changed_at = self.now;
        for message in &messages {
            let id = number(message, "id") as u32;
            let parts = message.get("parts").and_then(Value::as_object);
            for part in parts.into_iter().flat_map(serde_json::Map::keys) {
                if part == "Place" {
                    self.reel.posed.remove(&id);
                }
                self.outdated(id, part);
            }
            if text(message, "do") == "world" {
                self.outdated(0, text(message, "name"));
            }
        }
        let messages = messages.into_iter();
        let away = self.away;
        let messages = messages.filter(|message| !away || text(message, "do") == "material");
        messages
            .collect::<Vec<_>>()
            .into_iter()
            .for_each(|message| self.say(message));
    }

    pub fn edit(&mut self, merge: &str, work: impl FnOnce(&mut State)) {
        let before = self.is_prefab_open().then(|| self.document.state.clone());
        let mut messages = self.document.edit(merge, self.now, work);
        if let Some(before) = before {
            messages.extend(self.keep_one_root(&before));
        }
        self.commit(messages);
    }

    pub fn script_of(&self, part: &str) -> Option<PathBuf> {
        if part == "Shader" {
            return self.shader_worn().map(|(shader, _)| shader.path.clone());
        }
        let holds = |(_, parts): &&(PathBuf, Vec<String>)| parts.iter().any(|known| known == part);
        self.scripts.iter().find(holds).map(|(path, _)| path.clone())
    }

    pub fn recycle(&mut self) {
        if let Some(picture) = &mut self.picture {
            let buffer = std::mem::take(&mut picture.rgba);
            if let Some(stage) = &self.stage {
                stage.give_back(buffer);
            }
        }
    }

    pub fn control(
        &mut self,
        down: Vec<&'static str>,
        (look, stick, wheel): ([f32; 2], [f32; 4], f32),
        fingers: &[Finger],
    ) {
        let wanted = self.playing && self.through_game;
        let place = self.glass;
        let fingers = fingers
            .iter()
            .filter(|finger| wanted && place.contains(finger.at));
        let part = |finger: &Finger| {
            let [x, y] = finger.at;
            let (x, y) = ((x - place.x) / place.w.max(1.0), (y - place.y) / place.h.max(1.0));
            json!([finger.id % 4096, x, y])
        };
        let fingers = Value::from_iter(fingers.map(part));
        let touched = fingers != std::mem::replace(&mut self.touched, fingers.clone());
        let stick = if wanted { stick } else { [0.0; 4] };
        let held = if wanted { down } else { Vec::new() };
        let moved = wanted && look != [0.0; 2];
        let middle = self.captured && !self.flat;
        let at = if wanted && middle {
            [0.5; 2]
        } else if wanted {
            self.mouse
        } else {
            self.controls.2
        };
        let wheel = if wanted && (self.over_game || self.captured) {
            wheel
        } else {
            0.0
        };
        let typed = std::mem::take(&mut self.typed);
        let leans = stick != std::mem::replace(&mut self.stick, stick);
        if held != self.controls.0
            || leans
            || touched
            || moved
            || at != self.controls.2
            || !typed.is_empty()
            || wheel != 0.0
        {
            let look = if moved { look } else { [0.0; 2] };
            self.say(json!({ "do": "controls", "keys": held, "look": look, "stick": stick, "at": at, "typed": typed, "wheel": wheel, "fingers": fingers }));
        }
        self.controls = (held, moved, at);
    }

    pub fn poll(&mut self, now: f64) -> bool {
        self.now = now;
        self.poll_build();
        self.poll_files();
        self.poll_start();
        self.check_pulse();
        self.poll_versions();
        let ended = self.t("shell.ended");
        let busy = self.easel.wakes(now)
            | self.poll_rooms()
            | self.poll_hunt()
            | self.poll_translation()
            | self.fill_shelf()
            | self.poll_checks()
            | self.shells.poll(ended)
            | self.poll_stage()
            | self.poll_sources()
            | self.poll_library()
            | self.poll_bakery()
            | self.poll_tries()
            | self.poll_goggles()
            | self.poll_pair()
            | self.poll_asked();
        let wanted = (self.flight.view(), self.size, self.through_game);
        if self.bare && self.pictures > 0 && now > self.covered {
            self.bare = false;
            self.told = None;
        }
        if self.stage.is_some() && self.told != Some(wanted) {
            self.told = Some(wanted);
            self.say(json!({ "do": "view", "view": wanted.0, "size": wanted.1, "game": wanted.2 }));
        }
        if self.prefs.autosave && self.ordered != self.document.changes && now - self.changed_at > SAVE_PAUSE
        {
            self.save_now();
        }
        if self.notice.as_ref().is_some_and(|(_, until, _)| now > *until) {
            self.notice = None;
            return true;
        }
        (self.desk.live, self.desk.size) = (self.prefs.autosave, self.prefs.letters);
        self.desk.hints = self.prefs.hints && !self.is_foreign_now();
        self.desk.pictured = Some(self.prefs.visual);
        let seeks = self.desk.poll_roots().unwrap_or_else(|error| {
            self.tell(error.message, Mood::Bad);
            true
        });
        let thinks = match self.desk.think(now) {
            Ok(thinks) => thinks,
            Err(error) => {
                self.tell(error.message, Mood::Bad);
                true
            }
        };
        if let Err(error) = self.desk.poll(now) {
            self.tell_code(error);
        }
        let asks = self.ask_page() | self.poll_journal();
        asks || busy
            || seeks
            || thinks
            || self.reel.going
            || self.building.job.is_some()
            || self.desk.is_waiting()
    }

    pub fn finish(&mut self) {
        self.save_code();
        self.is_kept();
        self.end_journal();
        self.say(json!({ "do": "quit" }));
    }

    pub fn has_script(&self, name: &str) -> bool {
        let known = self.scripts.iter().filter_map(|(path, _)| path.file_stem());
        let kind = thrust_play_build::blocks::part_name(name);
        let parts = self.catalogue.get("parts").and_then(Value::as_array);
        let mut parts = parts.into_iter().flatten();
        known.map(|stem| stem.to_string_lossy()).any(|stem| stem == name)
            || parts.any(|part| text(part, "name") == kind)
    }

    pub fn describe(&self) -> Value {
        let scripts: Vec<_> = self.scripts.iter().map(|(path, _)| path).collect();
        let files = json!({
            "folders": self.folders, "ends": self.prefs.ends, "folder": self.folder, "scripts": scripts,
            "notice": self.notice.as_ref().map(|(text, ..)| text),
        });
        let mut state = json!({
            "project": self.project.name, "root": self.project.root, "things": self.document.state.things.len(),
            "selection": self.selection, "view": self.flight.view(), "chosen": self.chosen(), "prefabs": self.prefabs, "library": self.library.items.len(), "menu": self.menu.is_some(), "selected": self.selected().map(|thing| json!(thing.parts)),
            "playing": self.playing, "running": self.running, "through_game": self.through_game,
            "building": self.building.job.is_some(), "failed": self.building.failed,
            "problems": self.problems.iter().map(|problem| json!({
                "text": problem.text, "file": problem.file, "line": problem.line,
            })).collect::<Vec<_>>(),
            "events": self.terminal.lines.iter().map(|line| &line.text).collect::<Vec<_>>(),
            "status": self.status, "live": self.live, "pictures": self.pictures, "reloads": self.reloads,
            "stage": self.stage.as_ref().map(Stage::pid), "unsaved": self.unsaved(), "exported": self.exported,
            "desk": self.desk.describe(), "graphs": self.graph_lengths(), "history": [self.document.notes().count(), self.document.place()], "views": self.count_views(), "rows": self.rows.is_some(),
            "catalogue": self.catalogue, "assets": self.assets, "files": files, "palette": self.palette.is_some(), "scene": self.scene, "scenes": self.scenes, "materials": *self.document.state.materials, "material": self.material, "away": self.away, "settings": self.settings.is_some(), "game": self.project.settings, "names": self.document.state.things.iter().map(|thing| thing.name()).collect::<Vec<_>>(),
        });
        state["fps"] = json!(self.pace.rate(self.now));
        state["speeds"] = self.speeds.describe();
        state["shaping"] = json!(self.shaping);
        state["doing"] = self.doing_now().into();
        state["question"] = json!(self.question.as_ref().map(|asked| format!("{:?}", asked.matter)));
        state["journal"] = self.journal.is_written().into();
        state["shell"] = self.shells.describe();
        state["easel"] = self.easel.describe();
        state["buffer"] = self.buffer.into();
        state["rooms"] = self.rooms.describe();
        state["hunt"] = self.hunt.describe();
        state["checks"] = self.checks.describe();
        state["board"] = self.is_board().into();
        state["folders"] = json!(self.project.settings.get("folders"));
        state["picker"] = json!(self.picker.as_ref().map(crate::colors::Picker::color));
        state["versions"] = self.versions.describe();
        state["graph"] = self.desk.shown().map_or(Value::Null, |(path, text)| {
            let program = thrust_play_build::blocks::Program::read(text);
            program.map_or(Value::Null, |program| self.bench.describe(&program, path))
        });
        state["light"] = json!(self.light);
        state["baked"] = json!(self.baked);
        state["tries"] = self.tries.describe();
        state["baking"] = json!(self.bakery.share());
        state["pair"] = self.pair.describe();
        state["headset"] = json!({ "busy": self.goggles.is_busy(), "last": self.goggles.last, "file": self.goggles.file, "runtimes": self.goggles.runtimes });
        state["rendering"] = json!({ "state": self.rendering.state, "share": self.rendering.share, "file": self.rendering.file });
        state["motion"] = crate::motion::describe(self);
        state["bond"] = json!(self.bond_of(self.selection));
        state["tracks"] = json!(self.tracked());
        state["tree"] = self.show_tree();
        state["grasping"] = self.grasp.is_some().into();
        state
    }
}

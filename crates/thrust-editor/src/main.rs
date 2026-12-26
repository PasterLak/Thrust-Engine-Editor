#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod arrange;
mod baking;
mod blocks;
mod bricks;
mod builder;
mod carry;
mod cars;
mod code;
mod code_view;
mod colors;
mod desk;
mod dock;
mod document;
mod drawer;
mod drive;
mod edits;
mod effects;
mod gizmo;
mod goggles;
mod graphs;
mod grasp;
mod ground;
mod gui;
mod home;
mod inspector;
mod joints;
mod keys;
mod kit;
mod launch;
mod library;
mod limits;
mod links;
mod menu;
mod motion;
mod offers;
mod palette;
mod panes;
mod parcel;
mod pieces;
mod plane;
mod project;
mod reel;
mod rendering;
mod rows;
mod saver;
mod sdk;
mod settings;
mod sharp;
mod sheets;
mod shim;
mod sight;
mod signs;
mod speed;
mod stage;
mod start;
mod things;
mod thumbs;
mod tiled;
mod tiling;
mod tongue;
mod top;
mod tree;
mod view;
mod viewport;
mod watch;
mod words;
mod work;

use app::{App, Moment};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use thrust_core::{Error, Result};
use thrust_platform::{
    Button as Pad, Flow, GlConfig, GlContext, GlFlavor, Host, Input, Key, Layout, Window, WindowConfig,
};
use thrust_ui::Gpu;
use thrust_ui::drops;

const BUSY: Duration = Duration::from_millis(4);
const CALM: Duration = Duration::from_millis(30);

const PAD: &Layout = &[
    (Pad::South, Key::Up),
    (Pad::South, Key::Accept),
    (Pad::East, Key::Crouch),
    (Pad::West, Key::Interact),
    (Pad::LeftStick, Key::Sprint),
    (Pad::Start, Key::Escape),
    (Pad::PadUp, Key::Forward),
    (Pad::PadDown, Key::Back),
    (Pad::PadLeft, Key::Left),
    (Pad::PadRight, Key::Right),
    (Pad::TiltUp, Key::Forward),
    (Pad::TiltDown, Key::Back),
    (Pad::TiltLeft, Key::Left),
    (Pad::TiltRight, Key::Right),
];

struct Editor {
    app: App,
    gpu: Option<Gpu>,
    begun: Instant,
    title: String,
    attached: bool,
    first: Option<PathBuf>,
    frames: Option<u32>,
}

impl Host for Editor {
    fn buttons(&self) -> &Layout {
        if self.app.is_in_game() { PAD } else { &[] }
    }

    fn start(&mut self, window: &Window) -> Result<()> {
        let config = GlConfig {
            flavor: GlFlavor::Desktop,
            debug: false,
            vertical_sync: true,
        };
        self.gpu = Some(Gpu::new(GlContext::for_window(window, config)?)?);
        if let Some(root) = self.first.take() {
            self.app.open_folder(&root, 0.0);
        }
        Ok(())
    }

    fn frame(&mut self, window: &Window, input: &Input) -> Result<Flow> {
        let Some(gpu) = &mut self.gpu else {
            return Ok(Flow::Exit);
        };
        let size = window.size();
        if size.contains(&0) {
            return Ok(Flow::WaitAtMost(CALM));
        }
        let now = self.begun.elapsed().as_secs_f64();
        if !std::mem::replace(&mut self.attached, true) {
            drops::attach();
        }
        let mut moment = Moment::read(input, size, window.scale() as f32 * self.app.zoom(), now);
        if let Some(dropped) = drops::poll() {
            moment.pointer.at = dropped.at.map(|side| side / moment.scale);
            self.app.drop_files(dropped.files);
        }
        if self.app.frame(moment) {
            self.app.paint(gpu, size)?;
            gpu.present(size)?;
        }
        let title = self.app.title();
        if title != self.title {
            window.set_title(&title);
            self.title = title;
        }
        if let Some(frames) = &mut self.frames {
            *frames = frames.saturating_sub(1);
            if *frames == 0 {
                return Ok(Flow::Exit);
            }
        }
        Ok(Flow::WaitAtMost(if self.app.is_active() { BUSY } else { CALM }))
    }

    fn menu_open(&self) -> Option<bool> {
        Some(!self.app.captured())
    }
}

fn argument(name: &str) -> Option<String> {
    std::env::args().skip_while(|word| word != name).nth(1)
}

fn export(system: &str) -> Result<()> {
    let known = ["windows", "linux", "macos"];
    let system = known.into_iter().find(|known| *known == system);
    let system = system.ok_or_else(|| Error::new("editor.export", format!("one of {known:?}")))?;
    let root = std::env::args().skip_while(|word| word != "--export").nth(2);
    let root = root.ok_or_else(|| Error::new("editor.export", "the folder of a project is missing"))?;
    let place = builder::export(&PathBuf::from(root), system)?;
    println!("{}", place.display());
    Ok(())
}

fn code_font() -> Option<Vec<u8>> {
    const PLACES: [&str; 11] = [
        "C:/Windows/Fonts/consola.ttf",
        "C:/Windows/Fonts/cour.ttf",
        "/System/Library/Fonts/SFNSMono.ttf",
        "/System/Library/Fonts/Supplemental/Courier New.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf",
        "/usr/share/fonts/liberation-mono-fonts/LiberationMono-Regular.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        "/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
        "/usr/share/fonts/adwaita-mono-fonts/AdwaitaMono-Regular.ttf",
    ];
    PLACES.iter().find_map(|place| std::fs::read(place).ok())
}

fn start() -> Result<()> {
    let font = thrust_platform::system_font().ok_or_else(|| Error::new("editor.font", "no system font"))?;
    let mono = code_font();
    let size = argument("--size").and_then(|size| {
        let (width, height) = size.split_once('x')?;
        Some([width.parse().ok()?, height.parse().ok()?])
    });
    let size = size.unwrap_or([1600, 900]);
    if std::env::args().any(|word| word == "--prepare") {
        let seconds = sdk::prepare(|name| println!("{name}"))?;
        println!("ready in {seconds:.1} s");
        return Ok(());
    }
    if let Some(system) = argument("--export") {
        return export(&system);
    }
    if let Some(script) = argument("--drive") {
        return drive::run(&PathBuf::from(script), size, (&font, mono.as_deref()));
    }
    let mut editor = Editor {
        app: App::new(&font, mono.as_deref())?,
        gpu: None,
        begun: Instant::now(),
        title: String::new(),
        attached: false,
        first: std::env::args_os()
            .nth(1)
            .filter(|word| !word.to_string_lossy().starts_with("--"))
            .map(PathBuf::from),
        frames: argument("--frames").and_then(|frames| frames.parse().ok()),
    };
    let config = WindowConfig {
        title: "Thrust Editor".into(),
        width: size[0],
        height: size[1],
    };
    let outcome = thrust_platform::run(config, &mut editor);
    editor.app.finish();
    outcome
}

fn main() -> ExitCode {
    if let Some(code) = shim::run() {
        return code;
    }
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            let orders = ["--drive", "--export", "--prepare"];
            if !std::env::args().any(|word| orders.contains(&word.as_str())) {
                thrust_platform::show_error("Thrust Editor", &error.to_string());
            }
            ExitCode::FAILURE
        }
    }
}

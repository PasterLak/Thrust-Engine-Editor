use crate::eye::Eye;
use crate::saves::home;
use crate::screen::{Screen, is_flat};
use crate::session::{STEP, Session};
use crate::settings::read;
use serde_json::Value;
use std::path::{Path, PathBuf};
use thrust_core::math::Vec3;
use thrust_core::{Error, Result};
use thrust_platform::{
    Button as Pad, Flow, GlConfig, GlContext, GlFlavor, Host, Input, Key, Layout, Typed, Window, WindowConfig,
};
use thrust_play::{BACK, Button};
use thrust_reload::Project;

const BUTTONS: [(Key, Button); 13] = [
    (Key::Forward, Button::Forward),
    (Key::Back, Button::Back),
    (Key::Left, Button::Left),
    (Key::Right, Button::Right),
    (Key::Up, Button::Jump),
    (Key::Down, Button::Down),
    (Key::Crouch, Button::Down),
    (Key::Sprint, Button::Run),
    (Key::Interact, Button::Use),
    (Key::Click, Button::Fire),
    (Key::SecondClick, Button::Aim),
    (Key::Accept, Button::Accept),
    (Key::Escape, Button::Cancel),
];
const PAD: &Layout = &[
    (Pad::South, Key::Up),
    (Pad::South, Key::Accept),
    (Pad::East, Key::Crouch),
    (Pad::West, Key::Interact),
    (Pad::LeftStick, Key::Sprint),
    (Pad::RightTrigger, Key::Click),
    (Pad::LeftTrigger, Key::SecondClick),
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
const MOST_STEPS: u32 = 5;

struct Game {
    session: Session,
    folder: PathBuf,
    show: Option<Screen>,
    last: std::time::Instant,
    owed: f32,
    struck: u32,
    frames: Option<u32>,
    steady: bool,
    full: bool,
    free: bool,
}

fn typed(input: &Input) -> String {
    let letters = input.typed.iter().filter_map(|stroke| match stroke.typed {
        Typed::Text(letter) => Some(letter),
        Typed::Backspace => Some(BACK),
        Typed::Enter => Some('\n'),
        _ => None,
    });
    letters.collect()
}

impl Host for Game {
    fn menu_open(&self) -> Option<bool> {
        self.free.then_some(true)
    }

    fn buttons(&self) -> &Layout {
        PAD
    }

    fn start(&mut self, window: &Window) -> Result<()> {
        let context = GlContext::for_window(
            window,
            GlConfig {
                flavor: GlFlavor::Desktop,
                debug: false,
                vertical_sync: self.steady,
            },
        )?;
        let cache = self.folder.join("cache");
        self.show = Some(Screen::new(context, None, window.size(), &self.folder, &cache)?);
        self.last = std::time::Instant::now();
        window.set_fullscreen(self.full);
        Ok(())
    }

    fn frame(&mut self, window: &Window, input: &Input) -> Result<Flow> {
        let delta = self.last.elapsed().as_secs_f32();
        self.last = std::time::Instant::now();
        let bits = |down: &dyn Fn(Key) -> bool| {
            let down = BUTTONS.iter().filter(|(key, _)| down(*key));
            down.fold(0, |held, (_, button)| held | 1 << *button as u32)
        };
        self.struck |= bits(&|key| input.pressed(key));
        let held = bits(&|key| input.held(key)) | self.struck;
        let Some(show) = &mut self.show else {
            return Ok(Flow::Exit);
        };
        show.resize(window.size())?;
        let fallback = Eye {
            from: Vec3::new(6.0, 5.0, 9.0),
            forward: Vec3::new(-0.5, -0.4, -0.8),
            angle: 60f32.to_radians(),
        };
        let seen = |show: &Screen, world: &mut thrust_ecs::World| -> Result<Eye> {
            let plain = if is_flat(world) { Eye::flat(10.0) } else { fallback };
            Ok(show.camera(world)?.unwrap_or(plain))
        };
        let eye = seen(show, &mut self.session.world)?;
        let frame = show.look(&self.session.world, &eye, true);
        let fed = (held, input.look, input.cursor);
        let buttons = self.session.hover(show, &frame, fed, &typed(input))?;
        self.free = buttons || is_flat(&self.session.world);
        if self.free && input.pressed(Key::Escape) && !self.session.has_menu()? {
            return Ok(Flow::Exit);
        }
        self.owed = (self.owed + delta).min(STEP * MOST_STEPS as f32);
        while self.owed >= STEP {
            self.owed -= STEP;
            self.struck = 0;
            self.session.step()?;
            if self.session.wants_out() {
                return Ok(Flow::Exit);
            }
            match self.session.travel() {
                Ok(went) => went
                    .iter()
                    .flat_map(|(_, problems)| problems)
                    .for_each(|problem| eprintln!("{problem}")),
                Err(error) => eprintln!("{error}"),
            }
        }
        for (model, shape) in show.shapes.drain(..) {
            self.session.physics.learn(model, shape);
        }
        for (model, moves) in show.moves.drain(..) {
            self.session.actors.learn(model, moves);
        }
        let sounds = &mut self.session.sounds;
        for problem in show.problems.drain(..).chain(sounds.problems.drain(..)) {
            eprintln!("{problem}");
        }
        for (name, flaws) in show.flaws.drain(..) {
            for flaw in flaws {
                eprintln!("shaders/{name}.glsl:{}: {}", flaw.line, flaw.text);
            }
        }
        let eye = seen(show, &mut self.session.world)?;
        sounds.hear(&mut self.session.world, &eye.ear())?;
        let time = self.session.at() as f32 * STEP;
        self.session.settle()?;
        let (world, people) = (&mut self.session.world, &self.session.people);
        show.draw(world, people, eye, [true, true], time, delta)?;
        show.present()?;
        if let Some(frames) = &mut self.frames {
            *frames = frames.saturating_sub(1);
            if *frames == 0 {
                println!("step {} things {}", self.session.at(), self.session.world.len());
                return Ok(Flow::Exit);
            }
        }
        Ok(Flow::Continue)
    }
}

pub fn run(project: Project) -> Result<()> {
    let program = std::env::current_exe().map_err(Error::wrap("game.path", "program"))?;
    let folder = program.parent().unwrap_or(Path::new(".")).join("data");
    let settings = read(&folder.join("thrust.json"))?;
    let first = settings.get("scene").and_then(Value::as_str);
    let scene = read(&folder.join(first.unwrap_or("scenes/main.scene.json")))?;
    let title = settings.get("name").and_then(Value::as_str).unwrap_or("Game");
    let mut session = Session::built(&project, &folder)?;
    if let Some(home) = home(title) {
        session.keep_in(home);
    }
    for problem in session.load(&scene)? {
        eprintln!("{problem}");
    }
    let file = first.and_then(|path| path.rsplit('/').next()).unwrap_or("main");
    session.call(file.split('.').next().unwrap_or(file));
    #[cfg(feature = "vr")]
    if settings.get("vr").and_then(Value::as_bool) == Some(true) && !is_flat(&session.world) {
        match crate::headset::find(title) {
            Ok(source) => {
                let cache = folder.join("cache");
                return crate::headset::wear(session, source, [&folder, &cache]);
            }
            Err(error) => eprintln!("{error}"),
        }
    }
    let frames = std::env::args().skip_while(|word| word != "--frames").nth(1);
    let mut game = Game {
        free: is_flat(&session.world),
        session,
        folder,
        show: None,
        last: std::time::Instant::now(),
        owed: 0.0,
        struck: 0,
        frames: frames.and_then(|frames| frames.parse().ok()),
        full: settings.get("fullscreen").and_then(Value::as_bool) == Some(true),
        steady: settings.get("vsync").and_then(Value::as_bool) != Some(false),
    };
    let side = |index: usize, usual: u32| {
        let side = settings
            .get("window")
            .and_then(|window| window.get(index)?.as_u64());
        side.map_or(usual, |side| side.clamp(64, 16_384) as u32)
    };
    let config = WindowConfig {
        title: title.into(),
        width: side(0, 1280),
        height: side(1, 720),
    };
    thrust_platform::run(config, &mut game)
}

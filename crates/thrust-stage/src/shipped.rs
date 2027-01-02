use crate::between::Between;
use crate::crashes;
use crate::curtain::{Curtain, Hold, Stage};
use crate::eye::Eye;
use crate::keys;
#[cfg(feature = "rays")]
use crate::loader::Loader;
use crate::pane::Pane;
use crate::phone;
use crate::saves::{album, home};
use crate::screen::{Screen, is_flat};
use crate::session::{STEP, Session};
use crate::settings::{read, scene as settings_scene};
use crate::thumbs::Finger;
use crate::widgets::pointer_of;
use serde_json::Value;
use std::path::{Path, PathBuf};
#[cfg(feature = "rays")]
use thrust_core::Error;
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_platform::{
    Button as Pad, Flow, GlConfig, GlContext, Host, Input, Key, Layout, Rumble, Typed, Window, WindowConfig,
};
use thrust_play::blocks::Moment;
use thrust_play::places::Places;
use thrust_play::{BACK, DELETE, FIRST, FrameRate, LAST, LEFT, Level, Multiplayer, RIGHT};

const PAD: &Layout = &[(Pad::Guide, Key::Pause)];
const MOST_STEPS: u32 = 5;

struct Game {
    session: Session,
    folder: PathBuf,
    album: Option<PathBuf>,
    trouble: String,
    show: Option<Screen>,
    #[cfg(feature = "rays")]
    coming: Option<crate::traced::Coming>,
    #[cfg(feature = "rays")]
    ahead: Option<Loader>,
    curtain: Option<Curtain>,
    named: String,
    turned: Option<thrust_play::Turned>,
    log: phone::Log,
    paced: [f32; 3],
    title: String,
    plain: bool,
    #[cfg(feature = "rays")]
    traced: bool,
    last: std::time::Instant,
    owed: f32,
    between: Between,
    struck: u32,
    frames: Option<u32>,
    times: Vec<f32>,
    early: u32,
    work: Vec<f32>,
    waited: Option<f32>,
    parts: [Vec<f32>; 2],
    steady: bool,
    full: bool,
    pane: Pane,
    free: bool,
    keyed: bool,
    #[cfg(feature = "live")]
    teller: Option<crate::together::Teller>,
}

pub struct Opening {
    pub folder: PathBuf,
    pub title: String,
    pub size: [u32; 2],
    pub full: bool,
    #[cfg(feature = "rays")]
    pub traced: bool,
    pub steady: bool,
    pub album: Option<PathBuf>,
    #[cfg(feature = "live")]
    pub teller: Option<crate::together::Teller>,
}

fn typed(input: &Input) -> String {
    let letters = input.typed.iter().filter_map(|stroke| match stroke.typed {
        Typed::Text(letter) => Some(letter),
        Typed::Backspace => Some(BACK),
        Typed::Delete => Some(DELETE),
        Typed::Left => Some(LEFT),
        Typed::Right => Some(RIGHT),
        Typed::Home => Some(FIRST),
        Typed::End => Some(LAST),
        Typed::Enter => Some('\n'),
        _ => None,
    });
    letters.collect()
}

fn word(name: &str) -> Option<String> {
    std::env::args().skip_while(|word| word != name).nth(1)
}

fn argument(name: &str) -> Option<u32> {
    word(name)?.parse().ok()
}

fn meet(session: &mut Session) {
    let Some(mut own) = session.world.resource_mut::<Multiplayer>() else {
        return;
    };
    own.host = std::env::args().any(|word| word == "--host");
    if let Some(address) = word("--join") {
        own.join = address;
    }
}

fn pace(times: &mut [f32]) -> String {
    if times.is_empty() {
        return "no frame was timed".into();
    }
    times.sort_by(f32::total_cmp);
    let at = |share: usize| times[(times.len() * share / 100).min(times.len() - 1)] * 1000.0;
    format!("frame {:.2} ms, slowest hundredth {:.2} ms", at(50), at(99))
}

impl Game {
    fn open(&mut self, mut show: Screen) {
        if let Some(album) = &self.album {
            show.album.clone_from(album);
        }
        show.trouble.clone_from(&self.trouble);
        crashes::fact("picture", &show.about());
        self.show = Some(show);
        self.last = std::time::Instant::now();
    }

    fn name(&mut self, window: &Window) {
        let level = self.session.world.resource::<Level>();
        let wanted = level.map_or("", |level| level.title.as_str());
        let wanted = if wanted.is_empty() { &self.title } else { wanted };
        if self.named != wanted {
            window.set_title(wanted);
            wanted.clone_into(&mut self.named);
        }
    }

    fn tell_pace(&mut self, delta: f32) {
        let [frames, passed, worst] = &mut self.paced;
        (*frames, *passed, *worst) = (*frames + 1.0, *passed + delta, worst.max(delta));
        let (Some(show), true) = (&self.show, *passed >= 0.5) else {
            return;
        };
        let (card, [width, height]) = show.effort();
        self.session.world.insert_resource(FrameRate {
            shown: *frames / *passed,
            worst: *worst * 1000.0,
            card,
            width,
            height,
        });
        self.paced = [0.0; 3];
    }

    #[cfg(feature = "rays")]
    fn fall_back(&mut self, error: &Error) {
        crashes::tell(format_args!("traced light: {error}"));
        self.trouble = error.message.to_string();
    }

    fn new_curtain(&self) -> Curtain {
        let settings = read(&self.folder.join("thrust.json")).unwrap_or_default();
        Curtain::new(&self.title, &settings, &self.folder)
    }

    fn open_plain(&mut self, window: &Window) -> Result<()> {
        let context = GlContext::for_window(
            window,
            GlConfig {
                flavor: phone::flavor(),
                debug: false,
                vertical_sync: self.steady,
            },
        )?;
        let cache = self.folder.join("cache");
        let mut show = Screen::new(context, None, window.size(), &self.folder, &cache)?;
        self.plain = true;
        self.curtain = None;
        if !is_flat(&self.session.world) {
            let mut curtain = self.new_curtain();
            if let Some(canvas) = curtain.paint(window, Stage::Scene) {
                show.veil(canvas)?;
            }
            self.curtain = Some(curtain);
            show.load_first(true);
        }
        self.open(show);
        Ok(())
    }

    #[cfg(feature = "rays")]
    fn load_ahead(&mut self) -> Result<Loader> {
        let mut loader = Loader::new(
            &Places::of(&self.folder).home("assets"),
            &self.folder.join("cache"),
        )?;
        loader.ask_for(&mut self.session.world)?;
        Ok(loader)
    }

    #[cfg(feature = "rays")]
    fn open_traced(&mut self, window: &Window, rays: crate::picture::rays::Rays) -> Result<()> {
        let cache = self.folder.join("cache");
        let loader = match self.ahead.take() {
            Some(loader) => loader,
            None => self.load_ahead()?,
        };
        let mut show = Screen::traced((rays, loader), window.size(), &self.folder, &cache)?;
        show.load_first(true);
        self.open(show);
        Ok(())
    }

    #[cfg(feature = "rays")]
    fn await_light(&mut self, window: &Window) -> Result<bool> {
        let Some(coming) = &mut self.coming else {
            return Ok(false);
        };
        let Some(rays) = coming.take() else {
            coming.show(window);
            return Ok(true);
        };
        self.curtain = self.coming.take().map(crate::traced::Coming::curtain);
        if let Err(error) = rays.and_then(|rays| self.open_traced(window, rays)) {
            self.fall_back(&error);
            self.ahead = None;
            self.open_plain(window)?;
        }
        Ok(false)
    }
}

impl Host for Game {
    fn menu_open(&self) -> Option<bool> {
        if self.free {
            return Some(true);
        }
        self.keyed.then_some(false)
    }

    fn rumble(&self, _slot: usize) -> Rumble {
        let moment = self.session.world.resource::<Moment>();
        let force = moment.map_or(0.0, |moment| moment.humming());
        Rumble {
            strong: force,
            weak: force * 0.6,
        }
    }

    fn pause(&mut self, paused: bool) {
        if phone::is_here() {
            println!("game: {}", if paused { "paused" } else { "resumed" });
        }
        self.session.sounds.rest(paused);
        self.last = std::time::Instant::now();
    }

    fn buttons(&self) -> &Layout {
        PAD
    }

    fn start(&mut self, window: &Window) -> Result<()> {
        window.set_fullscreen(self.full);
        #[cfg(feature = "rays")]
        if self.traced {
            let curtain = self.new_curtain();
            match crate::traced::Coming::begin(window, &self.folder, self.steady, curtain) {
                Ok(coming) => {
                    self.coming = Some(coming);
                    self.ahead = Some(self.load_ahead()?);
                    return Ok(());
                }
                Err(error) => self.fall_back(&error),
            }
        }
        self.open_plain(window)
    }

    fn frame(&mut self, window: &Window, input: &Input) -> Result<Flow> {
        #[cfg(feature = "rays")]
        if self.await_light(window)? {
            return Ok(Flow::WaitAtMost(std::time::Duration::from_millis(16)));
        }
        self.pane.obey(&self.session.world, window, self.last);
        let delta = self.last.elapsed().as_secs_f32();
        self.last = std::time::Instant::now();
        let binding = self.session.awaits_key();
        let Some(show) = &mut self.show else {
            return Ok(Flow::Exit);
        };
        show.resize(window.size())?;
        let fallback = Eye {
            from: Vec3::new(6.0, 5.0, 9.0),
            forward: Vec3::new(-0.5, -0.4, -0.8),
            angle: 60f32.to_radians(),
            lean: None,
        };
        let seen = |show: &Screen, world: &mut thrust_ecs::World| -> Result<Eye> {
            let plain = if is_flat(world) { Eye::flat(10.0) } else { fallback };
            Ok(show.camera(world)?.unwrap_or(plain))
        };
        let eye = seen(show, &mut self.session.world)?;
        let frame = show.look(&self.session.world, &eye, true);
        let pad = input.any_gamepad();
        let ([x, y], [right, up]) = (pad.left(), pad.right());
        let mut fed = crate::thumbs::Input {
            down: keys::down(input),
            stick: [x, y, right, up],
            look: input.look,
            cursor: if self.free { input.cursor } else { [0.5; 2] },
        };
        let fingers = input.touches.iter().map(|touch| Finger {
            id: touch.id,
            at: touch.place,
            ended: touch.ended,
        });
        let fingers: Vec<_> = fingers.collect();
        self.log.fingers(&fingers);
        let place = (window.size(), delta);
        self.session
            .finger((show.flat(), &frame), &fingers, place, &mut fed)?;
        let pressed = self.session.keys(&fed.down);
        self.struck |= pressed;
        self.session.lean(fed.stick);
        let cursor = fed.cursor;
        let fed = (pressed | self.struck, fed.look, cursor);
        self.session.wheel(show, frame.point(cursor), input.scroll)?;
        let pointer = pointer_of(&self.session.world, &eye, cursor, window.size());
        let buttons = self.session.hover(show, &frame, fed, (&typed(input), pointer))?;
        self.session.aim(&eye, cursor, window.size());
        self.free = buttons || is_flat(&self.session.world);
        self.keyed = self.session.has_menu()?;
        if self.free && !binding && input.pressed(Key::Escape) && !self.keyed {
            return Ok(Flow::Exit);
        }
        let begun = std::time::Instant::now();
        let mut waits = self.session.waits(show)?;
        self.session.online.idle();
        let (mut stage, mut steps) = (Stage::Scene, false);
        if let Some(curtain) = &mut self.curtain {
            let hold = curtain.hangs(waits, !show.drawn || show.is_loading(), show.is_restless());
            if hold != Hold::Gone {
                if show.drawn && !waits {
                    stage = Stage::Light;
                }
                #[cfg(feature = "rays")]
                if !self.plain {
                    curtain.show(window, stage);
                }
                waits = hold == Hold::Waits;
                steps = !waits;
            } else {
                self.curtain = None;
                show.load_first(false);
            }
        }
        let passed = if waits { 0.0 } else { delta };
        self.owed = (self.owed + passed).min(STEP * MOST_STEPS as f32);
        if steps {
            self.owed = STEP;
        }
        if self.session.films_now() {
            self.owed = STEP;
        }
        while self.owed >= STEP {
            self.owed -= STEP;
            if self.owed < STEP {
                self.between.remember(&mut self.session.world)?;
            }
            self.struck = 0;
            if self.session.advance()? {
                return Ok(Flow::Exit);
            }
        }
        let share = if self.session.films_now() {
            1.0
        } else {
            self.owed / STEP
        };
        let stepped = begun.elapsed().as_secs_f32();
        for (model, shape) in show.shapes.drain(..) {
            self.session.physics.learn(model, shape);
        }
        for (file, seconds) in show.lengths.drain(..) {
            self.session.films.learn(file, seconds);
        }
        for (model, moves) in show.moves.drain(..) {
            self.session.actors.learn(model, moves);
        }
        let sounds = &mut self.session.sounds;
        for problem in show.problems.drain(..).chain(sounds.problems.drain(..)) {
            self.log.problems += 1;
            crashes::tell(&problem);
        }
        for (name, flaws) in show.flaws.drain(..) {
            for flaw in flaws {
                crashes::tell(format_args!("shaders/{name}.glsl:{}: {}", flaw.line, flaw.text));
            }
        }
        self.between.blend(&mut self.session.world, share);
        let eye = seen(show, &mut self.session.world)?;
        sounds.hear(&mut self.session.world, &eye.ear(), &self.session.physics)?;
        let time = self.session.time();
        let passed = if self.session.is_paused()? { 0.0 } else { delta };
        self.session.aim_film(show);
        let world = &mut self.session.world;
        let begun = std::time::Instant::now();
        show.draw(world, eye, [true, true], time, [passed, delta])?;
        self.between.restore(&mut self.session.world);
        let drawn = begun.elapsed().as_secs_f32();
        self.session.film(show);
        let curtained = self.curtain.is_some();
        match &mut self.curtain {
            None => show.present()?,
            Some(curtain) if self.plain => {
                if let Some(canvas) = curtain.paint(window, stage) {
                    show.veil(canvas)?;
                }
            }
            Some(_) => {}
        }
        if let Some(frames) = &mut self.frames {
            *frames = frames.saturating_sub(1);
            if self.early > 0 {
                self.early -= 1;
            } else {
                self.times.push(delta);
                let work = self.waited.map(|waited| (delta - waited / 1000.0).max(0.0));
                self.work.extend(work);
                self.parts[0].push(stepped);
                self.parts[1].push(drawn);
            }
            self.waited = show.waited();
            if *frames == 0 {
                println!("{} {}", show.about(), pace(&mut self.times));
                if !self.work.is_empty() {
                    println!("without waiting for the graphics card: {}", pace(&mut self.work));
                }
                println!("steps of the game: {}", pace(&mut self.parts[0]));
                println!("preparing the picture: {}", pace(&mut self.parts[1]));
                println!("step {} things {}", self.session.at(), self.session.world.len());
                return Ok(Flow::Exit);
            }
        }
        if curtained {
            self.last = std::time::Instant::now();
        } else {
            self.tell_pace(delta);
        }
        self.log.frame(delta);
        self.name(window);
        #[cfg(feature = "live")]
        if let Some(teller) = &mut self.teller {
            teller.tell(&self.session.world);
        }
        self.session.turn(&mut self.turned);
        Ok(Flow::Continue)
    }
}

pub fn run(open: impl FnOnce(&Path) -> Result<Session>) -> Result<()> {
    let folder = phone::data()?;
    #[cfg(feature = "rays")]
    if std::env::args().any(|word| word == "--pack-light") {
        if let Err(error) = crate::traced::pack(&folder) {
            crashes::tell(&error);
            std::process::exit(1);
        }
        return Ok(());
    }
    if std::env::args().any(|word| word == "--pack-all") {
        return crate::ready::pack::make(&folder, open(&folder)?);
    }
    if std::env::args().any(|word| word == "--pack-assets") {
        return crate::ready::make(&folder, open(&folder)?);
    }
    crate::ready::keep_times(&folder);
    let settings = read(&folder.join("thrust.json"))?;
    let first = settings.get("scene").and_then(Value::as_str);
    let scene = settings_scene(&folder.join(first.unwrap_or("scenes/main.scene.json")))?;
    let title = settings.get("name").and_then(Value::as_str).unwrap_or("Game");
    let mut session = open(&folder)?;
    session.forgive_scripts();
    if phone::is_here() {
        session.on_phone(&settings);
    }
    if let Some(home) = home(title) {
        let version = settings
            .get("export")
            .and_then(|own| own.get("version")?.as_str());
        crashes::watch(&home, title, version.unwrap_or_default());
        session.keep_in(home);
    }
    for problem in session.load(&scene)? {
        crashes::tell(&problem);
    }
    meet(&mut session);
    let side = |index: usize, usual: u32| {
        let side = settings
            .get("window")
            .and_then(|window| window.get(index)?.as_u64());
        side.map_or(usual, |side| side.clamp(64, 16_384) as u32)
    };
    let name = first.map(|path| Places::of(&folder).scene_name(&folder.join(path)));
    session.call(name.as_deref().unwrap_or("main"));
    crashes::fact("scene", name.as_deref().unwrap_or("main"));
    #[cfg(feature = "vr")]
    if settings.get("vr").and_then(Value::as_bool) == Some(true) && !is_flat(&session.world) {
        let spot = crate::headset::Spot {
            title,
            root: &folder,
            cache: &folder.join("cache"),
            #[cfg(feature = "rays")]
            traced: crate::traced::is_wanted(&folder, &settings),
            #[cfg(not(feature = "rays"))]
            traced: false,
        };
        let found = crate::headset::find(&spot).and_then(|(mut source, show)| {
            if let Err(error) = source.begin() {
                drop(source);
                return Err(error);
            }
            Ok((source, show))
        });
        match found {
            Ok(source) => {
                let wanted = settings.get("vr_window").and_then(Value::as_bool) != Some(false);
                let size = [side(0, 1280), side(1, 720)];
                let mirror = wanted.then(|| crate::headset::Mirror::open(size)).flatten();
                return crate::headset::wear(session, source, mirror);
            }
            Err(error) => crashes::tell(&error),
        }
    }
    let opening = Opening {
        title: title.to_owned(),
        size: [side(0, 1280), side(1, 720)],
        full: settings.get("fullscreen").and_then(Value::as_bool) == Some(true),
        #[cfg(feature = "rays")]
        traced: !is_flat(&session.world) && crate::traced::is_wanted(&folder, &settings),
        steady: settings.get("vsync").and_then(Value::as_bool) != Some(false),
        album: album(title),
        folder,
        #[cfg(feature = "live")]
        teller: None,
    };
    show(session, opening)
}

pub fn show(session: Session, opening: Opening) -> Result<()> {
    let title = opening.title;
    let mut game = Game {
        free: is_flat(&session.world),
        keyed: false,
        session,
        #[cfg(feature = "rays")]
        coming: None,
        #[cfg(feature = "rays")]
        ahead: None,
        curtain: None,
        named: title.clone(),
        turned: None,
        log: phone::Log::default(),
        paced: [0.0; 3],
        title: title.clone(),
        plain: false,
        #[cfg(feature = "rays")]
        traced: opening.traced,
        folder: opening.folder,
        album: opening.album,
        trouble: String::new(),
        show: None,
        last: std::time::Instant::now(),
        owed: 0.0,
        between: Between::default(),
        struck: 0,
        times: Vec::new(),
        work: Vec::new(),
        waited: None,
        parts: Default::default(),
        early: argument("--after").unwrap_or(0),
        frames: argument("--frames"),
        full: opening.full,
        pane: Pane::new(opening.full),
        steady: opening.steady,
        #[cfg(feature = "live")]
        teller: opening.teller,
    };
    let config = WindowConfig {
        title,
        width: opening.size[0],
        height: opening.size[1],
    };
    thrust_platform::run(config, &mut game)
}

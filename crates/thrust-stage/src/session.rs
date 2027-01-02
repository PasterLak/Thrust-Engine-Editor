use crate::films::Films;
use crate::flat::Frame;
use crate::footing::Footing;
#[cfg(feature = "live")]
use crate::history::History;
#[cfg(feature = "live")]
use crate::laps::Laps;
#[cfg(feature = "loose")]
use crate::loose::Loose;
use crate::maker::Maker;
use crate::physics::Physics;
use crate::rules::Library;
use crate::saves::Shelf;
use crate::sound::Sounds;
use crate::{scene, settings};
use serde_json::Value;
#[cfg(feature = "live")]
use serde_json::json;
use std::path::{Path, PathBuf};
use thrust_core::math::Vec2;
use thrust_core::{Error, EventLog, Result};
use thrust_ecs::{Schedule, World, WorldLimits};
use thrust_jobs::{Jobs, JobsConfig};
use thrust_play::blocks::{Making, Moment};
use thrust_play::places::Places;
use thrust_play::{Clock, Controls, Language, Level, Mix, Radio, Widgets};
use thrust_reflect::Registry;
use thrust_reload::Project;
#[cfg(feature = "live")]
use thrust_reload::Reloader;

pub const STEP: f32 = 1.0 / 60.0;

enum Code {
    #[cfg(feature = "live")]
    Live(Box<Reloader>),
    #[cfg(feature = "loose")]
    Loose(Box<Loose>),
    Built(Box<(Schedule, Registry)>),
}

impl Code {
    fn types(&self) -> &Registry {
        match self {
            #[cfg(feature = "live")]
            Self::Live(reloader) => reloader.types(),
            #[cfg(feature = "loose")]
            Self::Loose(loose) => loose.types(),
            Self::Built(built) => &built.1,
        }
    }
}

pub struct Session {
    pub world: World,
    #[cfg(feature = "live")]
    pub history: History,
    #[cfg(feature = "live")]
    pub laps: Laps,
    code: Code,
    jobs: Jobs,
    pub physics: Physics,
    pub sounds: Sounds,
    pub films: Films,
    pub(crate) filming: crate::reel::Filming,
    pub(crate) repeats: crate::menu_keys::Repeats,
    pub(crate) widgets: Widgets,
    pub(crate) thumbs: crate::thumbs::Thumbs,
    pub(crate) pulled: Vec<thrust_ecs::Entity>,
    ways: crate::paths::Ways,
    pub actors: crate::actors::Actors,
    rules: Library,
    root: PathBuf,
    pub(crate) shelf: Shelf,
    pub(crate) footing: Footing,
    maker: Maker,
    cloths: crate::cloths::Cloths,
    grasps: crate::grasps::Grasps,
    pub(crate) faults: crate::faults::Faults,
    pub(crate) online: crate::online::Online,
    #[cfg(feature = "live")]
    pub(crate) draft: Option<(String, Value)>,
}

fn jobs() -> Result<Jobs> {
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    Jobs::new(JobsConfig {
        workers,
        guests: workers + 1,
    })
    .map_err(|error| Error::new(error.code(), error))
}

impl Session {
    fn with(mut world: World, code: Code, root: &Path, shelf: Shelf) -> Result<Self> {
        let rules = Library::open(root);
        rules.start(&mut world);
        let settings = settings::read(&root.join("thrust.json")).unwrap_or_default();
        let title = settings["name"].as_str().unwrap_or("Game").to_owned();
        Ok(Self {
            world,
            #[cfg(feature = "live")]
            history: History::default(),
            #[cfg(feature = "live")]
            laps: Laps::default(),
            code,
            jobs: jobs()?,
            physics: Physics::default(),
            films: Films::default(),
            filming: crate::reel::Filming::default(),
            repeats: crate::menu_keys::Repeats::default(),
            sounds: Sounds::new(&Places::of(root).home("assets")),
            widgets: Widgets::default(),
            thumbs: crate::thumbs::Thumbs::default(),
            pulled: Vec::new(),
            ways: crate::paths::Ways::default(),
            actors: crate::actors::Actors::default(),
            rules,
            root: root.to_owned(),
            shelf,
            footing: Footing::default(),
            maker: Maker::new(root),
            cloths: crate::cloths::Cloths::default(),
            grasps: crate::grasps::Grasps::default(),
            faults: crate::faults::Faults::default(),
            online: crate::online::Online::new(&title),
            #[cfg(feature = "live")]
            draft: None,
        })
    }

    #[cfg(feature = "live")]
    pub fn live(library: &Path, root: &Path) -> Result<Self> {
        let mut world = World::new(WorldLimits::default());
        let binds = crate::keys::of_project(root);
        world.insert_resource(binds.clone());
        let code = if library.as_os_str().is_empty() {
            Code::Loose(Box::new(Loose::open(&root.join("scripts"), &mut world, true)?))
        } else {
            Code::Live(Box::new(Reloader::open(library, &mut world)?))
        };
        world.insert_resource(binds);
        let shelf = Shelf::new(root.join(".thrust").join("saves"), false);
        Self::with(world, code, root, shelf)
    }

    #[cfg(feature = "loose")]
    pub fn packed(root: &Path) -> Result<Self> {
        let mut world = World::new(WorldLimits::default());
        let binds = crate::keys::of_project(root);
        world.insert_resource(binds.clone());
        let loose = Loose::open(&root.join("scripts"), &mut world, false)?;
        world.insert_resource(binds);
        let shelf = Shelf::new(root.join("saves"), true);
        Self::with(world, Code::Loose(Box::new(loose)), root, shelf)
    }

    pub fn built(project: &Project, root: &Path) -> Result<Self> {
        let mut world = World::new(WorldLimits::default());
        let schedule = project.begin(&mut world)?;
        world.insert_resource(crate::keys::of_project(root));
        let mut registry = Registry::default();
        (project.types)(&mut registry);
        let code = Code::Built(Box::new((schedule, registry)));
        Self::with(world, code, root, Shelf::new(root.join("saves"), true))
    }

    pub fn keep_in(&mut self, folder: PathBuf) {
        self.shelf = Shelf::new(folder, true);
    }

    pub fn parts(&mut self) -> (&mut World, &Registry) {
        (&mut self.world, self.code.types())
    }

    #[cfg(feature = "live")]
    pub fn poll(&mut self) -> Result<Option<Value>> {
        self.rules.poll();
        let found = match &mut self.code {
            Code::Live(reloader) => reloader.poll(&mut self.world)?,
            Code::Loose(loose) => loose.poll(&mut self.world)?,
            Code::Built(_) => None,
        };
        let Some(reload) = found else {
            return Ok(None);
        };
        self.rules.parts_changed();
        if !reload.migrated.is_empty() || !reload.removed.is_empty() {
            self.history.clear();
        }
        Ok(Some(json!({
            "say": "reloaded", "number": reload.number, "migrated": reload.migrated, "removed": reload.removed,
        })))
    }

    pub fn feed(&mut self, held: u32, look: [f32; 2], cursor: [f32; 2], frame: &Frame) {
        let names = self
            .world
            .resource_mut::<thrust_play::Binds>()
            .map(|mut binds| (binds.names(), binds.keys_down()));
        if let Some(mut controls) = self.world.resource_mut::<Controls>() {
            controls.point = frame.point(cursor);
            (controls.middle, controls.half) = (frame.middle, frame.half);
            if let Some((names, keys)) = names {
                controls.name(names);
                controls.feed_keys(keys);
            }
            controls.feed(held, Vec2::from(look));
        }
    }

    pub fn load(&mut self, value: &Value) -> Result<Vec<String>> {
        #[cfg(feature = "live")]
        self.history.clear();
        self.physics.clear();
        self.cloths.clear(&mut self.world);
        self.grasps.clear();
        self.footing = Footing::default();
        self.ways.clear();
        self.sounds.silence();
        self.online.new_scene();
        let phone = self.world.resource::<thrust_play::Phone>().cloned();
        let (world, registry) = self.parts();
        let problems = scene::load(world, registry, value)?;
        world.insert_resource(Controls::default());
        world.insert_resource(phone.unwrap_or_default());
        self.widgets = Widgets::default();
        self.unpack();
        crate::language::begin(&mut self.world, &self.root);
        self.answer()?;
        Ok(problems)
    }

    pub fn call(&mut self, name: &str) {
        if let Some(mut level) = self.world.resource_mut::<Level>() {
            name.clone_into(&mut level.name);
        }
    }

    pub(crate) fn hand(&mut self, data: String) {
        if let Some(mut level) = self.world.resource_mut::<Level>() {
            level.given = data;
        }
    }

    pub fn enter(&mut self, value: &Value, name: &str) -> Result<Vec<String>> {
        let mix = self.world.resource::<Mix>().copied().unwrap_or_default();
        let language = self.world.resource::<Language>().map(|own| own.now.clone());
        let controls = self.world.resource::<Controls>().map(|own| own.still_held());
        self.pack();
        self.maker.forget();
        self.online.goes_on();
        let problems = self.load(value)?;
        self.world.insert_resource(mix);
        if let Some((mut own, now)) = self.world.resource_mut::<Language>().zip(language) {
            own.now = now;
        }
        self.world.insert_resource(controls.unwrap_or_default());
        crate::crashes::fact("scene", name);
        self.call(name);
        Ok(problems)
    }

    pub fn wants_out(&mut self) -> bool {
        let level = self.world.resource_mut::<Level>();
        level.is_some_and(|mut level| std::mem::take(&mut level.quit))
    }

    #[cfg(feature = "live")]
    fn drafted(&self, name: &str) -> Option<Value> {
        let (known, scene) = self.draft.as_ref()?;
        (known == name).then(|| scene.clone())
    }

    #[cfg(not(feature = "live"))]
    fn drafted(&self, _name: &str) -> Option<Value> {
        None
    }

    pub fn travel(&mut self) -> Result<Option<(String, Vec<String>)>> {
        if let Some(loaded) = self.keep_saves()? {
            return Ok(Some(loaded));
        }
        let next = self.world.resource_mut::<Level>();
        let (next, along) = next
            .map(|mut level| (std::mem::take(&mut level.next), std::mem::take(&mut level.along)))
            .unwrap_or_default();
        if next.is_empty() {
            return Ok(None);
        }
        let scene = match self.drafted(&next) {
            Some(scene) => scene,
            None => settings::scene(&settings::scene_path(&self.root, &next))?,
        };
        let stays = self
            .world
            .resource::<Level>()
            .is_some_and(|level| level.name == next);
        let (world, registry) = self.parts();
        let kept = if stays {
            Vec::new()
        } else {
            scene::shared(world, registry, &scene)
        };
        let packed = if stays {
            Vec::new()
        } else {
            crate::travel::pack(world, registry)
        };
        let problems = self.enter(&scene, &next)?;
        self.hand(along);
        let (world, registry) = self.parts();
        scene::share(world, registry, &kept)?;
        crate::travel::unpack(world, registry, packed)?;
        Ok(Some((next, problems)))
    }

    pub(crate) fn run_scripts(&mut self) -> Result<()> {
        match &mut self.code {
            #[cfg(feature = "live")]
            Code::Live(reloader) => reloader.run(&mut self.world, &self.jobs),
            #[cfg(feature = "loose")]
            Code::Loose(loose) => loose.run(&mut self.world, &self.jobs),
            Code::Built(built) => built.0.run(&mut self.world, &self.jobs),
        }
    }

    pub(crate) fn signal(&mut self, clicks: bool) -> Result<()> {
        let (world, registry) = self.parts();
        thrust_play::play_signals(world, registry, STEP, clicks)
    }

    fn decide(&mut self) -> Result<()> {
        self.rules.step(&mut self.world, self.code.types())?;
        #[cfg(feature = "live")]
        self.laps.lap("rules");
        let ran = self.run_scripts();
        self.forgiven(ran)?;
        #[cfg(feature = "live")]
        self.laps.lap("scripts");
        self.rules.link(&mut self.world, self.code.types())?;
        #[cfg(feature = "live")]
        self.laps.lap("formulas");
        Ok(())
    }

    fn make(&mut self) -> Result<()> {
        let due = self.world.resource_mut::<Making>();
        let due = due.map(|mut making| making.take()).unwrap_or_default();
        if due.is_empty() {
            return Ok(());
        }
        let registry = self.code.types();
        self.maker.make(&mut self.world, registry, &due)
    }

    pub fn step(&mut self) -> Result<()> {
        crate::language::follow(&mut self.world, &self.root);
        if let Some(mut moment) = self.world.resource_mut::<Moment>() {
            moment.pass(STEP);
        }
        self.online.before(&mut self.world, self.code.types())?;
        if self.is_paused()? {
            return self.stand();
        }
        if let Some(mut controls) = self.world.resource_mut::<Controls>() {
            controls.look_around(STEP);
        }
        let pace = self.pace();
        #[cfg(feature = "live")]
        self.laps.start();
        let number = self.world.resource::<Clock>().map_or(0, |clock| clock.step);
        #[cfg(feature = "live")]
        let types = match &self.code {
            Code::Live(reloader) => Some(reloader.types()),
            Code::Loose(loose) => Some(loose.types()),
            Code::Built(_) => None,
        };
        #[cfg(feature = "live")]
        if let Some(types) = types {
            self.history.keep(number, &self.world, types.codecs())?;
        }
        #[cfg(feature = "live")]
        self.laps.lap("keep");
        if let Some(mut clock) = self.world.resource_mut::<Clock>() {
            clock.step += 1;
            clock.delta = pace;
        }
        let time = self.time();
        if let Some(mut clock) = self.world.resource_mut::<Clock>() {
            clock.time = time;
        }
        if let Some(mut log) = self.world.resource_mut::<EventLog>() {
            log.set_step(u64::from(number) + 1);
        }
        if let Some(mut radio) = self.world.resource_mut::<Radio>() {
            radio.turn();
        }
        self.use_widgets()?;
        let (world, registry) = self.parts();
        thrust_play::play_tracks(world, registry, pace)?;
        #[cfg(feature = "live")]
        self.laps.lap("widgets");
        let lent = self.physics.lend(&mut self.world);
        let decided = self.decide();
        self.physics.take_back(&mut self.world, lent);
        decided?;
        self.make()?;
        self.ways.step(&mut self.world, &self.physics, pace)?;
        #[cfg(feature = "live")]
        self.laps.lap("ways");
        self.grasps.step(&mut self.world, &self.physics, pace)?;
        self.physics.step(&mut self.world, pace)?;
        crate::breaking::step(&mut self.world, &mut self.physics, pace)?;
        self.cloths.step(&mut self.world, &mut self.physics, pace)?;
        #[cfg(feature = "live")]
        self.laps.lap("physics");
        crate::chase::step(&mut self.world, pace)?;
        crate::arm::step(&mut self.world, &self.physics, pace)?;
        self.signal(false)?;
        #[cfg(feature = "live")]
        self.laps.lap("follow");
        self.act()?;
        #[cfg(feature = "live")]
        self.laps.lap("moves");
        self.films.step(&mut self.world, pace)?;
        self.sounds.step(&mut self.world, pace)?;
        self.online.after(&mut self.world, self.code.types())?;
        #[cfg(feature = "live")]
        self.laps.lap("sounds");
        self.answer()?;
        if let Some(mut controls) = self.world.resource_mut::<Controls>() {
            controls.settle();
        }
        #[cfg(feature = "live")]
        self.laps.lap("widgets");
        #[cfg(feature = "live")]
        self.laps.finish(number + 1);
        Ok(())
    }

    #[cfg(feature = "live")]
    pub fn rewind(&mut self, step: u32) -> Result<()> {
        let registry = self.code.types();
        self.history.restore(step, &mut self.world, registry.codecs())?;
        self.physics.hang_anew();
        self.answer()
    }

    pub fn at(&self) -> u32 {
        self.world.resource::<Clock>().map_or(0, |clock| clock.step)
    }
}

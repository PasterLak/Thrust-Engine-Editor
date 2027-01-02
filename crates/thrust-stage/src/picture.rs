use crate::actors::Moves;
use crate::eye::{Eye, places};
use crate::finish::Finish;
use crate::loader::{Loader, Surfaces, Wanted};
use crate::{physics, settings};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use thrust_asset::{Mesh, Model};
use thrust_core::math::{Affine3A, Vec3};
use thrust_core::{QuickMap, QuickSet, Result};
use thrust_ecs::{Entity, World};
#[cfg(feature = "live")]
use thrust_gl::FrameStats;
use thrust_gl::{Environment, Renderer, RendererConfig, SceneRoom, View, Visibility};
use thrust_platform::GlContext;
use thrust_play::places::Places;
use thrust_play::{Graphics, Look, Place, Shape, Weather};
use thrust_scene::{InstanceId, MaterialId, MeshId};

mod ahead;
#[cfg(feature = "live")]
mod aim;
mod arrivals;
pub(crate) mod cast;
#[cfg(feature = "live")]
mod cover;
pub mod darkroom;
#[cfg(feature = "live")]
mod draft;
pub mod drapes;
mod dresses;
mod effects;
mod extras;
#[cfg(feature = "vr")]
pub(crate) mod eyes;
mod gather;
mod graphics;
mod ground;
#[cfg(all(feature = "rays", feature = "vr"))]
mod haste;
mod husks;
mod key;
mod lamps;
#[cfg(feature = "live")]
mod light;
#[cfg(feature = "rays")]
mod marks;
mod outlines;
#[cfg(feature = "live")]
pub(crate) mod oven;
mod own_air;
pub(crate) mod painter;
#[cfg(feature = "rays")]
mod pen;
mod plain_room;
#[cfg(feature = "rays")]
mod plumes;
#[cfg(feature = "rays")]
pub(crate) mod rays;
mod scans;
mod screens;
mod skies;
mod splinters;
mod stock;
mod strands;
mod strew;
#[cfg(feature = "live")]
pub(crate) mod studio;
mod things;
#[cfg(feature = "rays")]
mod tuning;
mod warmth;
mod weather;

use cast::{Body, Cast};
use dresses::Dresses;
use effects::Effects;
use extras::Wide;
use key::Key;
use painter::Painter;
use stock::{Batch, Rest, Stand};
use strew::Bed;
use warmth::Warmth;

const ROOM: SceneRoom = SceneRoom {
    instances: 16_384,
    meshes: 2048,
    parts: 8192,
    materials: 4096,
    lamps: 0,
    decals: 0,
    megabytes: 192,
    upload_megabytes: 64,
};
#[cfg(feature = "rays")]
const FIRST_ROOM: [u32; 2] = if cfg!(feature = "live") {
    [ROOM.megabytes, ROOM.upload_megabytes]
} else {
    [64, 16]
};
const PLAIN_ROOM: [u32; 2] = if cfg!(feature = "live") {
    [64, 64]
} else {
    [16, 16]
};

struct Drawn {
    mesh: MeshId,
    materials: Vec<MaterialId>,
    visibility: Visibility,
    #[cfg(feature = "live")]
    shape: Arc<Solid>,
    users: usize,
    fixed: bool,
}

struct Solid {
    model: Option<Arc<Model>>,
    own: Option<Mesh>,
    #[cfg(feature = "live")]
    bounds: [Vec3; 2],
}

impl Solid {
    fn meshes(&self) -> impl Iterator<Item = &Mesh> {
        let parts = self.model.iter().flat_map(|model| &model.parts);
        parts.map(|part| &part.mesh).chain(&self.own)
    }
}

struct Actor {
    key: Key,
    instance: InstanceId,
    matrix: Affine3A,
    guided: bool,
    seen: u32,
    tally: u32,
}

#[cfg(feature = "live")]
pub struct Outline {
    pub matrix: Affine3A,
    pub low: Vec3,
    pub high: Vec3,
}

pub struct Show {
    root: std::path::PathBuf,
    warmth: Warmth,
    #[cfg(feature = "live")]
    pub oven: oven::Oven,
    #[cfg(feature = "live")]
    pub studio: studio::Studio,
    renderer: Painter,
    #[cfg(feature = "live")]
    pub wells: QuickMap<glow::Framebuffer, glow::Framebuffer>,
    loader: Loader,
    models: QuickMap<String, Arc<Model>>,
    finishes: QuickMap<String, (u32, Finish)>,
    pub dresses: Dresses,
    pub worn_out: bool,
    edition: u32,
    counted: u32,
    tally: u32,
    model_editions: QuickMap<String, u32>,
    batch: Option<Batch>,
    rest: Rest,
    restless: Option<std::time::Instant>,
    movers: QuickSet<Entity>,
    asked_shards: QuickSet<String>,
    strewn: QuickMap<Entity, Bed>,
    sighted: Option<Vec3>,
    stood: Option<Vec3>,
    wide: Wide,
    tied: QuickMap<String, MaterialId>,
    known: BTreeSet<Surfaces>,
    darkroom: darkroom::Darkroom,
    pub trouble: String,
    husks: husks::Husks,
    patient: bool,
    spare: [u32; 2],
    arrived: bool,
    solids: QuickMap<(Shape, String), Arc<Solid>>,
    drawn: QuickMap<Key, Drawn>,
    actors: QuickMap<Entity, Actor>,
    strands: QuickMap<Entity, Vec<Actor>>,
    outlines: outlines::Outlines,
    cast: Cast,
    drapes: drapes::Drapes,
    effects: Effects,
    grounds: ground::Grounds,
    bodies: QuickMap<String, Arc<Body>>,
    begun: std::time::Instant,
    pub near: Option<Entity>,
    pub previews: bool,
    #[cfg(feature = "live")]
    moving: bool,
    lamps: lamps::Lamps,
    round: u32,
    stale: bool,
    #[cfg(feature = "live")]
    first: usize,
    #[cfg(feature = "live")]
    worn: QuickMap<MaterialId, Finish>,
    fresh: bool,
    weather: Option<Environment>,
    #[cfg(feature = "rays")]
    plumes: Vec<thrust_render::VolumeEmitter>,
    #[cfg(feature = "rays")]
    traces: marks::Traces,
    skies: skies::Skies,
    plain: graphics::Plain,
    scans: scans::Scans,
    pub screens: screens::Screens,
    #[cfg(feature = "live")]
    pub light: light::Light,
    #[cfg(feature = "live")]
    echo: u32,
    pub problems: Vec<String>,
    pub shapes: Vec<(String, Arc<physics::Solid>)>,
    pub moves: Vec<(String, Moves)>,
    pub lengths: Vec<(String, f32)>,
}

#[cfg(feature = "rays")]
pub fn shader_sources(root: &Path) -> Vec<thrust_gl::SurfaceShader> {
    let mut all: Vec<_> = ground::looks().into();
    all.extend(dresses::sources(root));
    all
}

impl Show {
    pub fn new(context: GlContext, size: [u32; 2], root: &Path, cache: &Path) -> Result<Self> {
        Self::with(Self::plain(context, size, root)?, root, cache)
    }

    fn plain(context: GlContext, size: [u32; 2], root: &Path) -> Result<Painter> {
        let config = RendererConfig {
            output: size,
            quality: settings::quality(root),
            coding: crate::phone::is_here().then(crate::phone::coding),
        };
        Ok(Painter::Plain(Box::new(Renderer::new(context, &config)?)))
    }

    pub fn with(renderer: Painter, root: &Path, cache: &Path) -> Result<Self> {
        Self::loaded_by(
            Loader::new(&Places::of(root).home("assets"), cache)?,
            renderer,
            root,
        )
    }

    fn loaded_by(loader: Loader, renderer: Painter, root: &Path) -> Result<Self> {
        let spare = match renderer {
            #[cfg(feature = "rays")]
            Painter::Rays(_) => FIRST_ROOM,
            _ => PLAIN_ROOM,
        };
        let mut show = Self {
            root: root.to_owned(),
            warmth: Warmth::default(),
            #[cfg(feature = "live")]
            oven: oven::Oven::default(),
            #[cfg(feature = "live")]
            studio: studio::Studio::default(),
            renderer,
            #[cfg(feature = "live")]
            wells: QuickMap::default(),
            loader,
            models: QuickMap::default(),
            finishes: QuickMap::default(),
            dresses: Dresses::new(root),
            worn_out: false,
            edition: 0,
            counted: 0,
            tally: 0,
            model_editions: QuickMap::default(),
            batch: None,
            rest: Rest::default(),
            restless: None,
            movers: QuickSet::default(),
            asked_shards: QuickSet::default(),
            strewn: QuickMap::default(),
            sighted: None,
            stood: None,
            wide: Wide::default(),
            tied: QuickMap::default(),
            known: BTreeSet::new(),
            darkroom: darkroom::Darkroom::default(),
            trouble: String::new(),
            husks: husks::Husks::default(),
            patient: false,
            spare,
            arrived: false,
            solids: QuickMap::default(),
            drawn: QuickMap::default(),
            actors: QuickMap::default(),
            strands: QuickMap::default(),
            outlines: outlines::Outlines::default(),
            cast: Cast::default(),
            drapes: drapes::Drapes::default(),
            effects: Effects::default(),
            grounds: ground::Grounds::default(),
            bodies: QuickMap::default(),
            begun: std::time::Instant::now(),
            near: None,
            previews: false,
            #[cfg(feature = "live")]
            moving: false,
            moves: Vec::new(),
            lengths: Vec::new(),
            lamps: lamps::Lamps::default(),
            round: 0,
            stale: false,
            #[cfg(feature = "live")]
            first: 0,
            #[cfg(feature = "live")]
            worn: QuickMap::default(),
            fresh: true,
            weather: None,
            #[cfg(feature = "rays")]
            plumes: Vec::new(),
            #[cfg(feature = "rays")]
            traces: marks::Traces::default(),
            skies: skies::Skies::default(),
            plain: graphics::Plain::default(),
            scans: scans::Scans::default(),
            screens: screens::Screens::default(),
            #[cfg(feature = "live")]
            light: light::Light::default(),
            #[cfg(feature = "live")]
            echo: 0,
            problems: Vec::new(),
            shapes: Vec::new(),
        };
        for (name, value) in settings::materials(root) {
            show.learn(&name, &value);
        }
        show.learn_shaders();
        #[cfg(feature = "live")]
        show.dresses.touch(false);
        show.rebuild(None)?;
        Ok(show)
    }

    #[cfg(feature = "rays")]
    pub fn traced(rays: rays::Rays, root: &Path, loader: Loader) -> Result<Self> {
        Self::loaded_by(loader, Painter::Rays(Box::new(rays)), root)
    }

    #[cfg(feature = "live")]
    pub fn loading(&self) -> usize {
        self.loader.left
    }

    #[cfg(feature = "live")]
    pub fn assets_changed(&mut self, touched: &[&str]) {
        self.loader.renew(touched);
    }

    pub fn learn(&mut self, name: &str, value: &serde_json::Value) {
        self.edition += 1;
        #[cfg(feature = "live")]
        self.dresses.touch(true);
        self.finishes
            .insert(name.to_owned(), (self.edition, Finish::read(value)));
    }

    #[cfg(feature = "live")]
    pub fn unlearn(&mut self, name: &str) {
        self.edition += 1;
        self.finishes.remove(name);
    }

    pub fn is_restless(&self) -> bool {
        self.restless.is_some()
    }

    pub fn store(&self) -> Arc<thrust_asset::AssetStore> {
        self.loader.store.clone()
    }

    pub fn is_loading(&self) -> bool {
        self.loader.is_busy()
    }

    pub fn fetch(&mut self, models: &[String]) -> bool {
        let mut coming = false;
        for model in models {
            if !self.loader.has_failed(model) || self.patient && self.loader.may_retry(model) {
                self.loader.ask(Wanted::Model(model.clone()));
                coming = true;
            }
        }
        coming
    }

    pub fn sync(&mut self, world: &mut World, delta: f32) -> Result<()> {
        self.collect();
        self.recall_light(world);
        self.tune(world)?;
        self.populate(world, delta)
    }

    fn populate(&mut self, world: &mut World, delta: f32) -> Result<()> {
        let places = places(world)?;
        self.count_editions();
        self.update_lamps(world, &places)?;
        self.gather_actors(world, &places)?;
        self.stale |= self.cast.lacks();
        self.gather_cloths(world, &places)?;
        let effects = self.find_effects(world)?;
        self.stale |= self.effects.lacks();
        self.survey(world, &places)?;
        let mut query = world.query::<(Entity, &Place, &Look), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, ..)| entity).collect();
        let cast = self.cast.playing.iter().map(|playing| playing.entity);
        let hung = self.drapes.list.iter().map(|drape| drape.entity);
        let acting: QuickSet<_> = cast.chain(hung).collect();
        let entities: Vec<_> = entities
            .into_iter()
            .filter(|entity| !acting.contains(entity))
            .collect();
        self.round = self.round.wrapping_add(1);
        if self.stale {
            let stand = Stand {
                world,
                places: &places,
                entities: &entities,
            };
            if self.is_held(&stand) {
                return Ok(());
            }
            self.rebuild(Some(&stand))?;
        }
        self.cast.play(&mut self.renderer);
        self.play_cloths(world, &places, delta)?;
        self.throw(world, &places, &effects, delta)?;
        #[cfg(feature = "rays")]
        self.raise_plumes(world, &places)?;
        #[cfg(feature = "rays")]
        self.leave_marks(world, &places)?;
        #[cfg(feature = "live")]
        self.preview_shaders(world);
        self.lay_grounds(world, &places)?;
        self.lay_scans(world, &places)?;
        self.lay_screens(world, &places)?;
        self.stretch(world, &places)?;
        self.ask_shards(world, &places)?;
        let placed = self.place_all(world, &places, &entities);
        self.or_later(placed)?;
        let strewn = self.strew(world, &places);
        self.or_later(strewn)?;
        let outlined = self.draw_outlines(world, &places);
        self.or_later(outlined)?;
        let dropped = self.drop_gone();
        self.or_later(dropped)?;
        self.shed();
        Ok(())
    }

    fn surroundings(&mut self, world: &World) -> (Environment, bool) {
        let fallback = Weather::default();
        let weather = world.resource::<Weather>().unwrap_or(&fallback);
        let environment = weather::environment(weather);
        let jumped = self
            .weather
            .is_none_or(|before| weather::jumped(&before, &environment));
        let reset = std::mem::take(&mut self.fresh) || jumped;
        self.weather = Some(environment);
        (environment, reset)
    }

    #[cfg(feature = "vr")]
    pub fn render_eyes(
        &mut self,
        world: &World,
        view: &thrust_gl::Eyes<'_>,
        layers: &eyes::Layers,
    ) -> Result<()> {
        if let Some(eye) = view.eyes.first() {
            self.focus(eye.pose.position);
        }
        self.paint_air(world, false)?;
        self.furnish(world);
        let (environment, reset) = self.surroundings(world);
        let view = thrust_gl::Eyes { reset, ..*view };
        self.renderer.render_eyes(&view, layers, &environment)
    }

    #[cfg(feature = "live")]
    pub fn is_plain(&self) -> bool {
        self.renderer.is_plain()
    }

    #[cfg(feature = "live")]
    pub fn painter(&mut self) -> &mut Painter {
        &mut self.renderer
    }

    pub fn render(&mut self, world: &World, eye: Eye, time: f32, delta: f32) -> Result<()> {
        self.focus(eye.from);
        let moved = self.stood.replace(eye.from) != Some(eye.from);
        #[cfg(feature = "live")]
        let plain = self.dresses.cover.is_some();
        #[cfg(not(feature = "live"))]
        let plain = false;
        self.paint_air(world, plain)?;
        self.furnish(world);
        #[cfg_attr(not(feature = "live"), allow(unused_mut))]
        let (mut environment, reset) = self.surroundings(world);
        #[cfg(feature = "live")]
        if let Some(kind) = &self.dresses.cover {
            cover::tell(kind, &mut environment);
        }
        #[cfg(feature = "live")]
        let time = if self.moving {
            self.begun.elapsed().as_secs_f32()
        } else {
            time
        };
        let reset = reset || moved && delta == 0.0 && self.renderer.is_plain();
        let view = View {
            eye: eye.from,
            forward: eye.forward,
            vertical_fov: eye.angle,
            time,
            delta,
            reset,
            debug: world.resource::<Graphics>().map_or(0, |graphics| graphics.buffer),
        };
        #[cfg(feature = "live")]
        {
            self.studio.shot = Some((view, environment));
            self.echo = self.echo.saturating_sub(1);
        }
        self.renderer.roll(eye.lean.unwrap_or(0.0));
        self.renderer.render(&view, &environment)
    }

    pub fn resize(&mut self, size: [u32; 2]) -> Result<()> {
        #[cfg(feature = "live")]
        self.wells.clear();
        self.renderer.resize(size)
    }

    #[cfg(feature = "live")]
    pub fn read(&self) -> Result<Vec<u8>> {
        self.renderer.read_picture()
    }

    #[cfg(feature = "rays")]
    pub fn rays(&mut self) -> Option<&mut rays::Rays> {
        self.renderer.traced()
    }

    pub fn waited(&self) -> Option<f32> {
        self.renderer.waited()
    }

    pub fn effort(&self) -> (f32, Option<[u32; 2]>, f32) {
        self.renderer.effort()
    }

    pub fn about(&self) -> String {
        self.renderer.about()
    }

    pub fn present(&mut self) -> Result<()> {
        self.renderer.present()
    }

    #[cfg(feature = "live")]
    pub fn stats(&self) -> FrameStats {
        self.renderer.stats()
    }
}

use crate::actors::Moves;
use crate::eye::{Eye, matrix_of, places};
use crate::finish::Finish;
use crate::loader::{Loaded, Loader, Surfaces, Wanted};
use crate::{physics, settings, shapes};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;
use thrust_asset::{MaterialSource, Mesh, Model};
use thrust_core::Result;
use thrust_core::math::Affine3A;
#[cfg(feature = "live")]
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
#[cfg(feature = "live")]
use thrust_gl::FrameStats;
use thrust_gl::{
    Environment, Instance, Material, Motion, Renderer, RendererConfig, SceneDesc, SceneMesh, SceneRoom, View,
    Visibility,
};
use thrust_platform::GlContext;
use thrust_play::{Look, Place, Shape, Weather};

#[cfg(feature = "live")]
mod aim;
pub(crate) mod cast;
#[cfg(feature = "live")]
mod cover;
#[cfg(feature = "live")]
mod draft;
mod dresses;
mod effects;
mod gather;
mod ground;
mod key;
mod lamps;
#[cfg(feature = "live")]
mod light;
#[cfg(feature = "live")]
pub(crate) mod oven;
pub(crate) mod painter;
#[cfg(feature = "rays")]
pub(crate) mod rays;
mod scans;
mod screens;
mod skies;
mod strands;
#[cfg(feature = "live")]
pub(crate) mod studio;
mod warmth;

use cast::{Body, Cast};
use dresses::Dresses;
use effects::Effects;
use key::Key;
use painter::Painter;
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

struct Drawn {
    mesh: usize,
    materials: Vec<usize>,
    #[cfg(feature = "live")]
    shape: Arc<Solid>,
    users: usize,
}

struct Solid {
    meshes: Vec<Mesh>,
    #[cfg(feature = "live")]
    bounds: [Vec3; 2],
}

struct Actor {
    key: Key,
    instance: usize,
    matrix: Affine3A,
    seen: u32,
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
    loader: Loader,
    models: HashMap<String, Arc<Model>>,
    finishes: HashMap<String, (u32, Finish)>,
    pub dresses: Dresses,
    pub worn_out: bool,
    edition: u32,
    known: BTreeSet<Surfaces>,
    solids: HashMap<(Shape, String), Arc<Solid>>,
    drawn: HashMap<Key, Drawn>,
    actors: HashMap<Entity, Actor>,
    strands: HashMap<Entity, Vec<Actor>>,
    cast: Cast,
    effects: Effects,
    grounds: ground::Grounds,
    bodies: HashMap<String, Arc<Body>>,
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
    fresh: bool,
    weather: [f32; 6],
    skies: skies::Skies,
    scans: scans::Scans,
    screens: screens::Screens,
    #[cfg(feature = "live")]
    pub light: light::Light,
    #[cfg(feature = "live")]
    echo: u32,
    pub problems: Vec<String>,
    pub shapes: Vec<(String, Arc<physics::Solid>)>,
    pub moves: Vec<(String, Moves)>,
    pub lengths: Vec<(String, f32)>,
}

fn painted(look: &Look, source: &MaterialSource) -> Material {
    Material {
        normal: source.normal.clone(),
        arm: source.arm.clone(),
        albedo: source.albedo.clone(),
        cutout: source.cutout,
        color: [1.0; 3],
        ..Finish::of(look).material(false)
    }
}

fn worn(look: &Look, model: &Model, own: bool, finish: &Finish, ready: bool) -> Vec<Material> {
    let sources = model.materials.iter();
    if own {
        sources.map(|source| painted(look, source)).collect()
    } else {
        sources.map(|_| finish.material(ready)).collect()
    }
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
            coding: None,
        };
        Ok(Painter::Plain(Box::new(Renderer::new(context, &config)?)))
    }

    pub fn with(renderer: Painter, root: &Path, cache: &Path) -> Result<Self> {
        let mut show = Self {
            root: root.to_owned(),
            warmth: Warmth::default(),
            #[cfg(feature = "live")]
            oven: oven::Oven::default(),
            #[cfg(feature = "live")]
            studio: studio::Studio::default(),
            renderer,
            loader: Loader::new(&root.join("assets"), cache)?,
            models: HashMap::new(),
            finishes: HashMap::new(),
            dresses: Dresses::new(root),
            worn_out: false,
            edition: 0,
            known: BTreeSet::new(),
            solids: HashMap::new(),
            drawn: HashMap::new(),
            actors: HashMap::new(),
            strands: HashMap::new(),
            cast: Cast::default(),
            effects: Effects::default(),
            grounds: ground::Grounds::default(),
            bodies: HashMap::new(),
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
            fresh: true,
            weather: [f32::NAN; 6],
            skies: skies::Skies::default(),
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
        show.rebuild()?;
        Ok(show)
    }

    #[cfg(feature = "rays")]
    pub fn traced(rays: rays::Rays, root: &Path, cache: &Path) -> Result<Self> {
        Self::with(Painter::Rays(Box::new(rays)), root, cache)
    }

    fn rebuild(&mut self) -> Result<()> {
        self.drawn.clear();
        self.actors.clear();
        self.strands.clear();
        self.grounds.forget();
        #[cfg(not(feature = "live"))]
        self.solids.clear();
        #[cfg(feature = "live")]
        self.known.retain(|used| self.loader.has(used));
        let mut desc = SceneDesc {
            materials: vec![Material::default()],
            room: ROOM,
            baked: self.warmth.light(),
            ..SceneDesc::default()
        };
        desc.materials.extend(self.known.iter().map(Surfaces::material));
        self.lamps.enter(&mut desc);
        self.cast.enter(&mut desc);
        self.effects.enter(&mut desc);
        self.renderer.load_scene(&desc, &self.loader.store)?;
        self.cast.dress(&mut self.renderer)?;
        #[cfg(feature = "live")]
        {
            self.first = desc.materials.len();
            self.grounds.cover(self.dresses.cover.is_some());
            self.cover_all()?;
        }
        self.stale = false;
        self.fresh = true;
        Ok(())
    }

    #[cfg(feature = "live")]
    pub fn loading(&self) -> usize {
        self.loader.left
    }

    #[cfg(feature = "live")]
    pub fn assets_changed(&mut self, touched: &[&str]) {
        self.loader.renew(touched);
    }

    pub fn collect(&mut self) -> bool {
        #[cfg(feature = "live")]
        let mut changed = self.switch_light();
        #[cfg(not(feature = "live"))]
        let mut changed = false;
        while let Some((wanted, outcome)) = self.loader.take() {
            changed = true;
            let name = match &wanted {
                Wanted::Model(path)
                | Wanted::Rig(path)
                | Wanted::Sky(path)
                | Wanted::Scan(path)
                | Wanted::Film(path) => path.clone(),
                Wanted::Surfaces(used) => used.albedo.clone().unwrap_or_default(),
            };
            match outcome {
                Ok(Loaded::Model(model)) => {
                    let materials = model.materials.iter();
                    let used = materials.map(|source| Surfaces {
                        albedo: source.albedo.clone(),
                        normal: source.normal.clone(),
                        arm: source.arm.clone(),
                        cutout: source.cutout,
                    });
                    self.known.extend(used.filter(|used| !used.plain()));
                    self.solids.remove(&(Shape::Model, name.clone()));
                    let meshes = model.parts.iter().map(|part| &part.mesh);
                    let shape = Arc::new(physics::Solid::new(meshes));
                    self.shapes.push((name.clone(), shape));
                    self.models.insert(name, model);
                }
                Ok(Loaded::Rig(body)) => {
                    self.moves.push((name.clone(), body.moves()));
                    self.bodies.insert(name, body);
                    self.cast.forget();
                }
                Ok(Loaded::Sky(backdrop)) => {
                    self.skies.take(&name, Some(backdrop));
                    continue;
                }
                Ok(Loaded::Scan(splats)) => {
                    if let Err(error) = self.scans.take(&mut self.renderer, &name, Some(&splats)) {
                        self.problems.push(format!("{name}: {}", error.message));
                    }
                    continue;
                }
                Ok(Loaded::Film(reel)) => {
                    self.lengths.push((name.clone(), reel.seconds() as f32));
                    self.screens.take(&name, Some(reel));
                    continue;
                }
                Ok(Loaded::Surfaces) => {
                    if let Wanted::Surfaces(used) = wanted {
                        self.known.insert(used);
                    }
                }
                Err(error) => {
                    self.solids.remove(&(Shape::Model, name.clone()));
                    self.models.remove(&name);
                    self.skies.take(&name, None);
                    if matches!(wanted, Wanted::Film(_)) {
                        self.screens.take(&name, None);
                    }
                    let _ = self.scans.take(&mut self.renderer, &name, None);
                    if let Wanted::Surfaces(used) = &wanted {
                        self.known.remove(used);
                    }
                    if self.loader.failed(wanted) {
                        self.problems.push(format!("{name}: {}", error.message));
                    }
                }
            }
            self.stale = true;
        }
        changed
    }

    fn solid(&mut self, look: &Look) -> Arc<Solid> {
        let model = if look.shape == Shape::Model {
            look.model.as_str()
        } else {
            ""
        };
        if let Some(solid) = self.solids.get(&(look.shape, model.to_owned())) {
            return solid.clone();
        }
        let meshes = match self.models.get(model) {
            Some(model) => model.parts.iter().map(|part| part.mesh.clone()).collect(),
            None => vec![shapes::build(look.shape)],
        };
        let solid = Arc::new(Solid {
            #[cfg(feature = "live")]
            bounds: shapes::bounds(&meshes),
            meshes,
        });
        self.solids.insert((look.shape, model.to_owned()), solid.clone());
        solid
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
        self.finishes.remove(name);
    }

    fn edition_of(&self, look: &Look) -> u32 {
        if look.material.is_empty() {
            return 0;
        }
        self.finishes.get(&look.material).map_or(0, |known| known.0)
    }

    fn draw(&mut self, look: &Look, key: Key) -> Result<usize> {
        if let Some(drawn) = self.drawn.get_mut(&key) {
            drawn.users += 1;
            return Ok(drawn.mesh);
        }
        let model = (look.shape == Shape::Model && !look.model.is_empty()).then(|| look.model.clone());
        if let Some(name) = &model {
            self.loader.ask(Wanted::Model(name.clone()));
        }
        let named = self.finishes.get(&look.material).map(|known| known.1.clone());
        let finish = named.clone().unwrap_or_else(|| Finish::of(look));
        let used = finish.surfaces();
        let ready = self.known.contains(&used);
        if !used.plain() && !ready {
            self.loader.ask(Wanted::Surfaces(used));
        }
        let shape = self.solid(look);
        let model = model.and_then(|name| self.models.get(&name).cloned());
        let looks = match &model {
            Some(model) => worn(look, model, named.is_none(), &finish, ready),
            None => vec![finish.material(ready)],
        };
        let materials: Vec<_> = looks
            .iter()
            .map(|material| self.renderer.add_material(material))
            .collect::<Result<_>>()?;
        self.dress(&finish, &materials)?;
        let number = |part: usize| model.as_ref().map_or(0, |model| model.parts[part].material);
        let parts = shape.meshes.iter().enumerate();
        let mesh = SceneMesh {
            parts: parts
                .map(|(part, mesh)| (materials[number(part)], mesh.clone()))
                .collect(),
            flexible: false,
        };
        let mesh = self.renderer.add_mesh(&mesh)?;
        self.drawn.insert(
            key,
            Drawn {
                mesh,
                materials,
                #[cfg(feature = "live")]
                shape,
                users: 1,
            },
        );
        Ok(mesh)
    }

    fn drop_actor(&mut self, actor: &Actor) -> Result<()> {
        self.renderer.remove_instance(actor.instance)?;
        let Some(drawn) = self.drawn.get_mut(&actor.key) else {
            return Ok(());
        };
        drawn.users -= 1;
        if drawn.users == 0
            && let Some(drawn) = self.drawn.remove(&actor.key)
        {
            self.renderer.remove_mesh(drawn.mesh)?;
            for material in drawn.materials {
                self.renderer.remove_material(material)?;
            }
        }
        Ok(())
    }

    fn place(&mut self, entity: Entity, look: &Look, matrix: Affine3A) -> Result<()> {
        let edition = self.edition_of(look);
        let old = match self.actors.get_mut(&entity) {
            Some(actor) if actor.key.fits(look, edition) => {
                actor.seen = self.round;
                if actor.matrix != matrix {
                    actor.matrix = matrix;
                    self.renderer.guide(actor.instance, Some(matrix));
                }
                return Ok(());
            }
            _ => self.actors.remove(&entity),
        };
        let key = Key::of(look, edition);
        let mesh = self.draw(look, key.clone())?;
        if let Some(old) = old {
            self.drop_actor(&old)?;
        }
        let instance = self.renderer.add_instance(&Instance {
            mesh,
            transform: matrix,
            visibility: Visibility::Solid,
            motion: Motion::Guided,
        })?;
        self.renderer.guide(instance, Some(matrix));
        self.actors.insert(
            entity,
            Actor {
                key,
                instance,
                matrix,
                seen: self.round,
            },
        );
        Ok(())
    }

    pub fn sync(&mut self, world: &mut World, delta: f32) -> Result<()> {
        self.collect();
        self.recall_light(world);
        self.populate(world, delta)
    }

    fn populate(&mut self, world: &mut World, delta: f32) -> Result<()> {
        let places = places(world)?;
        self.update_lamps(world, &places)?;
        self.gather_actors(world, &places)?;
        self.stale |= self.cast.lacks();
        let effects = self.find_effects(world)?;
        self.stale |= self.effects.lacks();
        if self.stale {
            self.rebuild()?;
        }
        self.cast.play(&mut self.renderer);
        self.throw(world, &places, &effects, delta)?;
        #[cfg(feature = "live")]
        self.preview_shaders(world);
        self.round = self.round.wrapping_add(1);
        self.lay_grounds(world, &places)?;
        self.lay_scans(world, &places)?;
        self.lay_screens(world, &places)?;
        self.stretch(world, &places)?;
        let mut query = world.query::<(Entity, &Place, &Look), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, ..)| entity).collect();
        let acting = |entity: &Entity| self.cast.playing.iter().any(|playing| playing.entity == *entity);
        let entities: Vec<_> = entities.into_iter().filter(|entity| !acting(entity)).collect();
        for entity in entities {
            let matrix = matrix_of(world, &places, entity);
            if let Some(look) = world.get::<Look>(entity).filter(|look| !look.hidden) {
                self.place(entity, look, matrix)?;
            }
        }
        let round = self.round;
        let gone: Vec<_> = self
            .actors
            .iter()
            .filter(|(_, actor)| actor.seen != round)
            .map(|(entity, _)| *entity)
            .collect();
        for entity in gone {
            if let Some(actor) = self.actors.remove(&entity) {
                self.drop_actor(&actor)?;
            }
        }
        Ok(())
    }

    fn surroundings(&mut self, world: &World) -> (Environment, bool) {
        let fallback = Weather::default();
        let weather = world.resource::<Weather>().unwrap_or(&fallback);
        let now = [
            weather.hour,
            weather.clouds,
            weather.mist,
            weather.rain,
            weather.snow,
            weather.wind,
        ];
        let reset = std::mem::take(&mut self.fresh) || now != self.weather;
        self.weather = now;
        let environment = Environment {
            hour: weather.hour.rem_euclid(24.0),
            cloud_cover: weather.clouds.clamp(0.0, 1.0),
            rain: weather.rain.clamp(0.0, 1.0),
            wetness: weather.rain.clamp(0.0, 1.0),
            wind: weather.wind.max(0.0),
            wind_heading: [1.0, 0.0],
            mist: weather.mist.max(0.0),
            aurora: 0.0,
            snow: weather.snow.clamp(0.0, 1.0),
            snowfall: weather.snow.clamp(0.0, 1.0),
            ..Environment::default()
        };
        (environment, reset)
    }

    #[cfg(feature = "vr")]
    pub fn render_eyes(
        &mut self,
        world: &World,
        view: &thrust_gl::Eyes<'_>,
        layers: &[thrust_core::HostLayer; 2],
    ) -> Result<()> {
        self.paint_air(world, false)?;
        let (environment, reset) = self.surroundings(world);
        let view = thrust_gl::Eyes { reset, ..*view };
        self.renderer.render_eyes(&view, layers, &environment)
    }

    #[cfg(feature = "live")]
    pub fn painter(&mut self) -> &mut Painter {
        &mut self.renderer
    }

    pub fn render(&mut self, world: &World, eye: Eye, time: f32, delta: f32) -> Result<()> {
        #[cfg(feature = "live")]
        let plain = self.dresses.cover.is_some();
        #[cfg(not(feature = "live"))]
        let plain = false;
        self.paint_air(world, plain)?;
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
        let view = View {
            eye: eye.from,
            forward: eye.forward,
            vertical_fov: eye.angle,
            time,
            delta,
            reset,
            debug: 0,
        };
        #[cfg(feature = "live")]
        {
            self.studio.shot = Some((view, environment));
            self.echo = self.echo.saturating_sub(1);
        }
        self.renderer.render(&view, &environment)
    }

    pub fn resize(&mut self, size: [u32; 2]) -> Result<()> {
        self.renderer.resize(size)
    }

    #[cfg(feature = "live")]
    pub fn read(&self) -> Result<Vec<u8>> {
        self.renderer.read_picture()
    }

    #[cfg(feature = "rays")]
    pub fn show_overlay(&mut self, canvas: Option<&thrust_scene::Canvas>) -> Result<()> {
        self.renderer.show_overlay(canvas)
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

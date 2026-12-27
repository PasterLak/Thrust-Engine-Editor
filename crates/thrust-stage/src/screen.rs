use crate::eye::{Eye, camera, places};
use crate::flat::{self, Flat, Frame};
use crate::people::People;
use crate::picture::Show;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thrust_core::Result;
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::{Entity, World};
use thrust_platform::GlContext;
use thrust_play::shade::Flaw;
use thrust_play::{Space, Widget};

type Shapes = Vec<(String, Arc<crate::physics::Solid>)>;

pub struct Screen {
    #[cfg(feature = "live")]
    cover: String,
    context: GlContext,
    root: PathBuf,
    cache: PathBuf,
    solid: Option<Show>,
    flat: Flat,
    size: [u32; 2],
    is_flat: bool,
    frame: Frame,
    over: bool,
    stale: bool,
    learned: HashMap<String, serde_json::Value>,
    pub shapes: Shapes,
    pub moves: Vec<(String, crate::actors::Moves)>,
    pub lengths: Vec<(String, f32)>,
    pub problems: Vec<String>,
    pub flaws: Vec<(String, Vec<Flaw>)>,
}

pub fn is_flat(world: &World) -> bool {
    world.resource::<Space>().is_some_and(|space| space.flat)
}

impl Screen {
    pub fn new(
        context: GlContext,
        solid: Option<Show>,
        size: [u32; 2],
        root: &Path,
        cache: &Path,
    ) -> Result<Self> {
        Ok(Self {
            flat: Flat::new(context.clone(), root)?,
            context,
            root: root.to_owned(),
            cache: cache.to_owned(),
            solid,
            size,
            is_flat: false,
            frame: Frame::screen(size),
            over: false,
            stale: false,
            learned: HashMap::new(),
            shapes: Vec::new(),
            moves: Vec::new(),
            lengths: Vec::new(),
            problems: Vec::new(),
            flaws: Vec::new(),
            #[cfg(feature = "live")]
            cover: String::new(),
        })
    }

    fn solid(&mut self) -> Result<&mut Show> {
        #[cfg(feature = "live")]
        let light = self.renew();
        if self.solid.is_none() {
            let mut show = Show::new(self.context.clone(), self.size, &self.root, &self.cache)?;
            for (name, value) in &self.learned {
                show.learn(name, value);
            }
            #[cfg(feature = "live")]
            if let Some(scale) = light {
                show.note_size(self.size);
                show.trace_later(scale);
            }
            #[cfg(feature = "live")]
            show.cover(&self.cover);
            self.solid = Some(show);
        }
        let missing = || thrust_core::Error::new("stage.picture", "the renderer is missing");
        self.solid.as_mut().ok_or_else(missing)
    }

    pub fn camera(&self, world: &mut World) -> Result<Option<Eye>> {
        if is_flat(world) {
            flat::eye(world)
        } else {
            camera(world)
        }
    }

    pub fn look(&self, world: &World, eye: &Eye, game: bool) -> Frame {
        if is_flat(world) {
            Frame::of(eye, self.size, game)
        } else {
            Frame::screen(self.size)
        }
    }

    pub fn widget(&self, point: Vec2, fits: impl Fn(Entity) -> bool) -> Option<Entity> {
        let found = self.flat.pick(point.extend(1.0), Vec3::NEG_Z, fits);
        found.map(|(entity, _)| entity)
    }

    pub fn spots(&self, point: Vec2) -> impl Iterator<Item = Widget> + '_ {
        self.flat.spots(point)
    }

    #[cfg_attr(not(feature = "live"), allow(dead_code))]
    pub fn collect(&mut self) -> bool {
        self.gather() | std::mem::take(&mut self.stale)
    }

    fn gather(&mut self) -> bool {
        let mut changed = self.flat.collect();
        if let Some(solid) = &mut self.solid {
            changed |= solid.collect();
            self.shapes.append(&mut solid.shapes);
            self.moves.append(&mut solid.moves);
            self.lengths.append(&mut solid.lengths);
            self.problems.append(&mut solid.problems);
            self.flaws.append(&mut solid.dresses.news);
        }
        self.problems.append(&mut self.flat.problems);
        changed
    }

    #[cfg(feature = "live")]
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn resize(&mut self, size: [u32; 2]) -> Result<()> {
        self.size = size;
        match &mut self.solid {
            Some(solid) => {
                #[cfg(feature = "live")]
                solid.note_size(size);
                solid.resize(size)
            }
            None => Ok(()),
        }
    }

    pub fn draw(
        &mut self,
        world: &mut World,
        people: &People,
        eye: Eye,
        [game, playing]: [bool; 2],
        time: f32,
        delta: f32,
    ) -> Result<()> {
        let (size, known) = (self.size, places(world)?);
        self.is_flat = is_flat(world);
        self.frame = self.look(world, &eye, game);
        let shown = self.is_flat || game || playing;
        let any = self.flat.sync(world, &known, &self.frame, size)?;
        self.over = !self.is_flat && shown && any;
        if self.is_flat {
            let back = world.resource::<Space>().map_or(Vec3::ZERO, |space| space.back);
            self.flat.draw(&self.frame, size, Some(back))?;
        } else {
            let show = self.solid()?;
            show.sync(world, people, delta)?;
            let unsettled = show.follow(&eye, shown);
            show.render(world, eye, time, delta)?;
            self.stale |= unsettled;
            if self.over {
                self.flat.draw(&self.frame, size, None)?;
            }
        }
        self.stale |= self.gather();
        Ok(())
    }

    #[cfg(feature = "vr")]
    pub fn draw_eyes(
        &mut self,
        world: &mut World,
        people: &People,
        view: &thrust_gl::Eyes<'_>,
        layers: &[thrust_core::HostLayer; 2],
    ) -> Result<()> {
        let show = self.solid()?;
        show.sync(world, people, view.delta)?;
        show.render_eyes(world, view, layers)?;
        self.gather();
        Ok(())
    }

    pub fn present(&mut self) -> Result<()> {
        match &mut self.solid {
            Some(solid) if !self.is_flat => solid.present(),
            _ => self.flat.present(self.size),
        }
    }
}

#[cfg(feature = "live")]
mod live {
    use super::Screen;
    use crate::eye::Eye;
    use crate::people::People;
    use crate::picture::Outline;
    use crate::picture::studio::Order;
    use serde_json::Value;
    use std::collections::{HashMap, HashSet};
    use thrust_core::math::Vec3;
    use thrust_core::{Error, Result};
    use thrust_ecs::{Entity, World};
    use thrust_play::Level;

    fn scene_of(world: &World) -> String {
        world
            .resource::<Level>()
            .map(|level| level.name.clone())
            .unwrap_or_default()
    }

    impl Screen {
        pub fn assets_changed(&mut self, touched: &[&str]) {
            self.flat.assets_changed(touched);
            if let Some(solid) = &mut self.solid {
                solid.assets_changed(touched);
            }
        }

        pub fn set_ways(&mut self, value: &serde_json::Value) -> Result<()> {
            self.flat.set_ways(value)
        }

        pub fn shaders_changed(&mut self) {
            if let Some(solid) = &mut self.solid {
                solid.shaders_changed();
            }
        }

        pub fn show_buffer(&mut self, kind: &str) {
            kind.clone_into(&mut self.cover);
            if let Some(solid) = &mut self.solid {
                solid.cover(kind);
            }
        }

        pub(super) fn renew(&mut self) -> Option<f32> {
            let old = |solid: &&crate::picture::Show| solid.worn_out && !solid.studio.is_busy();
            let solid = self.solid.as_ref().filter(old)?;
            let light = solid.tracing();
            self.solid = None;
            light
        }

        pub fn attend(&mut self, near: Option<Entity>) {
            self.flat.near = near;
            if let Some(solid) = &mut self.solid {
                solid.near = near;
            }
        }

        pub fn previews(&self) -> bool {
            !self.is_flat && self.solid.as_ref().is_some_and(|solid| solid.previews)
        }

        pub fn loading(&self) -> usize {
            self.solid.as_ref().map_or(0, |solid| solid.loading())
        }

        pub fn light_news(&mut self) -> Option<&'static str> {
            self.solid.as_mut()?.light.news.take()
        }

        pub fn bake(
            &mut self,
            world: &mut World,
            places: &HashMap<u32, Entity>,
            still: &HashSet<Entity>,
        ) -> Result<()> {
            let name = scene_of(world);
            match &mut self.solid {
                Some(solid) if !self.is_flat => solid.bake(world, places, still, &name),
                _ => Err(Error::new("light.flat", "only scenes in 3D can be baked")),
            }
        }

        pub fn unbake(&mut self, world: &World) {
            if let Some(solid) = &mut self.solid {
                solid.unbake(&scene_of(world));
            }
        }

        pub fn baked_news(&mut self) -> Vec<Value> {
            let news = self
                .solid
                .as_mut()
                .map(|solid| std::mem::take(&mut solid.oven.news));
            news.unwrap_or_default()
        }

        pub fn stand_in_layers(&mut self) -> Result<[thrust_core::HostLayer; 2]> {
            self.solid()?.painter().plain()?.stand_in_layers()
        }

        pub fn save_eyes(
            &mut self,
            layers: &[thrust_core::HostLayer; 2],
            file: &std::path::Path,
        ) -> Result<()> {
            let painter = self.solid()?.painter().plain()?;
            let [left, right] = [painter.read_layer(layers[0])?, painter.read_layer(layers[1])?];
            let [wide, high] = layers[0].size;
            let line = wide as usize * 4;
            let rows = left.chunks(line).zip(right.chunks(line));
            let both: Vec<u8> = rows.flat_map(|(left, right)| [left, right].concat()).collect();
            thrust_asset::save_png(file, [wide * 2, high], &both)
        }

        pub fn shoot(
            &mut self,
            order: Order,
            who: (&mut World, &People),
            eye: Eye,
            times: [f32; 2],
        ) -> Result<()> {
            match &mut self.solid {
                Some(solid) if !self.is_flat => solid.shoot(order, who, eye, times),
                _ => Err(Error::new("still.flat", "only scenes in 3D can be rendered")),
            }
        }

        pub fn finish_still(&self) {
            if let Some(solid) = &self.solid {
                solid.studio.finish();
            }
        }

        pub fn still_news(&mut self) -> Vec<Value> {
            let news = self.solid.as_mut().map(|solid| solid.studio.news());
            news.unwrap_or_default()
        }

        pub fn unsettle(&mut self) {
            if let Some(solid) = &mut self.solid {
                solid.unsettle();
            }
        }

        pub fn is_settling(&self) -> bool {
            !self.is_flat && self.solid.as_ref().is_some_and(|solid| solid.is_settling())
        }

        pub fn learn(&mut self, name: &str, value: &Value) {
            self.learned.insert(name.to_owned(), value.clone());
            if let Some(solid) = &mut self.solid {
                solid.learn(name, value);
            }
        }

        pub fn unlearn(&mut self, name: &str) {
            self.learned.remove(name);
            if let Some(solid) = &mut self.solid {
                solid.unlearn(name);
            }
        }

        pub fn read(&self) -> Result<Vec<u8>> {
            let Some(solid) = self.solid.as_ref().filter(|_| !self.is_flat) else {
                return self.flat.read(self.size);
            };
            let mut below = solid.read()?;
            if self.over {
                let above = self.flat.read(self.size)?;
                for (below, above) in below
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(above.as_chunks::<4>().0)
                {
                    if above[3] > 0 {
                        let rest = 255 - u32::from(above[3]);
                        for (below, above) in below[..3].iter_mut().zip(above) {
                            *below = (u32::from(*above) + u32::from(*below) * rest / 255).min(255) as u8;
                        }
                    }
                }
            }
            Ok(below)
        }

        pub fn stats(&self) -> (f64, [usize; 2]) {
            match &self.solid {
                Some(solid) if !self.is_flat => {
                    let stats = solid.stats();
                    (
                        f64::from(stats.gpu_milliseconds.unwrap_or_default()),
                        [stats.triangles as usize, stats.draws as usize],
                    )
                }
                _ => {
                    let [items, quads] = self.flat.counts();
                    (0.0, [quads * 2, items])
                }
            }
        }

        pub fn pick(&self, from: Vec3, way: Vec3, fits: impl Fn(Entity) -> bool) -> Option<(Entity, Vec3)> {
            match &self.solid {
                Some(solid) if !self.is_flat => solid.pick(from, way, fits),
                _ => self.flat.pick(from, way, fits),
            }
        }

        pub fn outline(&self, entity: Entity) -> Option<Outline> {
            match &self.solid {
                Some(solid) if !self.is_flat => solid.outline(entity),
                _ => self.flat.outline(entity),
            }
        }
    }
}

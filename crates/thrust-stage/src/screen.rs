use crate::boards::Boards;
use crate::eye::{Eye, camera, places};
use crate::flat::{self, Flat, Frame};
#[cfg(feature = "rays")]
use crate::loader::Loader;
use crate::picture::Show;
#[cfg(feature = "rays")]
use crate::picture::rays::Rays;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thrust_core::Result;
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::{Entity, World};
use thrust_platform::GlContext;
use thrust_play::shade::Flaw;
use thrust_play::{Photo, Space, Widget};

type Shapes = Vec<(String, Arc<crate::physics::Solid>)>;

pub struct Screen {
    #[cfg(feature = "live")]
    cover: String,
    context: Option<GlContext>,
    root: PathBuf,
    cache: PathBuf,
    solid: Option<Show>,
    patient: bool,
    flat: Flat,
    pub boards: Boards,
    size: [u32; 2],
    is_flat: bool,
    frame: Frame,
    over: bool,
    stale: bool,
    #[cfg(feature = "live")]
    pub ahead: bool,
    #[cfg(feature = "live")]
    views: std::collections::VecDeque<thrust_wire::View>,
    learned: HashMap<String, serde_json::Value>,
    pub album: PathBuf,
    pub films: bool,
    pub snapped: Option<Result<Vec<u8>>>,
    pub trouble: String,
    pub drawn: bool,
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
        Self::build(Some(context), solid, size, root, cache)
    }

    fn build(
        context: Option<GlContext>,
        solid: Option<Show>,
        size: [u32; 2],
        root: &Path,
        cache: &Path,
    ) -> Result<Self> {
        Ok(Self {
            flat: Flat::new(context.clone(), root)?,
            boards: Boards::new(),
            context,
            album: root.join(".cache").join("photos"),
            films: false,
            snapped: None,
            trouble: String::new(),
            drawn: false,
            root: root.to_owned(),
            cache: cache.to_owned(),
            solid,
            patient: false,
            size,
            is_flat: false,
            frame: Frame::screen(size),
            over: false,
            stale: false,
            #[cfg(feature = "live")]
            ahead: false,
            #[cfg(feature = "live")]
            views: std::collections::VecDeque::new(),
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

    #[cfg(feature = "rays")]
    pub fn traced(
        (mut rays, loader): (Rays, Loader),
        size: [u32; 2],
        root: &Path,
        cache: &Path,
    ) -> Result<Self> {
        rays.load_font(root)?;
        let solid = Show::traced(rays, root, loader)?;
        Self::build(None, Some(solid), size, root, cache)
    }

    #[cfg(all(feature = "vr", feature = "rays"))]
    pub fn rays(&mut self) -> Option<&mut Rays> {
        self.solid.as_mut().and_then(Show::rays)
    }

    #[cfg(feature = "rays")]
    fn lay_over(&mut self, back: Option<Vec3>) -> Result<bool> {
        if !self.is_apart() {
            return Ok(false);
        }
        let Some(rays) = self.solid.as_mut().and_then(Show::rays) else {
            return Ok(false);
        };
        let strokes = if self.is_flat || self.over {
            self.flat.strokes(&self.frame, self.size, back)
        } else {
            Vec::new()
        };
        rays.lay(strokes, &self.flat.pixels())?;
        Ok(true)
    }

    #[cfg(not(feature = "rays"))]
    fn lay_over(&mut self, _back: Option<Vec3>) -> Result<bool> {
        Ok(false)
    }

    fn is_apart(&self) -> bool {
        self.context.is_none()
    }

    fn context(&self) -> Result<GlContext> {
        let missing = || thrust_core::Error::new("stage.picture", "OpenGL is not open");
        self.context.clone().ok_or_else(missing)
    }

    #[cfg(not(feature = "live"))]
    fn goes_ahead(&self) -> bool {
        false
    }

    fn solid(&mut self) -> Result<&mut Show> {
        #[cfg(feature = "live")]
        let light = self.renew();
        if self.solid.is_none() {
            let mut show = Show::new(self.context()?, self.size, &self.root, &self.cache)?;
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
            show.load_first(self.patient);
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

    pub fn flat(&self) -> &Flat {
        &self.flat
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

    pub fn store(&mut self) -> Result<Arc<thrust_asset::AssetStore>> {
        self.solid().map(|show| show.store())
    }

    pub fn fetch(&mut self, models: &[String]) -> bool {
        self.solid.as_mut().is_none_or(|solid| solid.fetch(models))
    }

    fn gather(&mut self) -> bool {
        let mut changed = self.flat.collect() | self.boards.collect(&mut self.problems);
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

    pub fn picture_size(&self) -> [u32; 2] {
        self.size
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
        eye: Eye,
        [game, playing]: [bool; 2],
        time: f32,
        [passed, delta]: [f32; 2],
    ) -> Result<()> {
        let (size, known) = (self.size, places(world)?);
        self.is_flat = is_flat(world);
        self.frame = self.look(world, &eye, game);
        #[cfg(feature = "live")]
        if self.is_flat && !game {
            self.frame = self.frame.behind(flat::eye(world)?, size);
        }
        let shown = self.is_flat || game || playing;
        if !self.is_flat {
            self.lay_boards(world, &known, (eye.from, !playing))?;
        }
        let any = self.flat.sync(world, &known, &self.frame, size)?;
        self.over = !self.is_flat && shown && any;
        if self.is_flat {
            let back = world.resource::<Space>().map_or(Vec3::ZERO, |space| space.back);
            if !self.lay_over(Some(back))? {
                self.flat.draw(&self.frame, size, Some(back))?;
            }
        } else {
            let size = self.size;
            let frozen = world.resource::<Photo>().is_some_and(|photo| photo.frozen);
            let trouble = std::mem::take(&mut self.trouble);
            let show = self.solid()?;
            if !trouble.is_empty() {
                show.trouble = trouble;
            }
            show.sync(world, if frozen { 0.0 } else { passed })?;
            #[cfg(feature = "live")]
            show.replay_effects(world, eye, time)?;
            let unsettled = show.follow(&eye, shown);
            show.hold(world, &eye, delta);
            show.render(world, eye, time, if frozen { delta } else { passed })?;
            if let Some(solid) = &mut self.solid {
                solid.expose(world, size, &self.album)?;
                if std::mem::take(&mut self.films) {
                    self.snapped = Some(solid.snapshot());
                }
            }
            self.stale |= unsettled;
            if !self.lay_over(None)? && self.over && !self.goes_ahead() {
                self.flat.draw(&self.frame, size, None)?;
            }
        }
        self.stale |= self.gather();
        self.drawn = true;
        Ok(())
    }

    fn lay_boards(
        &mut self,
        world: &mut World,
        known: &crate::eye::Known,
        wanted: (Vec3, bool),
    ) -> Result<()> {
        let mut boards = std::mem::replace(&mut self.boards, Boards::new());
        let root = self.root.clone();
        let laid = self
            .solid()
            .and_then(|show| boards.sync(world, known, (show, &root), wanted));
        self.boards = boards;
        self.flat.without = laid?;
        Ok(())
    }

    #[cfg(feature = "live")]
    pub fn rewound(&mut self) {
        if let Some(solid) = &mut self.solid {
            solid.rewound();
        }
    }

    pub fn load_first(&mut self, wanted: bool) {
        self.patient = wanted;
        if let Some(solid) = &mut self.solid {
            solid.load_first(wanted);
        }
    }

    pub fn is_restless(&self) -> bool {
        self.solid.as_ref().is_some_and(Show::is_restless)
    }

    pub fn is_loading(&self) -> bool {
        self.solid.as_ref().is_some_and(Show::is_loading)
    }

    #[cfg(feature = "vr")]
    pub fn draw_eyes(
        &mut self,
        world: &mut World,
        view: &thrust_gl::Eyes<'_>,
        layers: &crate::picture::eyes::Layers,
    ) -> Result<()> {
        let known = places(world)?;
        let eye = view.eyes.first().map_or(Vec3::ZERO, |eye| eye.pose.position);
        self.lay_boards(world, &known, (eye, false))?;
        let show = self.solid()?;
        show.sync(world, view.delta)?;
        show.render_eyes(world, view, layers)?;
        self.gather();
        Ok(())
    }

    #[cfg(all(feature = "vr", feature = "rays"))]
    pub fn keep_rate(&mut self, period: f32) {
        if let Some(rays) = self.solid.as_mut().and_then(Show::rays) {
            rays.keep_rate(period);
        }
    }

    pub fn waited(&self) -> Option<f32> {
        self.solid.as_ref()?.waited()
    }

    pub fn effort(&self) -> (f32, [u32; 2]) {
        let effort = self.solid.as_ref().map(Show::effort);
        let (card, inner, scale) = effort.unwrap_or((0.0, None, 1.0));
        let whole = || self.size.map(|side| (side as f32 * scale).round() as u32);
        (card, inner.unwrap_or_else(whole))
    }

    pub fn veil(&mut self, canvas: &thrust_scene::Canvas) -> Result<()> {
        self.flat.veil(canvas, self.size)?;
        self.flat.present(self.size)
    }

    pub fn about(&self) -> String {
        self.solid.as_ref().map_or(String::from("flat"), Show::about)
    }

    pub fn present(&mut self) -> Result<()> {
        let apart = self.is_apart();
        match &mut self.solid {
            Some(solid) if !self.is_flat || apart => solid.present(),
            _ => self.flat.present(self.size),
        }
    }
}

#[cfg(feature = "live")]
mod live {
    use super::Screen;
    use crate::eye::Eye;
    use crate::picture::Outline;
    use crate::picture::eyes::Layers;
    use crate::picture::studio::Order;
    use serde_json::Value;
    use std::collections::HashSet;
    use thrust_core::math::Vec3;
    use thrust_core::{Error, Result};
    use thrust_ecs::{Entity, World};
    use thrust_play::Level;
    use thrust_wire::{Picture, View};

    fn scene_of(world: &World) -> String {
        world
            .resource::<Level>()
            .map(|level| level.name.clone())
            .unwrap_or_default()
    }

    impl Screen {
        pub(super) fn goes_ahead(&self) -> bool {
            let plain = crate::picture::Show::is_plain;
            self.ahead && (self.is_flat || self.solid.as_ref().is_some_and(plain))
        }

        pub fn is_sending(&self) -> bool {
            !self.views.is_empty()
        }

        pub fn send(&mut self, view: View) -> Result<Vec<Picture>> {
            if !self.goes_ahead() {
                let mut sent = self.arrived(true)?;
                let rgba = self.read()?;
                sent.push(Picture {
                    size: self.size,
                    view,
                    rgba,
                });
                return Ok(sent);
            }
            if !self.is_flat {
                self.carry()?;
                if self.over {
                    self.flat.draw(&self.frame, self.size, None)?;
                }
            }
            self.flat.post_box()?.post(self.size)?;
            self.views.push_back(view);
            self.arrived(false)
        }

        fn carry(&mut self) -> Result<()> {
            let missing = || Error::new("stage.picture", "the picture is not drawn");
            let solid = self.solid.as_mut().ok_or_else(missing)?;
            let letters = self.flat.post_box()?;
            let drawn = letters.source().ok_or_else(missing)?;
            let well = match solid.wells.get(&drawn) {
                Some(well) => *well,
                None => {
                    solid.read()?;
                    let well = letters.source().ok_or_else(missing)?;
                    solid.wells.insert(drawn, well);
                    well
                }
            };
            letters.carry(well, self.size)
        }

        pub fn reuse(&mut self, page: Vec<u8>) -> Result<()> {
            self.flat.post_box()?.page = page;
            Ok(())
        }

        pub fn arrived(&mut self, waits: bool) -> Result<Vec<Picture>> {
            let mut sent = Vec::new();
            while let Some(view) = self.views.front().copied() {
                let Some((size, rgba)) = self.flat.post_box()?.arrived(waits)? else {
                    break;
                };
                self.views.pop_front();
                sent.push(Picture { size, view, rgba });
            }
            Ok(sent)
        }

        pub fn assets_changed(&mut self, touched: &[&str]) {
            self.flat.assets_changed(touched);
            self.boards.assets_changed(touched);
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
            let context = self.context();
            let Some(solid) = &mut self.solid else { return };
            let ready = if kind.is_empty() {
                Ok(())
            } else {
                context.and_then(|context| solid.park_rays(context, self.size))
            };
            solid.cover(kind);
            let woken = ready.and_then(|()| {
                if kind.is_empty() {
                    solid.wake_rays(self.size)
                } else {
                    Ok(())
                }
            });
            if let Err(error) = woken {
                solid.problems.push(error.message);
            }
        }

        pub fn warm_buffers(&mut self) {
            if let Some(solid) = self.solid.as_mut().filter(|_| !self.is_flat) {
                solid.warm_cover();
            }
        }

        pub(super) fn renew(&mut self) -> Option<crate::settings::Fineness> {
            let old = |solid: &&crate::picture::Show| solid.worn_out && !solid.studio.is_busy();
            let solid = self.solid.as_ref().filter(old)?;
            let light = solid.tracing();
            self.solid = None;
            light
        }

        pub fn attend(&mut self, near: Option<Entity>) {
            self.flat.near = near;
            self.boards.attend(near);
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

        pub fn light_news(&mut self) -> Option<(&'static str, String)> {
            let light = &mut self.solid.as_mut()?.light;
            Some((light.news.take()?, std::mem::take(&mut light.trouble)))
        }

        pub fn order_light(
            &mut self,
            world: &mut World,
            places: &crate::eye::Known,
            still: &HashSet<Entity>,
        ) -> Result<crate::picture::oven::Order> {
            match &mut self.solid {
                Some(solid) if !self.is_flat => solid.order_light(world, places, still),
                _ => Err(Error::new("light.flat", "only scenes in 3D can be baked")),
            }
        }

        pub fn rebaked(&mut self) {
            if let Some(solid) = &mut self.solid {
                solid.rebaked();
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

        pub fn stand_in_layers(&mut self) -> Result<Layers> {
            let show = self.solid()?;
            if show.rays().is_some() {
                return Ok(Layers::Kept);
            }
            show.painter().plain()?.stand_in_layers().map(Layers::Plain)
        }

        pub fn save_eyes(&mut self, layers: &Layers, file: &std::path::Path) -> Result<()> {
            let [wide, high] = self.size;
            let show = self.solid()?;
            let [left, right] = match (layers, show.rays()) {
                (_, Some(rays)) => rays.read_eyes()?,
                (Layers::Plain(layers), None) => {
                    let painter = show.painter().plain()?;
                    [painter.read_layer(layers[0])?, painter.read_layer(layers[1])?]
                }
                _ => return Err(Error::new("xr.light", "these layers are for traced light")),
            };
            let line = wide as usize * 4;
            let rows = left.chunks(line).zip(right.chunks(line));
            let both: Vec<u8> = rows.flat_map(|(left, right)| [left, right].concat()).collect();
            thrust_asset::save_png(file, [wide * 2, high], &both)
        }

        pub fn shoot(&mut self, order: Order, world: &mut World, eye: Eye, times: [f32; 2]) -> Result<()> {
            match &mut self.solid {
                Some(solid) if !self.is_flat => solid.shoot(order, world, eye, times),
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

        pub fn read(&mut self) -> Result<Vec<u8>> {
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

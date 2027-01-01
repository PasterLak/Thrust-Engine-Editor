#[cfg(feature = "live")]
use super::draft::Draft;
use super::pen::Pen;
use super::tuning::Tuned;
use crate::needs::{self, fitting};
use crate::settings::Fineness;
use std::borrow::Cow;
use std::sync::Arc;
use thrust_asset::{AssetStore, Backdrop, Vertex};
use thrust_core::math::Affine3A;
use thrust_core::{Error, Result, ScaleController, ScaleLimits};
#[cfg(feature = "live")]
use thrust_gl::FrameStats;
use thrust_gl::{
    Actor, Burst, Effects, Environment, Instance, Lamp, Material, MaterialFlags, OwnAir, ParticleKind,
    SceneDesc, SceneMesh, SurfaceShader, View,
};
use thrust_gpu::{BufferId, BufferKind, Gpu, GpuConfig};
use thrust_platform::Window;
use thrust_render::{Renderer, RendererConfig, Settings, Upscaler};
#[cfg(feature = "live")]
use thrust_render::{Still, StillDesc, StillProgress};
use thrust_scene::{Board, Canvas, Interior};
use thrust_scene::{InstanceId, LampId, MaterialId, MeshId};

const SETTLED: u32 = 48;
const LOWEST: f32 = 0.5;
const STEP: f32 = 0.1;
const PLACE: usize = u32::MAX as usize;

pub struct Rays {
    pub(super) renderer: Renderer,
    pub(super) gpu: Gpu,
    pub(super) pen: Pen,
    looks: Vec<SurfaceShader>,
    flags: MaterialFlags,
    back: Option<BufferId>,
    window: Option<Window>,
    shot: Option<(View, Environment)>,
    pub(super) size: [u32; 2],
    left: u32,
    gathers: bool,
    #[cfg(feature = "vr")]
    pub(super) period: Option<f32>,
    #[cfg(feature = "vr")]
    pub(super) eye_pace: Option<super::eyes::EyePace>,
    #[cfg(all(feature = "vr", feature = "live"))]
    pub(super) kept: Option<[BufferId; 2]>,
    pace: Option<ScaleController>,
    pub(super) tuned: Tuned,
}

fn pace(Fineness { scale, budget }: Fineness) -> Option<ScaleController> {
    (budget > 0.0).then(|| {
        ScaleController::new(ScaleLimits {
            lowest: scale * LOWEST,
            highest: scale,
            first: scale,
            step: scale * STEP,
            budget,
        })
    })
}

pub(super) fn bytes([width, height]: [u32; 2]) -> u64 {
    u64::from(width) * u64::from(height) * 4
}

impl Rays {
    pub fn new(
        size: [u32; 2],
        scale: Fineness,
        store: &Arc<AssetStore>,
        looks: Vec<SurfaceShader>,
        flags: MaterialFlags,
    ) -> Result<Self> {
        let gpu = Gpu::new(GpuConfig { validation: false }, None::<&Window>)?;
        let mut rays = Self::build(gpu, size, scale, store, looks, flags)?;
        rays.back = Some(rays.gpu.create_buffer(bytes(size), BufferKind::Readback)?);
        Ok(rays)
    }

    pub fn on_window(
        gpu: Gpu,
        window: Window,
        scale: Fineness,
        store: &Arc<AssetStore>,
        looks: Vec<SurfaceShader>,
        flags: MaterialFlags,
    ) -> Result<Self> {
        let size = window.size().map(|side| side.max(64));
        let mut rays = Self::build(gpu, size, scale, store, looks, flags)?;
        rays.window = Some(window);
        Ok(rays)
    }

    pub fn upscale(&mut self, upscaler: Upscaler) -> Result<()> {
        let own = self.renderer.settings();
        let wanted = Settings { upscaler, ..own };
        let done = self.renderer.apply(&mut self.gpu, wanted);
        if done.is_err() {
            self.renderer.apply(&mut self.gpu, own)?;
        }
        if done.is_ok() {
            self.tuned.upscaler = upscaler;
        }
        done
    }

    pub(super) fn settings(&self) -> Settings {
        self.renderer.settings()
    }

    pub(super) fn keep_to(&mut self, fine: Fineness) {
        self.pace = pace(fine);
    }

    pub(super) fn apply(&mut self, wanted: Settings) -> Result<()> {
        let own = self.renderer.settings();
        let done = self.renderer.apply(&mut self.gpu, wanted);
        if done.is_err() {
            let safe = Settings {
                upscaler: own.upscaler,
                ray_reconstruction: own.ray_reconstruction,
                neural: own.neural,
                paper_white: own.paper_white,
                generate_frames: own.generate_frames,
                ..wanted
            };
            self.renderer.apply(&mut self.gpu, safe)?;
        }
        done
    }

    pub(super) fn build(
        mut gpu: Gpu,
        size: [u32; 2],
        scale: Fineness,
        store: &Arc<AssetStore>,
        looks: Vec<SurfaceShader>,
        flags: MaterialFlags,
    ) -> Result<Self> {
        if !gpu.caps().rays {
            return Err(Error::new("stage.rays", "this graphics card cannot trace rays"));
        }
        let config = RendererConfig {
            output: size,
            target_milliseconds: 100.0,
            fixed_scale: Some(scale.scale),
        };
        let renderer = if needs::is_indoors(flags) {
            Renderer::for_interior(&mut gpu, &config, store, Interior::default())?
        } else {
            Renderer::with_surfaces(&mut gpu, &config, store, flags, &looks)?
        };
        gpu.finish_pipelines()?;
        let tuned = Tuned::new(scale, &mut gpu);
        Ok(Self {
            tuned,
            back: None,
            window: None,
            shot: None,
            renderer,
            gpu,
            pen: Pen::default(),
            looks,
            flags,
            size,
            left: SETTLED,
            gathers: false,
            #[cfg(feature = "vr")]
            period: None,
            #[cfg(feature = "vr")]
            eye_pace: None,
            #[cfg(all(feature = "vr", feature = "live"))]
            kept: None,
            pace: pace(scale),
        })
    }

    pub fn fit(&self, desc: &mut SceneDesc) {
        desc.later_flags = Some(self.flags);
        for material in &mut desc.materials {
            if let Cow::Owned(plain) = fitting(material, self.flags) {
                *material = plain;
            }
        }
    }

    pub fn load_scene(&mut self, desc: &SceneDesc, store: &Arc<AssetStore>) -> Result<()> {
        self.renderer.load_scene(&mut self.gpu, desc, store).map(|_| ())
    }

    pub fn add_surface_shader(&mut self, shader: &SurfaceShader) -> Result<usize> {
        let known = self.looks.iter().position(|look| look == shader);
        known.ok_or_else(|| Error::new("stage.rays", "this surface shader is not known"))
    }

    pub fn dress(&mut self, material: MaterialId, shader: Option<usize>, values: [f32; 8]) -> Result<()> {
        self.renderer
            .dress(MaterialId(material.0 & PLACE), shader, values)
    }

    pub fn add_material(&mut self, material: &Material) -> Result<MaterialId> {
        self.renderer.add_material(&fitting(material, self.flags))
    }

    pub fn remove_material(&mut self, material: MaterialId) -> Result<()> {
        self.renderer
            .dress(MaterialId(material.0 & PLACE), None, [0.0; 8])?;
        self.renderer.remove_material(material)
    }

    pub fn add_mesh(&mut self, mesh: &SceneMesh) -> Result<MeshId> {
        self.renderer.add_mesh(&mut self.gpu, mesh)
    }

    pub fn remove_mesh(&mut self, mesh: MeshId) -> Result<()> {
        self.renderer.remove_mesh(&mut self.gpu, mesh)
    }

    pub fn add_instance(&mut self, instance: &Instance) -> Result<InstanceId> {
        self.renderer.add_instance(instance)
    }

    pub fn remove_instance(&mut self, instance: InstanceId) -> Result<()> {
        self.renderer.remove_instance(instance)
    }

    pub fn guide(&mut self, instance: InstanceId, place: Option<Affine3A>) {
        self.renderer.guide(instance, place);
    }

    pub fn actor(&mut self, instance: InstanceId) -> Option<Actor<'_>> {
        let actor = self.renderer.actor(instance)?;
        Some(Actor {
            bones: actor.bones,
            morphs: actor.morphs,
        })
    }

    pub fn set_lamp(&mut self, lamp: LampId, look: &Lamp) -> Result<()> {
        self.renderer.set_lamp(lamp, look)
    }

    pub fn set_particle_kind(&mut self, slot: usize, kind: &ParticleKind) -> Result<()> {
        self.renderer.set_particle_kind(slot, kind)
    }

    pub fn set_volumes(&mut self, volumes: &[thrust_render::VolumeEmitter]) {
        self.renderer.set_volumes(volumes);
    }

    pub fn mark(&mut self, traces: &super::marks::Traces) {
        self.renderer.stand(traces.feet);
        for print in &traces.prints {
            self.renderer.tread(*print);
        }
        for splash in &traces.splashes {
            self.renderer.splash(*splash);
        }
        self.renderer.press(traces.pressers.iter().copied());
        self.renderer.stir_water(traces.stirrers.iter().copied());
    }

    pub fn burst(&mut self, burst: &Burst) -> Result<()> {
        self.renderer.burst(burst)
    }

    pub fn set_backdrop(&mut self, backdrop: Option<&Backdrop>) -> Result<()> {
        self.unsettle();
        self.renderer.set_backdrop(&mut self.gpu, backdrop)
    }

    pub fn paint_board(&mut self, index: usize, canvas: &Canvas) -> Result<()> {
        self.renderer.paint_board(&mut self.gpu, index, canvas)
    }

    pub fn place_board(&mut self, index: usize, board: Option<Board>) -> Result<()> {
        self.renderer.place_board(index, board)
    }

    pub fn roll(&mut self, radians: f32) {
        self.renderer.roll(radians);
    }

    pub fn set_own_air(&mut self, air: Option<OwnAir>) {
        self.renderer.set_own_air(air);
    }

    #[cfg(feature = "vr")]
    pub(super) fn indoors(&self) -> bool {
        needs::is_indoors(self.flags)
    }

    pub fn set_indoors(&mut self, interior: Interior) {
        self.renderer.set_interior(interior);
    }

    pub fn turn_backdrop(&mut self, turn: f32, light: f32) {
        self.renderer.turn_backdrop(turn, light);
    }

    pub fn set_effects(&mut self, effects: Effects) -> Result<()> {
        let own = self.renderer.settings();
        let wanted = Settings {
            brightness: effects.exposure,
            motion_blur: effects.motion_blur,
            ..own
        };
        if wanted.brightness == own.brightness && wanted.motion_blur == own.motion_blur {
            return Ok(());
        }
        self.unsettle();
        self.renderer.apply(&mut self.gpu, wanted)
    }

    pub(super) fn keep_pace(&mut self) -> Result<()> {
        let time = self.renderer.stats().gpu_milliseconds;
        let Some(pace) = self.pace.as_mut().filter(|_| time > 0.0) else {
            return Ok(());
        };
        if !pace.record(time) {
            return Ok(());
        }
        let wanted = Settings {
            scale: Some(pace.scale()),
            ..self.renderer.settings()
        };
        self.renderer.apply(&mut self.gpu, wanted)
    }

    pub fn render(&mut self, view: &View, environment: &Environment) -> Result<()> {
        if !self.gathers && (self.window.is_some() || self.left == SETTLED) {
            self.keep_pace()?;
        }
        self.left = self.left.saturating_sub(1);
        self.shot = Some((*view, *environment));
        let Some(back) = self.back else { return Ok(()) };
        let mut commands = self.renderer.render(&mut self.gpu, view, environment)?;
        commands.copy_to_buffer(self.renderer.screen(), back)?;
        commands.submit()
    }

    pub(super) fn focus_at(&mut self, distance: f32) {
        self.renderer.focus_at((distance > 0.0).then_some(distance));
    }

    pub fn trace_paths(&mut self, wanted: bool) {
        self.gathers = wanted;
        self.renderer.trace_paths(wanted);
    }

    pub fn path_samples(&self) -> u32 {
        self.renderer.path_samples()
    }

    pub fn expose(&mut self) -> Result<Vec<u8>> {
        if self.renderer.settings().paper_white.is_some() {
            return Err(Error::new(
                "stage.photo",
                "pictures cannot be saved while the screen shows HDR",
            ));
        }
        let missing = || Error::new("stage.photo", "no picture is drawn yet");
        let (view, environment) = self.shot.ok_or_else(missing)?;
        let back = self.gpu.create_buffer(bytes(self.size), BufferKind::Readback)?;
        let view = View { delta: 0.0, ..view };
        let mut commands = self.renderer.render(&mut self.gpu, &view, &environment)?;
        commands.copy_to_buffer(self.renderer.screen(), back)?;
        commands.submit()?;
        self.gpu.wait_idle()?;
        let pixels = self.gpu.read(back, bytes(self.size) as usize);
        self.gpu.release_buffer(back)?;
        pixels
    }

    pub fn pose_mesh(&mut self, mesh: MeshId, part: usize) -> Option<&mut [Vertex]> {
        self.renderer.pose(mesh, part)
    }

    #[cfg(feature = "live")]
    pub fn pose(&mut self, draft: &Draft, store: &Arc<AssetStore>) -> Result<()> {
        self.load_scene(&draft.desc, store)?;
        self.set_backdrop(draft.sky.as_deref())?;
        self.turn_backdrop(draft.turned[0], draft.turned[1]);
        self.set_own_air(draft.own_air);
        self.set_effects(draft.effects)?;
        self.set_volumes(&draft.volumes);
        for dress in draft.dresses() {
            self.renderer
                .dress(dress.material, Some(dress.shader), dress.values)?;
        }
        for (instance, place) in draft.places() {
            self.renderer.guide(instance, Some(place));
            if let Some(actor) = self.actor(instance) {
                draft.pose_into(instance, actor);
            }
        }
        Ok(())
    }

    #[cfg(feature = "live")]
    pub fn still(
        &mut self,
        view: &View,
        environment: &Environment,
        desc: &StillDesc,
        watch: impl FnMut(&StillProgress) -> bool,
    ) -> Result<Still> {
        self.gpu.wait_idle()?;
        self.renderer
            .render_still(&mut self.gpu, view, environment, desc, watch)
    }

    pub fn resize(&mut self, size: [u32; 2]) -> Result<()> {
        if size == self.size || size.contains(&0) {
            return Ok(());
        }
        self.gpu.wait_idle()?;
        self.renderer.resize(&mut self.gpu, size)?;
        if let Some(old) = self.back.take() {
            self.back = Some(self.gpu.create_buffer(bytes(size), BufferKind::Readback)?);
            self.gpu.release_buffer(old)?;
        }
        self.size = size;
        self.left = SETTLED;
        Ok(())
    }

    pub fn present(&mut self) -> Result<()> {
        let missing = || Error::new("stage.rays", "traced pictures are shown by the editor only");
        let window = self.window.as_ref().ok_or_else(missing)?;
        let Some((view, environment)) = &self.shot else {
            return Ok(());
        };
        self.pen.draw(self.renderer.sheet());
        let commands = self.renderer.render(&mut self.gpu, view, environment)?;
        commands.submit_and_present(self.renderer.screen(), window.size())
    }

    #[cfg(any(feature = "live", test))]
    pub fn read_picture(&self) -> Result<Vec<u8>> {
        self.gpu.wait_idle()?;
        let missing = || Error::new("stage.rays", "this picture is only shown in a window");
        self.gpu
            .read(self.back.ok_or_else(missing)?, bytes(self.size) as usize)
    }

    #[cfg(feature = "live")]
    pub fn stats(&self) -> FrameStats {
        FrameStats {
            gpu_milliseconds: Some(self.renderer.stats().gpu_milliseconds),
            ..FrameStats::default()
        }
    }

    pub fn waited(&self) -> f32 {
        self.renderer.stats().wait_milliseconds
    }

    pub fn effort(&self) -> (f32, Option<[u32; 2]>, f32) {
        let stats = self.renderer.stats();
        (stats.gpu_milliseconds, Some(stats.internal), 1.0)
    }

    pub fn about(&self) -> String {
        let (stats, settings) = (self.renderer.stats(), self.renderer.settings());
        let passes = stats.passes.iter();
        let passes: Vec<_> = passes
            .map(|pass| format!("{} {:.2}", pass.name, pass.milliseconds))
            .collect();
        format!(
            "traced {:?} {}x{} gpu {:.2} ms ({}) wait {:.2} ms",
            settings.upscaler,
            stats.internal[0],
            stats.internal[1],
            stats.gpu_milliseconds,
            passes.join(", "),
            stats.wait_milliseconds
        )
    }

    pub fn unsettle(&mut self) {
        self.left = SETTLED;
    }

    #[cfg(feature = "live")]
    pub fn is_settling(&self) -> bool {
        self.left > 0 || !self.renderer.textures_settled()
    }
}

use super::draft::Draft;
use std::sync::Arc;
use thrust_asset::{AssetStore, Backdrop};
use thrust_core::math::Affine3A;
use thrust_core::{Error, Result};
use thrust_gl::{
    Actor, Burst, Effects, Environment, FrameStats, Instance, Lamp, Material, MaterialFlags, ParticleKind,
    SceneDesc, SceneMesh, SurfaceShader, View,
};
use thrust_gpu::{BufferId, BufferKind, Gpu, GpuConfig};
use thrust_platform::Window;
use thrust_render::{Renderer, RendererConfig, Settings, Still, StillDesc, StillProgress};
use thrust_scene::{Board, Canvas};

const SETTLED: u32 = 48;
const PLACE: usize = u32::MAX as usize;

pub struct Rays {
    renderer: Renderer,
    gpu: Gpu,
    looks: Vec<SurfaceShader>,
    back: BufferId,
    size: [u32; 2],
    left: u32,
}

fn bytes([width, height]: [u32; 2]) -> u64 {
    u64::from(width) * u64::from(height) * 4
}

impl Rays {
    pub fn new(
        size: [u32; 2],
        scale: f32,
        store: &Arc<AssetStore>,
        looks: Vec<SurfaceShader>,
        flags: MaterialFlags,
    ) -> Result<Self> {
        let mut gpu = Gpu::new(GpuConfig { validation: false }, None::<&Window>)?;
        if !gpu.caps().rays {
            return Err(Error::new("stage.rays", "this graphics card cannot trace rays"));
        }
        let config = RendererConfig {
            output: size,
            target_milliseconds: 100.0,
            fixed_scale: Some(scale),
        };
        let renderer = Renderer::with_surfaces(&mut gpu, &config, store, flags, &looks)?;
        gpu.finish_pipelines()?;
        Ok(Self {
            back: gpu.create_buffer(bytes(size), BufferKind::Readback)?,
            renderer,
            gpu,
            looks,
            size,
            left: SETTLED,
        })
    }

    pub fn load_scene(&mut self, desc: &SceneDesc, store: &Arc<AssetStore>) -> Result<()> {
        self.renderer.load_scene(&mut self.gpu, desc, store).map(|_| ())
    }

    pub fn add_surface_shader(&mut self, shader: &SurfaceShader) -> Result<usize> {
        let known = self.looks.iter().position(|look| look == shader);
        known.ok_or_else(|| Error::new("stage.rays", "this surface shader is not known"))
    }

    pub fn dress(&mut self, material: usize, shader: Option<usize>, values: [f32; 8]) -> Result<()> {
        self.renderer.dress(material & PLACE, shader, values)
    }

    pub fn add_material(&mut self, material: &Material) -> Result<usize> {
        self.renderer.add_material(material)
    }

    pub fn remove_material(&mut self, material: usize) -> Result<()> {
        self.renderer.dress(material & PLACE, None, [0.0; 8])?;
        self.renderer.remove_material(material)
    }

    pub fn add_mesh(&mut self, mesh: &SceneMesh) -> Result<usize> {
        self.renderer.add_mesh(&mut self.gpu, mesh)
    }

    pub fn remove_mesh(&mut self, mesh: usize) -> Result<()> {
        self.renderer.remove_mesh(&mut self.gpu, mesh)
    }

    pub fn add_instance(&mut self, instance: &Instance) -> Result<usize> {
        self.renderer.add_instance(instance)
    }

    pub fn remove_instance(&mut self, instance: usize) -> Result<()> {
        self.renderer.remove_instance(instance)
    }

    pub fn guide(&mut self, instance: usize, place: Option<Affine3A>) {
        self.renderer.guide(instance, place);
    }

    pub fn actor(&mut self, instance: usize) -> Option<Actor<'_>> {
        let actor = self.renderer.actor(instance)?;
        Some(Actor {
            bones: actor.bones,
            morphs: actor.morphs,
        })
    }

    pub fn set_lamp(&mut self, lamp: usize, look: &Lamp) -> Result<()> {
        self.renderer.set_lamp(lamp, look)
    }

    pub fn set_particle_kind(&mut self, slot: usize, kind: &ParticleKind) -> Result<()> {
        self.renderer.set_particle_kind(slot, kind)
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

    pub fn render(&mut self, view: &View, environment: &Environment) -> Result<()> {
        self.left = self.left.saturating_sub(1);
        let mut commands = self.renderer.render(&mut self.gpu, view, environment)?;
        commands.copy_to_buffer(self.renderer.screen(), self.back)?;
        commands.submit()
    }

    pub fn pose(&mut self, draft: &Draft, store: &Arc<AssetStore>) -> Result<()> {
        self.load_scene(&draft.desc, store)?;
        self.set_backdrop(draft.sky.as_deref())?;
        self.turn_backdrop(draft.turned[0], draft.turned[1]);
        self.set_effects(draft.effects)?;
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
        let back = self.gpu.create_buffer(bytes(size), BufferKind::Readback)?;
        self.gpu.release_buffer(std::mem::replace(&mut self.back, back))?;
        self.size = size;
        self.left = SETTLED;
        Ok(())
    }

    pub fn present(&mut self) -> Result<()> {
        Err(Error::new(
            "stage.rays",
            "traced pictures are shown by the editor only",
        ))
    }

    pub fn read_picture(&self) -> Result<Vec<u8>> {
        self.gpu.wait_idle()?;
        self.gpu.read(self.back, bytes(self.size) as usize)
    }

    pub fn stats(&self) -> FrameStats {
        FrameStats {
            gpu_milliseconds: Some(self.renderer.stats().gpu_milliseconds),
            ..FrameStats::default()
        }
    }

    pub fn unsettle(&mut self) {
        self.left = SETTLED;
    }

    pub fn is_settling(&self) -> bool {
        self.left > 0 || !self.renderer.textures_settled()
    }
}

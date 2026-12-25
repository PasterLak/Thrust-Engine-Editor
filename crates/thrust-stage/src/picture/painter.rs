use std::sync::Arc;
use thrust_asset::AssetStore;
use thrust_core::Result;
use thrust_core::math::Affine3A;
#[cfg(feature = "live")]
use thrust_gl::FrameStats;
use thrust_gl::{
    Actor, Burst, Environment, Instance, Lamp, Material, ParticleKind, Renderer, SceneDesc, SceneMesh,
    SurfaceShader, View,
};

#[cfg(feature = "rays")]
use super::rays::Rays;

pub enum Painter {
    Plain(Box<Renderer>),
    #[cfg(feature = "rays")]
    Rays(Box<Rays>),
}

macro_rules! both {
    ($own:expr, $painter:ident => $call:expr) => {
        match $own {
            Painter::Plain($painter) => $call,
            #[cfg(feature = "rays")]
            Painter::Rays($painter) => $call,
        }
    };
}

impl Painter {
    pub fn load_scene(&mut self, desc: &SceneDesc, store: &Arc<AssetStore>) -> Result<()> {
        both!(self, painter => painter.load_scene(desc, store).map(|_| ()))
    }

    pub fn add_surface_shader(&mut self, shader: &SurfaceShader) -> Result<usize> {
        both!(self, painter => painter.add_surface_shader(shader))
    }

    #[cfg(feature = "live")]
    pub fn is_fixed(&self) -> bool {
        !matches!(self, Self::Plain(_))
    }

    pub fn dress(&mut self, material: usize, shader: Option<usize>, values: [f32; 8]) -> Result<()> {
        both!(self, painter => painter.dress(material, shader, values))
    }

    pub fn add_material(&mut self, material: &Material) -> Result<usize> {
        both!(self, painter => painter.add_material(material))
    }

    pub fn remove_material(&mut self, material: usize) -> Result<()> {
        both!(self, painter => painter.remove_material(material))
    }

    pub fn add_mesh(&mut self, mesh: &SceneMesh) -> Result<usize> {
        both!(self, painter => painter.add_mesh(mesh))
    }

    pub fn remove_mesh(&mut self, mesh: usize) -> Result<()> {
        both!(self, painter => painter.remove_mesh(mesh))
    }

    pub fn add_instance(&mut self, instance: &Instance) -> Result<usize> {
        both!(self, painter => painter.add_instance(instance))
    }

    pub fn remove_instance(&mut self, instance: usize) -> Result<()> {
        both!(self, painter => painter.remove_instance(instance))
    }

    pub fn guide(&mut self, instance: usize, place: Option<Affine3A>) {
        both!(self, painter => painter.guide(instance, place));
    }

    pub fn actor(&mut self, instance: usize) -> Option<Actor<'_>> {
        match self {
            Self::Plain(painter) => painter.actor(instance),
            #[cfg(feature = "rays")]
            Self::Rays(painter) => painter.actor(instance),
        }
    }

    pub fn set_lamp(&mut self, lamp: usize, look: &Lamp) -> Result<()> {
        both!(self, painter => painter.set_lamp(lamp, look))
    }

    pub fn set_particle_kind(&mut self, slot: usize, kind: &ParticleKind) -> Result<()> {
        both!(self, painter => painter.set_particle_kind(slot, kind))
    }

    pub fn burst(&mut self, burst: &Burst) -> Result<()> {
        both!(self, painter => painter.burst(burst))
    }

    pub fn render(&mut self, view: &View, environment: &Environment) -> Result<()> {
        both!(self, painter => painter.render(view, environment))
    }

    pub fn resize(&mut self, size: [u32; 2]) -> Result<()> {
        both!(self, painter => painter.resize(size))
    }

    pub fn present(&mut self) -> Result<()> {
        both!(self, painter => painter.present())
    }
}

#[cfg(feature = "live")]
impl Painter {
    pub fn read_picture(&self) -> Result<Vec<u8>> {
        both!(self, painter => painter.read_picture())
    }

    pub fn stats(&self) -> FrameStats {
        both!(self, painter => painter.stats())
    }

    pub fn unsettle(&mut self) {
        #[cfg(feature = "rays")]
        if let Self::Rays(painter) = self {
            painter.unsettle();
        }
    }

    pub fn is_settling(&self) -> bool {
        match self {
            Self::Plain(_) => false,
            #[cfg(feature = "rays")]
            Self::Rays(painter) => painter.is_settling(),
        }
    }
}

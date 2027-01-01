use std::sync::Arc;
use thrust_asset::{AssetStore, Backdrop, Vertex};
use thrust_core::Result;
use thrust_core::math::Affine3A;
#[cfg(feature = "vr")]
use thrust_gl::Eyes;
#[cfg(feature = "live")]
use thrust_gl::FrameStats;
use thrust_gl::{
    Actor, Board, Burst, Effects, Environment, Instance, Lamp, Material, OwnAir, ParticleKind, Renderer,
    SceneDesc, SceneMesh, SurfaceShader, View,
};
use thrust_scene::{Canvas, SceneHost};
use thrust_scene::{InstanceId, LampId, MaterialId, MeshId};

#[cfg(feature = "live")]
use super::draft::Draft;
#[cfg(feature = "rays")]
use super::rays::Rays;

pub enum Painter {
    Plain(Box<Renderer>),
    #[cfg(feature = "rays")]
    Rays(Box<Rays>),
    #[cfg(feature = "live")]
    Draft(Box<Draft>),
}

macro_rules! both {
    ($own:expr, $painter:ident => $call:expr) => {
        both!($own, $painter => $call, _draft => Ok(()))
    };
    ($own:expr, $painter:ident => $call:expr, $draft:ident => $other:expr) => {
        match $own {
            Painter::Plain($painter) => $call,
            #[cfg(feature = "rays")]
            Painter::Rays($painter) => $call,
            #[cfg(feature = "live")]
            Painter::Draft($draft) => $other,
        }
    };
}

impl Painter {
    pub fn paint_board(&mut self, index: usize, canvas: &Canvas) -> Result<()> {
        both!(self, painter => painter.paint_board(index, canvas))
    }

    pub fn place_board(&mut self, index: usize, board: Option<Board>) -> Result<()> {
        both!(self, painter => painter.place_board(index, board))
    }

    pub fn simple(&mut self) -> Option<&mut Renderer> {
        match self {
            Self::Plain(painter) => Some(painter),
            #[cfg(any(feature = "rays", feature = "live"))]
            _ => None,
        }
    }

    pub fn load_scene(&mut self, desc: &SceneDesc, store: &Arc<AssetStore>) -> Result<()> {
        both!(self, painter => painter.load_scene(desc, store).map(|_| ()), draft => { draft.load_scene(desc); Ok(()) })
    }

    pub fn add_surface_shader(&mut self, shader: &SurfaceShader) -> Result<usize> {
        both!(self, painter => painter.add_surface_shader(shader), draft => Ok(draft.add_surface_shader(shader)))
    }

    pub fn is_traced(&self) -> bool {
        match self {
            #[cfg(feature = "rays")]
            Self::Rays(_) => true,
            _ => false,
        }
    }

    pub fn is_plain(&self) -> bool {
        matches!(self, Self::Plain(_))
    }

    #[cfg(feature = "live")]
    pub fn is_fixed(&self) -> bool {
        !matches!(self, Self::Plain(_))
    }

    pub fn dress(&mut self, material: MaterialId, shader: Option<usize>, values: [f32; 8]) -> Result<()> {
        both!(self, painter => painter.dress(material, shader, values), draft => { draft.dress(material, shader, values); Ok(()) })
    }

    pub fn add_material(&mut self, material: &Material) -> Result<MaterialId> {
        both!(self, painter => painter.add_material(material), draft => Ok(draft.add_material(material)))
    }

    pub fn remove_material(&mut self, material: MaterialId) -> Result<()> {
        both!(self, painter => painter.remove_material(material))
    }

    pub fn add_mesh(&mut self, mesh: &SceneMesh) -> Result<MeshId> {
        both!(self, painter => painter.add_mesh(mesh), draft => Ok(draft.add_mesh(mesh)))
    }

    pub fn remove_mesh(&mut self, mesh: MeshId) -> Result<()> {
        both!(self, painter => painter.remove_mesh(mesh))
    }

    pub fn add_instance(&mut self, instance: &Instance) -> Result<InstanceId> {
        both!(self, painter => painter.add_instance(instance), draft => Ok(draft.add_instance(instance)))
    }

    pub fn remove_instance(&mut self, instance: InstanceId) -> Result<()> {
        both!(self, painter => painter.remove_instance(instance), draft => { draft.remove_instance(instance); Ok(()) })
    }

    pub fn guide(&mut self, instance: InstanceId, place: Option<Affine3A>) {
        both!(self, painter => painter.guide(instance, place), draft => draft.guide(instance, place));
    }

    pub fn actor(&mut self, instance: InstanceId) -> Option<Actor<'_>> {
        match self {
            Self::Plain(painter) => painter.actor(instance),
            #[cfg(feature = "rays")]
            Self::Rays(painter) => painter.actor(instance),
            #[cfg(feature = "live")]
            Self::Draft(draft) => draft.actor(instance),
        }
    }

    pub fn pose(&mut self, mesh: MeshId, part: usize) -> Option<&mut [Vertex]> {
        match self {
            Self::Plain(painter) => painter.pose(mesh, part),
            #[cfg(feature = "rays")]
            Self::Rays(painter) => painter.pose_mesh(mesh, part),
            #[cfg(feature = "live")]
            Self::Draft(draft) => draft.pose(mesh, part),
        }
    }

    pub fn set_lamp(&mut self, lamp: LampId, look: &Lamp) -> Result<()> {
        both!(self, painter => painter.set_lamp(lamp, look), draft => draft.set_lamp(lamp, look))
    }

    pub fn set_particle_kind(&mut self, slot: usize, kind: &ParticleKind) -> Result<()> {
        both!(self, painter => painter.set_particle_kind(slot, kind))
    }

    #[cfg(feature = "rays")]
    pub fn set_volumes(&mut self, volumes: &[thrust_render::VolumeEmitter]) {
        match self {
            Self::Rays(painter) => painter.set_volumes(volumes),
            #[cfg(feature = "live")]
            Self::Draft(draft) => volumes.clone_into(&mut draft.volumes),
            Self::Plain(_) => {}
        }
    }

    #[cfg(feature = "rays")]
    pub fn mark(&mut self, traces: &super::marks::Traces) {
        if let Self::Rays(painter) = self {
            painter.mark(traces);
        }
    }

    pub fn burst(&mut self, burst: &Burst) -> Result<()> {
        both!(self, painter => painter.burst(burst))
    }

    pub fn set_backdrop(&mut self, backdrop: Option<&Arc<Backdrop>>) -> Result<()> {
        both!(self, painter => painter.set_backdrop(backdrop.map(Arc::as_ref)), draft => { draft.sky = backdrop.cloned(); Ok(()) })
    }

    pub fn turn_backdrop(&mut self, turn: f32, light: f32) {
        both!(self, painter => painter.turn_backdrop(turn, light), draft => draft.turned = [turn, light]);
    }

    pub fn roll(&mut self, radians: f32) {
        both!(self, painter => painter.roll(radians), _draft => ());
    }

    pub fn set_own_air(&mut self, air: Option<OwnAir>) {
        both!(self, painter => painter.set_own_air(air), draft => draft.own_air = air);
    }

    #[cfg(feature = "rays")]
    pub fn set_indoors(&mut self, interior: thrust_scene::Interior) {
        if let Self::Rays(painter) = self {
            painter.set_indoors(interior);
        }
    }

    pub fn set_effects(&mut self, effects: Effects) -> Result<()> {
        match self {
            Self::Plain(painter) => {
                painter.set_effects(effects);
                Ok(())
            }
            #[cfg(feature = "rays")]
            Self::Rays(painter) => painter.set_effects(effects),
            #[cfg(feature = "live")]
            Self::Draft(draft) => {
                draft.effects = effects;
                Ok(())
            }
        }
    }

    pub fn render(&mut self, view: &View, environment: &Environment) -> Result<()> {
        both!(self, painter => painter.render(view, environment))
    }

    #[cfg(feature = "vr")]
    pub fn render_eyes(
        &mut self,
        view: &Eyes<'_>,
        layers: &super::eyes::Layers,
        environment: &Environment,
    ) -> Result<()> {
        match self {
            #[cfg_attr(not(feature = "rays"), allow(irrefutable_let_patterns))]
            Self::Plain(painter) => {
                let super::eyes::Layers::Plain(layers) = layers else {
                    return Err(thrust_core::Error::new(
                        "xr.light",
                        "these layers are for traced light",
                    ));
                };
                painter.render_eyes(view, layers, environment)
            }
            #[cfg(feature = "rays")]
            Self::Rays(painter) => painter.render_eyes(view, layers, environment),
            #[cfg(feature = "live")]
            Self::Draft(_) => Ok(()),
        }
    }

    #[cfg(feature = "live")]
    pub fn plain(&mut self) -> Result<&mut Renderer> {
        match self {
            Self::Plain(painter) => Ok(painter),
            _ => Err(thrust_core::Error::new("xr.light", "traced light has one eye")),
        }
    }

    pub fn resize(&mut self, size: [u32; 2]) -> Result<()> {
        both!(self, painter => painter.resize(size))
    }

    #[cfg(feature = "rays")]
    pub fn traced(&mut self) -> Option<&mut Rays> {
        match self {
            Self::Rays(painter) => Some(painter),
            _ => None,
        }
    }

    pub fn waited(&self) -> Option<f32> {
        match self {
            #[cfg(feature = "rays")]
            Self::Rays(painter) => Some(painter.waited()),
            _ => None,
        }
    }

    pub fn effort(&self) -> (f32, Option<[u32; 2]>, f32) {
        match self {
            #[cfg(feature = "rays")]
            Self::Rays(painter) => painter.effort(),
            #[cfg(feature = "live")]
            Self::Draft(_) => (0.0, None, 1.0),
            Self::Plain(painter) => {
                let stats = painter.stats();
                (stats.gpu_milliseconds.unwrap_or(0.0), None, stats.render_scale)
            }
        }
    }

    pub fn about(&self) -> String {
        match self {
            #[cfg(feature = "rays")]
            Self::Rays(painter) => painter.about(),
            Self::Plain(painter) => {
                let used = painter.memory();
                let [textures, geometry, targets] =
                    [used.textures, used.geometry, used.targets].map(|bytes| bytes as f32 / 1048576.0);
                format!(
                    "plain, textures {textures:.1} MB, geometry {geometry:.1} MB, targets {targets:.1} MB,"
                )
            }
            #[cfg(feature = "live")]
            Self::Draft(_) => String::from("plain"),
        }
    }

    pub fn present(&mut self) -> Result<()> {
        both!(self, painter => painter.present())
    }
}

#[cfg(feature = "live")]
impl Painter {
    pub fn read_picture(&self) -> Result<Vec<u8>> {
        both!(self, painter => painter.read_picture(), _draft => Ok(Vec::new()))
    }

    pub fn stats(&self) -> FrameStats {
        both!(self, painter => painter.stats(), _draft => FrameStats::default())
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
            Self::Draft(_) => false,
        }
    }
}

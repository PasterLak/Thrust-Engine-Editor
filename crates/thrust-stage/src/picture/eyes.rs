#[cfg(feature = "rays")]
use super::rays::Rays;
#[cfg(feature = "rays")]
use crate::settings::Fineness;
#[cfg(feature = "rays")]
use std::sync::Arc;
#[cfg(feature = "rays")]
use thrust_asset::AssetStore;
use thrust_core::HostLayer;
#[cfg(feature = "rays")]
use thrust_core::{Result, math::Vec2};
#[cfg(feature = "rays")]
use thrust_gl::{Environment, Eyes, MaterialFlags, SurfaceShader};
#[cfg(feature = "live")]
use thrust_gpu::{BufferId, BufferKind};
#[cfg(feature = "rays")]
use thrust_gpu::{Gpu, HostImage};
#[cfg(feature = "rays")]
use thrust_render::{Settings, Upscaler};

#[cfg(feature = "rays")]
const SHARE: f32 = 850.0;

#[derive(Clone, Copy)]
pub enum Layers {
    Plain([HostLayer; 2]),
    #[cfg(feature = "rays")]
    Traced([HostImage; 2]),
    #[cfg(all(feature = "rays", feature = "live"))]
    Kept,
}

#[cfg(feature = "rays")]
pub(super) fn for_two_eyes(settings: Settings) -> Settings {
    Settings {
        upscaler: Upscaler::BuiltIn,
        ray_reconstruction: false,
        neural: None,
        paper_white: None,
        generate_frames: false,
        ..settings
    }
}

#[cfg(feature = "rays")]
impl Rays {
    pub fn worn(
        gpu: Gpu,
        size: [u32; 2],
        scale: Fineness,
        store: &Arc<AssetStore>,
        looks: Vec<SurfaceShader>,
        flags: MaterialFlags,
    ) -> Result<Self> {
        let mut rays = Self::build(gpu, size, scale, store, looks, flags)?;
        rays.period = Some(0.0);
        Ok(rays)
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    pub fn hide_corners(&mut self, eye: usize, outline: &[Vec2]) -> Result<()> {
        self.renderer.hide_corners(&mut self.gpu, eye, outline)
    }

    pub fn keep_rate(&mut self, period: f32) {
        if self.period.is_none_or(|known| (known - period).abs() < 1e-4) {
            return;
        }
        self.period = Some(period);
        self.keep_to(Fineness {
            budget: period * SHARE,
            ..self.tuned.usual
        });
    }

    pub fn render_eyes(&mut self, view: &Eyes<'_>, layers: &Layers, environment: &Environment) -> Result<()> {
        self.keep_pace()?;
        #[cfg(feature = "live")]
        let kept = match layers {
            Layers::Kept => Some(self.kept()?),
            _ => None,
        };
        let mut commands = self.renderer.render_eyes(&mut self.gpu, view, environment)?;
        if let Layers::Traced(images) = layers {
            for (index, image) in images.iter().enumerate() {
                commands.copy_to_layer(self.renderer.eye_screen(index), image)?;
            }
        }
        #[cfg(feature = "live")]
        for (index, buffer) in kept.into_iter().flatten().enumerate() {
            commands.copy_to_buffer(self.renderer.eye_screen(index), buffer)?;
        }
        commands.submit()
    }

    #[cfg(feature = "live")]
    fn kept(&mut self) -> Result<[BufferId; 2]> {
        if let Some(kept) = self.kept {
            return Ok(kept);
        }
        let bytes = super::rays::bytes(self.size);
        let mut one = || self.gpu.create_buffer(bytes, BufferKind::Readback);
        Ok(*self.kept.insert([one()?, one()?]))
    }

    #[cfg(feature = "live")]
    pub fn read_eyes(&mut self) -> Result<[Vec<u8>; 2]> {
        let [left, right] = self.kept()?;
        self.gpu.wait_idle()?;
        let bytes = super::rays::bytes(self.size) as usize;
        Ok([self.gpu.read(left, bytes)?, self.gpu.read(right, bytes)?])
    }
}

#[cfg(all(test, feature = "rays"))]
mod tests {
    use super::*;

    #[test]
    fn two_eyes_never_ask_for_what_only_a_monitor_can_show() {
        let asked = Settings {
            upscaler: Upscaler::DlssQuality,
            neural: Some(0.5),
            paper_white: Some(200.0),
            generate_frames: true,
            sharpness: 0.3,
            ..Settings::default()
        };
        let given = for_two_eyes(asked);
        assert_eq!(given.upscaler, Upscaler::BuiltIn);
        assert!(given.neural.is_none() && given.paper_white.is_none() && !given.generate_frames);
        assert_eq!(given.sharpness, 0.3);
    }
}

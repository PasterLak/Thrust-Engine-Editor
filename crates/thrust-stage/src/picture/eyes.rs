#[cfg(feature = "rays")]
use super::haste::Haste;
#[cfg(feature = "rays")]
use super::rays::Rays;
#[cfg(feature = "rays")]
use super::tuning::fineness;
#[cfg(feature = "rays")]
use crate::settings::Fineness;
#[cfg(feature = "rays")]
use std::sync::Arc;
#[cfg(feature = "rays")]
use thrust_asset::AssetStore;
use thrust_core::HostLayer;
#[cfg(feature = "rays")]
use thrust_core::{Result, ScaleController, ScaleLimits, math::Vec2};
#[cfg(feature = "rays")]
use thrust_gl::{Environment, Eyes, MaterialFlags, SurfaceShader};
#[cfg(feature = "live")]
use thrust_gpu::{BufferId, BufferKind};
#[cfg(feature = "rays")]
use thrust_gpu::{Gpu, HostImage, UpscalerVendor};
#[cfg(feature = "rays")]
use thrust_render::{Settings, Upscaler};

#[cfg(feature = "rays")]
const CENTRE: f32 = 0.5;
#[cfg(feature = "rays")]
const CENTRE_WITH_DLSS: f32 = 0.35;
#[cfg(feature = "rays")]
const WARM_UP: u32 = 90;
#[cfg(feature = "rays")]
const HITCH: f32 = 1.5;
#[cfg(feature = "rays")]
const LOWEST: f32 = 0.7;
#[cfg(feature = "rays")]
const STEP: f32 = 0.05;

#[cfg(feature = "rays")]
pub(super) struct EyePace {
    highest: f32,
    budget: f32,
    warm: u32,
    haste: Haste,
    control: ScaleController,
}

#[cfg(feature = "rays")]
impl EyePace {
    fn new(highest: f32, haste: Haste) -> Self {
        let budget = haste.budget();
        Self {
            haste,
            highest,
            budget,
            warm: 0,
            control: Self::from(highest, highest, budget),
        }
    }

    fn from(first: f32, highest: f32, budget: f32) -> ScaleController {
        ScaleController::new(ScaleLimits {
            lowest: highest * LOWEST,
            highest,
            first,
            step: highest * STEP,
            budget,
        })
    }

    fn keep_up(&mut self, time: f32) {
        if self.warm >= WARM_UP && self.haste.tick(time) {
            self.budget = self.haste.budget();
            self.control = Self::from(self.control.scale(), self.highest, self.budget);
        }
    }

    fn record(&mut self, time: f32) -> Option<f32> {
        self.warm += 1;
        if self.warm < WARM_UP || !self.control.record(time.min(self.budget * HITCH)) {
            return None;
        }
        let scale = self.control.scale();
        self.control = Self::from(scale, self.highest, self.budget);
        Some(scale)
    }
}

#[derive(Clone, Copy)]
pub enum Layers {
    Plain([HostLayer; 2]),
    #[cfg(feature = "rays")]
    Traced([HostImage; 2]),
    #[cfg(all(feature = "rays", feature = "live"))]
    Kept,
}

#[cfg(feature = "rays")]
pub(super) fn for_two_eyes(settings: Settings, indoors: bool) -> Settings {
    let (upscaler, centre) = match settings.upscaler.vendor() {
        Some(UpscalerVendor::Dlss) => (Upscaler::DlssPerformance, CENTRE_WITH_DLSS),
        _ => (Upscaler::BuiltIn, CENTRE),
    };
    Settings {
        upscaler,
        ray_reconstruction: false,
        neural: None,
        paper_white: None,
        generate_frames: false,
        foveation: (!indoors).then_some(centre),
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
        self.eye_pace = self.make_eye_pace();
    }

    pub(super) fn make_eye_pace(&self) -> Option<EyePace> {
        let period = self.period.filter(|period| *period > 0.0)?;
        let usual = self.tuned.usual;
        let fine = self
            .tuned
            .wanted
            .as_ref()
            .map_or(usual, |wanted| fineness(wanted, usual));
        (fine.budget > 0.0).then(|| EyePace::new(fine.scale, Haste::new(period)))
    }

    fn keep_eye_pace(&mut self) -> Result<()> {
        let time = self.renderer.stats().gpu_milliseconds;
        let Some(pace) = self.eye_pace.as_mut().filter(|_| time > 0.0) else {
            return Ok(());
        };
        pace.keep_up(time);
        let Some(scale) = pace.record(time) else {
            return Ok(());
        };
        let wanted = Settings {
            scale: Some(scale),
            ..self.renderer.settings()
        };
        self.renderer.apply(&mut self.gpu, wanted)
    }

    pub fn render_eyes(&mut self, view: &Eyes<'_>, layers: &Layers, environment: &Environment) -> Result<()> {
        self.keep_eye_pace()?;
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
        let given = for_two_eyes(asked, false);
        assert_eq!(given.upscaler, Upscaler::DlssPerformance);
        let other = Settings {
            upscaler: Upscaler::FsrQuality,
            ..asked
        };
        assert_eq!(for_two_eyes(other, false).upscaler, Upscaler::BuiltIn);
        assert!(given.foveation.is_some() && for_two_eyes(asked, true).foveation.is_none());
        assert!(given.neural.is_none() && given.paper_white.is_none() && !given.generate_frames);
        assert_eq!(given.sharpness, 0.3);
    }

    fn after(pace: &mut EyePace, frames: u32, cost: impl Fn(u32, f32) -> f32) -> f32 {
        for frame in 0..frames {
            let time = cost(frame, pace.control.scale());
            pace.record(time);
        }
        pace.control.scale()
    }

    #[test]
    fn a_rough_start_and_single_hitches_leave_the_picture_sharp() {
        let mut pace = EyePace::new(0.6, Haste::new(12.0 / 820.0));
        let time = |frame: u32, _: f32| {
            if frame < 80 || frame.is_multiple_of(200) {
                90.0
            } else {
                9.0
            }
        };
        assert_eq!(after(&mut pace, 2000, time), 0.6);
    }

    #[test]
    fn a_heavy_place_costs_sharpness_only_while_it_lasts() {
        let mut pace = EyePace::new(0.6, Haste::new(12.0 / 820.0));
        let heavy = after(&mut pace, 1000, |_, scale| 45.0 * scale * scale);
        assert!(45.0 * heavy * heavy <= 12.0 && heavy > 0.45, "{heavy}");
        assert_eq!(after(&mut pace, 1200, |_, scale| 20.0 * scale * scale), 0.6);
    }
}

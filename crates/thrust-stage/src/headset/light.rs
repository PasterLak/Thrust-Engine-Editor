use super::source::{Place, Source};
use crate::loader::Loader;
use crate::picture::rays::Rays;
use crate::screen::Screen;
use crate::settings;
use crate::traced::store_for;
use thrust_core::{Error, Result};
use thrust_gpu::{Gpu, GpuConfig, UpscalerVendor};
use thrust_play::places::Places;
use thrust_render::Upscaler;
use thrust_xr::Headset;

const SHARE: f32 = 0.6;
const PLAIN: GpuConfig = GpuConfig { validation: false };

fn rays(gpu: Gpu, size: [u32; 2], place: &Place<'_>) -> Result<(Rays, Loader)> {
    let loader = Loader::new(&Places::of(place.root).home("assets"), place.cache)?;
    let (store, flags) = store_for(place.root, &loader.store)?;
    let mut fine = settings::traced(place.root).unwrap_or_default();
    fine.scale *= SHARE;
    let looks = crate::picture::shader_sources(place.root);
    let mut rays = Rays::worn(gpu, size, fine, &store, looks, flags)?;
    let wanted = settings::upscaler(place.root);
    let dlss = wanted.filter(|upscaler| upscaler.vendor() == Some(UpscalerVendor::Dlss));
    if let Some(Err(error)) = dlss.map(|_| rays.upscale(Upscaler::DlssPerformance)) {
        eprintln!("upscaler: {error}");
    }
    Ok((rays, loader))
}

pub fn find(place: &Place<'_>) -> Result<(Source, Screen)> {
    let mut headset = Headset::find(place.title)?;
    let size = headset.eye_size();
    let gpu = headset.make_gpu(PLAIN)?;
    let mut show = Screen::traced(rays(gpu, size, place)?, size, place.root, place.cache)?;
    let rays = show
        .rays()
        .ok_or_else(|| Error::new("xr.light", "the traced renderer is gone"))?;
    let session = headset.start_apart(rays.gpu())?;
    for eye in 0..2 {
        rays.hide_corners(eye, &session.lens_outline(eye)?)?;
    }
    Ok((Source::Traced(Box::new(session)), show))
}

#[cfg(feature = "live")]
pub fn stand_in(place: &Place<'_>, size: [u32; 2]) -> Result<Screen> {
    let gpu = Gpu::new(PLAIN, None::<&thrust_platform::Window>)?;
    let made = rays(gpu, size, place)?;
    Screen::traced(made, size, place.root, place.cache)
}

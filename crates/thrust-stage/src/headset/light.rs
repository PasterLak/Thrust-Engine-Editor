use super::source::{Place, Source};
use crate::loader::Loader;
use crate::picture::rays::Rays;
use crate::screen::Screen;
use crate::settings;
use crate::traced::store_for;
use thrust_core::Result;
use thrust_gpu::{Gpu, GpuConfig};
use thrust_play::places::Places;
use thrust_xr::Headset;

const SHARE: f32 = 0.6;
const PLAIN: GpuConfig = GpuConfig { validation: false };

fn rays(gpu: Gpu, size: [u32; 2], place: &Place<'_>) -> Result<(Rays, Loader)> {
    let loader = Loader::new(&Places::of(place.root).home("assets"), place.cache)?;
    let (store, flags) = store_for(place.root, &loader.store)?;
    let mut fine = settings::traced(place.root).unwrap_or_default();
    fine.scale *= SHARE;
    let looks = crate::picture::shader_sources(place.root);
    Ok((Rays::worn(gpu, size, fine, &store, looks, flags)?, loader))
}

pub fn find(place: &Place<'_>) -> Result<(Source, Screen)> {
    let headset = Headset::find(place.title)?;
    let size = headset.eye_size();
    let (session, gpu) = headset.start_apart(PLAIN)?;
    let (mut rays, loader) = rays(gpu, size, place)?;
    for eye in 0..2 {
        rays.hide_corners(eye, &session.lens_outline(eye)?)?;
    }
    let show = Screen::traced((rays, loader), size, place.root, place.cache)?;
    Ok((Source::Traced(Box::new(session)), show))
}

#[cfg(feature = "live")]
pub fn stand_in(place: &Place<'_>, size: [u32; 2]) -> Result<Screen> {
    let gpu = Gpu::new(PLAIN, None::<&thrust_platform::Window>)?;
    let made = rays(gpu, size, place)?;
    Screen::traced(made, size, place.root, place.cache)
}

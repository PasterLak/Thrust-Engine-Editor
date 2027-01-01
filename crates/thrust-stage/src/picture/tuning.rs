use super::rays::Rays;
use crate::settings::{self, Fineness};
use thrust_gpu::{Gpu, UpscalerVendor};
use thrust_play::{Filter, Graphics, GraphicsState, Lighting, Upscaling};
use thrust_render::{Lighting as Light, PictureFilter, Renderer, Settings, Shadows, Upscaler};

const COARSEST: f32 = 0.25;

const MODES: [(Upscaling, Upscaler); 13] = [
    (Upscaling::BuiltIn, Upscaler::BuiltIn),
    (Upscaling::DlssNative, Upscaler::DlssNative),
    (Upscaling::DlssQuality, Upscaler::DlssQuality),
    (Upscaling::DlssBalanced, Upscaler::DlssBalanced),
    (Upscaling::DlssPerformance, Upscaler::DlssPerformance),
    (Upscaling::FsrNative, Upscaler::FsrNative),
    (Upscaling::FsrQuality, Upscaler::FsrQuality),
    (Upscaling::FsrBalanced, Upscaler::FsrBalanced),
    (Upscaling::FsrPerformance, Upscaler::FsrPerformance),
    (Upscaling::XessNative, Upscaler::XessNative),
    (Upscaling::XessQuality, Upscaler::XessQuality),
    (Upscaling::XessBalanced, Upscaler::XessBalanced),
    (Upscaling::XessPerformance, Upscaler::XessPerformance),
];

pub struct Tuned {
    pub usual: Fineness,
    pub upscaler: Upscaler,
    pub(super) wanted: Option<Graphics>,
    state: GraphicsState,
}

impl Tuned {
    pub fn new(usual: Fineness, gpu: &mut Gpu) -> Self {
        let known = Renderer::upscalers(gpu);
        let offers = known.iter().filter(|support| support.version.is_ok());
        let name = |vendor| match vendor {
            UpscalerVendor::Dlss => "dlss",
            UpscalerVendor::Fsr => "fsr",
            UpscalerVendor::Xess => "xess",
        };
        Self {
            usual,
            upscaler: Upscaler::BuiltIn,
            wanted: None,
            state: GraphicsState {
                traced: true,
                offers: offers.map(|support| name(support.vendor).to_owned()).collect(),
                ..GraphicsState::default()
            },
        }
    }
}

fn filter(own: Filter) -> PictureFilter {
    match own {
        Filter::Natural => PictureFilter::Natural,
        Filter::Vivid => PictureFilter::Vivid,
        Filter::Warm => PictureFilter::Warm,
        Filter::Cold => PictureFilter::Cold,
        Filter::Cinematic => PictureFilter::Cinematic,
        Filter::Film => PictureFilter::Film,
        Filter::Dream => PictureFilter::Dream,
        Filter::Sepia => PictureFilter::Sepia,
        Filter::Noir => PictureFilter::Noir,
        Filter::Photo => PictureFilter::Photo,
    }
}

fn lighting(own: Lighting) -> Light {
    let shadows = match own {
        Lighting::Traced => return Light::Traced,
        Lighting::Direct => Shadows::Mapped,
        Lighting::DirectRays => Shadows::Traced,
    };
    Light::Direct { shadows }
}

pub(super) fn fineness(wanted: &Graphics, usual: Fineness) -> Fineness {
    if wanted.scale > 0.0 {
        return Fineness {
            scale: wanted.scale.clamp(COARSEST, 1.0),
            budget: 0.0,
        };
    }
    let scale = wanted.quality.word().map(settings::traced_scale);
    Fineness {
        scale: scale.unwrap_or(usual.scale),
        ..usual
    }
}

fn chosen(wanted: &Graphics, upscaler: Upscaler, own: Settings) -> Settings {
    let above = |value: f32| (value > 0.0).then_some(value);
    Settings {
        lighting: lighting(wanted.lighting),
        upscaler: MODES
            .iter()
            .find(|(mode, _)| *mode == wanted.upscaling)
            .map_or(upscaler, |(_, mode)| *mode),
        ray_reconstruction: wanted.ray_reconstruction,
        volumetric_light: wanted.air_light,
        fog: wanted.fog.max(0.0),
        traced_reflections: wanted.reflections,
        global_illumination: wanted.bounces.min(2),
        kept_bounce: wanted.kept_light,
        shared_bounce: wanted.shared_bounce,
        generate_frames: wanted.generate_frames,
        resampling: wanted.resampling,
        contact_occlusion: wanted.contact_shadows,
        edge_smoothing: wanted.smooth_edges,
        relief: wanted.relief,
        lens_flare: wanted.glare,
        anisotropy: wanted.anisotropy.min(16),
        texture_budget: wanted.texture_memory.clamp(32, 4096),
        sharpness: wanted.sharpness.clamp(0.0, 1.0),
        depth_of_field: wanted.depth_of_field.clamp(0.0, 1.0),
        paper_white: above(wanted.hdr_white).map(|white| white.clamp(80.0, 1000.0)),
        filter: filter(wanted.filter),
        filter_strength: wanted.filter_strength.clamp(0.0, 1.0),
        neural: above(wanted.neural_scale).map(|scale| scale.clamp(COARSEST, 1.0)),
        neural_style: wanted.neural_style.min(2),
        neural_strength: wanted.neural_strength.clamp(0.0, 1.0),
        raster: wanted.mesh_shaders,
        ..own
    }
}

impl Rays {
    pub fn tune(&mut self, wanted: &Graphics) -> &GraphicsState {
        if self.tuned.wanted.as_ref() != Some(wanted) {
            let before = self.tuned.wanted.replace(wanted.clone());
            let fine = fineness(wanted, self.tuned.usual);
            let known = before.map_or(self.tuned.usual, |before| fineness(&before, self.tuned.usual));
            let mut settings = chosen(wanted, self.tuned.upscaler, self.settings());
            if fine != known {
                self.keep_to(fine);
                settings.scale = Some(fine.scale);
            }
            #[cfg(feature = "vr")]
            if self.period.is_some() {
                if fine != known {
                    self.eye_pace = self.make_eye_pace();
                }
                settings = super::eyes::for_two_eyes(settings, self.indoors());
            }
            self.focus_at(wanted.focus_distance);
            self.tuned.state.trouble.clear();
            if settings != self.settings() {
                self.unsettle();
                if let Err(error) = self.apply(settings) {
                    self.tuned.state.trouble = error.message.to_string();
                }
            }
            let now = self.settings().upscaler;
            let mode = MODES.iter().find(|(_, mode)| *mode == now);
            self.tuned.state.upscaling = mode.map_or(Upscaling::BuiltIn, |(mode, _)| *mode);
        }
        &self.tuned.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_play::Grade;

    #[test]
    fn untouched_graphics_leave_the_picture_as_it_is() {
        let own = Settings::default();
        assert_eq!(chosen(&Graphics::default(), Upscaler::BuiltIn, own), own);
        let usual = Fineness {
            scale: 0.75,
            budget: 15.0,
        };
        assert_eq!(fineness(&Graphics::default(), usual), usual);
    }

    #[test]
    fn a_game_chooses_the_way_of_lighting_and_the_frames_between() {
        let of = |lighting| {
            let wanted = Graphics {
                lighting,
                shared_bounce: true,
                generate_frames: true,
                filter: Filter::Photo,
                ..Graphics::default()
            };
            chosen(&wanted, Upscaler::BuiltIn, Settings::default())
        };
        let direct = |shadows| Light::Direct { shadows };
        assert_eq!(of(Lighting::Traced).lighting, Light::Traced);
        assert_eq!(of(Lighting::Direct).lighting, direct(Shadows::Mapped));
        assert_eq!(of(Lighting::DirectRays).lighting, direct(Shadows::Traced));
        let all = of(Lighting::Direct);
        assert!(all.shared_bounce && all.generate_frames && all.filter == PictureFilter::Photo);
    }

    #[test]
    fn a_chosen_scale_is_kept_and_a_quality_still_keeps_the_speed() {
        let usual = Fineness {
            scale: 0.75,
            budget: 15.0,
        };
        let of = |quality, scale| {
            let wanted = Graphics {
                quality,
                scale,
                ..Graphics::default()
            };
            let fine = fineness(&wanted, usual);
            (fine.scale, fine.budget)
        };
        assert_eq!(of(Grade::Low, 0.0), (0.5, 15.0));
        assert_eq!(of(Grade::Low, 0.85), (0.85, 0.0));
        assert_eq!(of(Grade::Project, 9.0), (1.0, 0.0));
    }

    #[test]
    fn the_project_chooses_the_upscaler_until_the_game_does() {
        let own = Settings::default();
        let mut wanted = Graphics::default();
        let of = |wanted: &Graphics| chosen(wanted, Upscaler::DlssQuality, own).upscaler;
        assert_eq!(of(&wanted), Upscaler::DlssQuality);
        wanted.upscaling = Upscaling::BuiltIn;
        assert_eq!(of(&wanted), Upscaler::BuiltIn);
        wanted.upscaling = Upscaling::FsrBalanced;
        assert_eq!(of(&wanted), Upscaler::FsrBalanced);
    }
}

use crate::resource;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Grade {
    Project,
    Low,
    Medium,
    High,
    Ultra,
}
reflect!(
    enum Grade {
        Project,
        Low,
        Medium,
        High,
        Ultra,
    }
);

impl Grade {
    pub fn word(self) -> Option<&'static str> {
        Some(match self {
            Self::Project => return None,
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Lighting {
    Traced,
    Direct,
    DirectRays,
}
reflect!(
    enum Lighting {
        Traced,
        Direct,
        DirectRays,
    }
);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Upscaling {
    Project,
    BuiltIn,
    DlssNative,
    DlssQuality,
    DlssBalanced,
    DlssPerformance,
    FsrNative,
    FsrQuality,
    FsrBalanced,
    FsrPerformance,
    XessNative,
    XessQuality,
    XessBalanced,
    XessPerformance,
}
reflect!(
    enum Upscaling {
        Project,
        BuiltIn,
        DlssNative,
        DlssQuality,
        DlssBalanced,
        DlssPerformance,
        FsrNative,
        FsrQuality,
        FsrBalanced,
        FsrPerformance,
        XessNative,
        XessQuality,
        XessBalanced,
        XessPerformance,
    }
);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Filter {
    Natural,
    Vivid,
    Warm,
    Cold,
    Cinematic,
    Film,
    Dream,
    Sepia,
    Noir,
    Photo,
}
reflect!(
    enum Filter {
        Natural,
        Vivid,
        Warm,
        Cold,
        Cinematic,
        Film,
        Dream,
        Sepia,
        Noir,
        Photo,
    }
);

#[derive(Clone, PartialEq, Debug)]
pub struct Graphics {
    pub quality: Grade,
    pub lighting: Lighting,
    pub scale: f32,
    pub upscaling: Upscaling,
    pub generate_frames: bool,
    pub ray_reconstruction: bool,
    pub air_light: bool,
    pub fog: f32,
    pub reflections: bool,
    pub bounces: u32,
    pub kept_light: bool,
    pub shared_bounce: bool,
    pub resampling: bool,
    pub contact_shadows: bool,
    pub smooth_edges: bool,
    pub relief: bool,
    pub glare: bool,
    pub anisotropy: u32,
    pub texture_memory: u32,
    pub sharpness: f32,
    pub depth_of_field: f32,
    pub focus_distance: f32,
    pub hdr_white: f32,
    pub filter: Filter,
    pub filter_strength: f32,
    pub neural_scale: f32,
    pub neural_style: u32,
    pub neural_strength: f32,
    pub mesh_shaders: bool,
    pub buffer: u32,
}
resource!(Graphics {
    quality: Grade::Project,
    lighting: Lighting::Traced,
    scale: 0.0,
    upscaling: Upscaling::Project,
    generate_frames: false,
    ray_reconstruction: false,
    air_light: true,
    fog: 1.0,
    reflections: true,
    bounces: 1,
    kept_light: false,
    shared_bounce: false,
    resampling: false,
    contact_shadows: true,
    smooth_edges: true,
    relief: true,
    glare: true,
    anisotropy: 16,
    texture_memory: 256,
    sharpness: 0.6,
    depth_of_field: 0.0,
    focus_distance: 0.0,
    hdr_white: 0.0,
    filter: Filter::Natural,
    filter_strength: 1.0,
    neural_scale: 0.0,
    neural_style: 1,
    neural_strength: 1.0,
    mesh_shaders: true,
    buffer: 0,
});

#[derive(Clone, PartialEq, Debug)]
pub struct GraphicsState {
    pub traced: bool,
    pub upscaling: Upscaling,
    pub offers: Vec<String>,
    pub trouble: String,
}
resource!(GraphicsState {
    traced: false,
    upscaling: Upscaling::BuiltIn,
    offers: Vec::new(),
    trouble: String::new(),
});

#[derive(Clone, PartialEq, Debug)]
pub struct FrameRate {
    pub shown: f32,
    pub worst: f32,
    pub card: f32,
    pub width: u32,
    pub height: u32,
}
resource!(FrameRate {
    shown: 0.0,
    worst: 0.0,
    card: 0.0,
    width: 0,
    height: 0,
});

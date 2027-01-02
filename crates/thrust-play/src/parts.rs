use crate::{part, resource};
use thrust_core::math::{Affine3A, EulerRot, Quat, Vec3};
use thrust_ecs::Entity;
use thrust_reflect::reflect;

pub struct Thing {
    pub id: u32,
    pub parent: u32,
}
part!(Thing { id: 0, parent: 0 });

pub struct Lasting {
    pub on: bool,
}
part!(Lasting { on: true });

pub struct Name {
    pub text: String,
}
part!(Name { text: String::new() });

pub struct Place {
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
}
part!(Place {
    position: Vec3::ZERO,
    rotation: Vec3::ZERO,
    scale: Vec3::ONE
});

impl Place {
    pub fn at(position: Vec3) -> Self {
        Self {
            position,
            ..Self::default()
        }
    }

    pub fn turn(&self) -> Quat {
        let [x, y, z] = self.rotation.to_array().map(f32::to_radians);
        Quat::from_euler(EulerRot::YXZ, y, x, z)
    }

    pub fn set_turn(&mut self, turn: Quat) {
        let (y, x, z) = turn.to_euler(EulerRot::YXZ);
        self.rotation = Vec3::new(x, y, z).map(f32::to_degrees);
    }

    pub fn forward(&self) -> Vec3 {
        self.turn() * Vec3::NEG_Z
    }

    pub fn matrix(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(self.scale, self.turn(), self.position)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    Box,
    Ball,
    Cylinder,
    Cone,
    Plane,
    Model,
}
reflect!(
    enum Shape {
        Box,
        Ball,
        Cylinder,
        Cone,
        Plane,
        Model,
    }
);

pub struct Look {
    pub shape: Shape,
    pub model: String,
    pub material: String,
    pub texture: String,
    pub color: Vec3,
    pub roughness: f32,
    pub metal: f32,
    pub glow: f32,
    pub tiles: f32,
    pub hidden: bool,
}
part!(Look {
    shape: Shape::Box,
    model: String::new(),
    material: String::new(),
    texture: String::new(),
    color: Vec3::splat(0.7),
    roughness: 0.7,
    metal: 0.0,
    glow: 0.0,
    tiles: 1.0,
    hidden: false,
});

pub struct Camera {
    pub angle: f32,
    pub height: f32,
    pub active: bool,
    pub tilts: bool,
}
part!(Camera {
    angle: 60.0,
    height: 10.0,
    active: true,
    tilts: false,
});

pub struct Lamp {
    pub color: Vec3,
    pub power: f32,
    pub reach: f32,
    pub by_day: bool,
    pub bulb: f32,
    pub clearance: f32,
    pub outer: f32,
    pub inner: f32,
}
part!(Lamp {
    color: Vec3::new(1.0, 0.85, 0.65),
    power: 10.0,
    reach: 10.0,
    by_day: false,
    bulb: 0.03,
    clearance: 0.05,
    outer: 0.0,
    inner: 0.0,
});

pub struct Clock {
    pub delta: f32,
    pub time: f32,
    pub step: u32,
}
resource!(Clock {
    delta: 1.0 / 60.0,
    time: 0.0,
    step: 0
});

pub struct Baked {
    pub size: Vec3,
    pub cell: f32,
}
part!(Baked {
    size: Vec3::new(12.0, 5.0, 12.0),
    cell: 0.0
});

pub struct Weather {
    pub hour: f32,
    pub clouds: f32,
    pub mist: f32,
    pub rain: f32,
    pub snow: f32,
    pub wind: f32,
    pub wind_turn: f32,
    pub snowfall: f32,
    pub wetness: f32,
    pub aurora: f32,
    pub autumn: f32,
    pub rainbow: f32,
}
resource!(Weather {
    hour: 10.0,
    clouds: 0.25,
    mist: 0.1,
    rain: 0.0,
    snow: 0.0,
    wind: 0.3,
    wind_turn: 0.0,
    snowfall: -1.0,
    wetness: -1.0,
    aurora: 0.0,
    autumn: 0.0,
    rainbow: 0.0
});

pub struct Scan {
    pub file: String,
    pub opacity: f32,
    pub brightness: f32,
}
part!(Scan {
    file: String::new(),
    opacity: 1.0,
    brightness: 1.0
});

pub struct Screen {
    pub file: String,
    pub watches: String,
    pub span: f32,
    pub detail: u32,
    pub opacity: f32,
    pub playing: bool,
    pub again: bool,
    pub at: f32,
}
part!(Screen {
    file: String::new(),
    watches: String::new(),
    span: 3.2,
    detail: 360,
    opacity: 1.0,
    playing: true,
    again: true,
    at: 0.0
});

pub struct Picture {
    pub sky: String,
    pub sky_turn: f32,
    pub sky_light: f32,
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub warmth: f32,
    pub tint: f32,
    pub vignette: f32,
    pub occlusion: f32,
    pub softness: f32,
    pub shafts: f32,
    pub blur: f32,
    pub snow_material: String,
}
resource!(Picture {
    sky: String::new(),
    sky_turn: 0.0,
    sky_light: 1.0,
    exposure: 1.0,
    contrast: 1.0,
    saturation: 1.0,
    warmth: 0.0,
    tint: 0.0,
    vignette: 1.0,
    occlusion: 0.0,
    softness: 0.0,
    shafts: 0.0,
    blur: 0.0,
    snow_material: String::new(),
});

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Motion {
    Fixed,
    Free,
    Carried,
}
reflect!(
    enum Motion {
        Fixed,
        Free,
        Carried,
    }
);

pub struct Body {
    pub motion: Motion,
    pub density: f32,
    pub mass: f32,
    pub friction: f32,
    pub bounce: f32,
    pub drag: f32,
    pub spin_drag: f32,
    pub buoyancy: f32,
    pub asleep: bool,
    pub upright: bool,
    pub trigger: bool,
    pub one_way: bool,
    pub through: bool,
    pub group: String,
    pub passes: Vec<String>,
    pub velocity: Vec3,
    pub spin: Vec3,
    pub grounded: bool,
}
part!(Body {
    motion: Motion::Free,
    density: 1.0,
    mass: 0.0,
    friction: 0.6,
    bounce: 0.1,
    drag: 0.05,
    spin_drag: -1.0,
    buoyancy: 0.0,
    asleep: false,
    upright: false,
    trigger: false,
    one_way: false,
    through: false,
    group: String::new(),
    passes: Vec::new(),
    velocity: Vec3::ZERO,
    spin: Vec3::ZERO,
    grounded: false,
});

pub struct Sound {
    pub file: String,
    pub volume: f32,
    pub pace: f32,
    pub reach: f32,
    pub again: bool,
    pub music: bool,
    pub speech: bool,
    pub playing: bool,
    pub at: f32,
}
part!(Sound {
    file: String::new(),
    volume: 1.0,
    pace: 1.0,
    reach: 20.0,
    again: false,
    music: false,
    speech: false,
    playing: false,
    at: 0.0,
});

impl Sound {
    pub fn start(&mut self) {
        self.playing = true;
        self.at = 0.0;
    }
}

pub struct Gravity {
    pub pull: Vec3,
    pub water_level: f32,
}
resource!(Gravity {
    pull: Vec3::new(0.0, -9.81, 0.0),
    water_level: 0.0,
});

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Touch {
    pub first: Entity,
    pub second: Entity,
    pub speed: f32,
}
reflect!(struct Touch { first, second, speed });

impl Touch {
    pub fn other(&self, own: Entity) -> Option<Entity> {
        if self.first == own {
            Some(self.second)
        } else {
            (self.second == own).then_some(self.first)
        }
    }
}

pub struct Touches {
    pub list: Vec<Touch>,
    pub ended: Vec<Touch>,
}
resource!(Touches {
    list: Vec::new(),
    ended: Vec::new()
});

pub fn name_of_scene(name: &str) -> &str {
    match name.strip_suffix(".scene.json") {
        Some(file) => file.strip_prefix("scenes/").unwrap_or(file),
        None => name,
    }
}

pub struct Level {
    pub name: String,
    pub next: String,
    pub quit: bool,
    pub title: String,
    pub along: String,
    pub given: String,
}
resource!(Level {
    name: String::new(),
    next: String::new(),
    quit: false,
    title: String::new(),
    along: String::new(),
    given: String::new(),
});

impl Level {
    pub fn go(&mut self, name: &str) {
        self.go_with(name, "");
    }

    pub fn go_with(&mut self, name: &str, data: &str) {
        name_of_scene(name).clone_into(&mut self.next);
        data.clone_into(&mut self.along);
    }
}

pub type Color = [u8; 4];

pub struct Theme;

impl Theme {
    pub const GROUND: Color = [20, 21, 25, 255];
    pub const PANEL: Color = [27, 29, 34, 255];
    pub const RAISED: Color = [38, 41, 48, 255];
    pub const HOVER: Color = [50, 54, 63, 255];
    pub const FIELD: Color = [18, 19, 23, 255];
    pub const EDGE: Color = [46, 49, 57, 255];
    pub const TEXT: Color = [226, 228, 233, 255];
    pub const SOFT: Color = [150, 155, 166, 255];
    pub const FAINT: Color = [98, 103, 114, 255];
    pub const ACCENT: Color = [255, 122, 48, 255];
    pub const LIVE: Color = [74, 201, 142, 255];
    pub const BAD: Color = [240, 86, 86, 255];
    pub const WARN: Color = [238, 184, 70, 255];
    pub const AXES: [Color; 3] = [[238, 82, 92, 255], [120, 206, 92, 255], [78, 146, 255, 255]];
    pub const SIZE: f32 = 14.0;
    pub const SMALL: f32 = 12.0;
    pub const ROW: f32 = 28.0;
    pub const RADIUS: f32 = 6.0;
}

pub fn with_alpha([red, green, blue, _]: Color, alpha: u8) -> Color {
    [red, green, blue, alpha]
}

pub fn mix(from: Color, to: Color, part: f32) -> Color {
    std::array::from_fn(|index| {
        let (a, b) = (f32::from(from[index]), f32::from(to[index]));
        (a + (b - a) * part.clamp(0.0, 1.0)).round() as u8
    })
}

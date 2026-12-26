use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

pub type Color = [u8; 4];

struct Palette {
    name: &'static str,
    light: bool,
    ground: Color,
    panel: Color,
    raised: Color,
    hover: Color,
    field: Color,
    edge: Color,
    text: Color,
    soft: Color,
    faint: Color,
}

const fn solid(red: u8, green: u8, blue: u8) -> Color {
    [red, green, blue, 255]
}

const PALETTES: [Palette; 8] = [
    Palette {
        name: "dark",
        light: false,
        ground: solid(20, 21, 25),
        panel: solid(27, 29, 34),
        raised: solid(38, 41, 48),
        hover: solid(50, 54, 63),
        field: solid(18, 19, 23),
        edge: solid(46, 49, 57),
        text: solid(226, 228, 233),
        soft: solid(150, 155, 166),
        faint: solid(98, 103, 114),
    },
    Palette {
        name: "graphite",
        light: false,
        ground: solid(28, 28, 28),
        panel: solid(37, 37, 38),
        raised: solid(51, 51, 54),
        hover: solid(65, 65, 69),
        field: solid(24, 24, 25),
        edge: solid(60, 60, 64),
        text: solid(224, 224, 224),
        soft: solid(162, 162, 164),
        faint: solid(114, 114, 117),
    },
    Palette {
        name: "midnight",
        light: false,
        ground: solid(7, 8, 11),
        panel: solid(13, 14, 19),
        raised: solid(25, 27, 35),
        hover: solid(39, 42, 53),
        field: solid(4, 5, 8),
        edge: solid(34, 37, 47),
        text: solid(222, 225, 234),
        soft: solid(143, 149, 164),
        faint: solid(93, 99, 114),
    },
    Palette {
        name: "ocean",
        light: false,
        ground: solid(15, 24, 35),
        panel: solid(20, 31, 45),
        raised: solid(31, 46, 64),
        hover: solid(43, 62, 84),
        field: solid(12, 20, 30),
        edge: solid(40, 58, 78),
        text: solid(220, 231, 242),
        soft: solid(143, 165, 188),
        faint: solid(94, 117, 141),
    },
    Palette {
        name: "coffee",
        light: false,
        ground: solid(33, 27, 24),
        panel: solid(41, 34, 30),
        raised: solid(56, 47, 42),
        hover: solid(72, 61, 55),
        field: solid(28, 23, 20),
        edge: solid(66, 56, 50),
        text: solid(238, 228, 216),
        soft: solid(178, 163, 149),
        faint: solid(127, 113, 101),
    },
    Palette {
        name: "light",
        light: true,
        ground: solid(220, 223, 230),
        panel: solid(243, 244, 247),
        raised: solid(227, 230, 236),
        hover: solid(208, 213, 222),
        field: solid(255, 255, 255),
        edge: solid(203, 207, 216),
        text: solid(30, 33, 40),
        soft: solid(80, 86, 99),
        faint: solid(114, 120, 134),
    },
    Palette {
        name: "paper",
        light: true,
        ground: solid(226, 217, 200),
        panel: solid(246, 239, 226),
        raised: solid(233, 224, 207),
        hover: solid(217, 206, 186),
        field: solid(253, 249, 241),
        edge: solid(210, 199, 179),
        text: solid(56, 45, 34),
        soft: solid(101, 86, 69),
        faint: solid(136, 120, 100),
    },
    Palette {
        name: "contrast",
        light: false,
        ground: solid(0, 0, 0),
        panel: solid(0, 0, 0),
        raised: solid(30, 30, 30),
        hover: solid(66, 66, 66),
        field: solid(0, 0, 0),
        edge: solid(150, 150, 150),
        text: solid(255, 255, 255),
        soft: solid(226, 226, 226),
        faint: solid(190, 190, 190),
    },
];

pub const ACCENTS: [(&str, Color); 8] = [
    ("orange", solid(255, 122, 48)),
    ("yellow", solid(236, 178, 44)),
    ("green", solid(92, 190, 96)),
    ("teal", solid(38, 186, 176)),
    ("blue", solid(78, 146, 255)),
    ("violet", solid(156, 122, 255)),
    ("pink", solid(240, 104, 164)),
    ("red", solid(238, 92, 92)),
];

static CHOSEN: AtomicUsize = AtomicUsize::new(0);
static ACCENT: AtomicU32 = AtomicU32::new(u32::from_le_bytes(ACCENTS[0].1));

pub struct Theme;

fn palette() -> &'static Palette {
    &PALETTES[CHOSEN.load(Ordering::Relaxed) % PALETTES.len()]
}

fn brightness([red, green, blue, _]: Color) -> f32 {
    let part = |side: u8| (f32::from(side) / 255.0).powf(2.2);
    0.2126 * part(red) + 0.7152 * part(green) + 0.0722 * part(blue)
}

impl Theme {
    pub const AXES: [Color; 3] = [[238, 82, 92, 255], [120, 206, 92, 255], [78, 146, 255, 255]];
    pub const SIZE: f32 = 14.0;
    pub const SMALL: f32 = 12.0;
    pub const ROW: f32 = 28.0;
    pub const RADIUS: f32 = 6.0;

    pub fn names() -> impl Iterator<Item = &'static str> {
        PALETTES.iter().map(|palette| palette.name)
    }

    pub fn sample(name: &str) -> [Color; 3] {
        let found = PALETTES.iter().find(|palette| palette.name == name);
        let found = found.unwrap_or(&PALETTES[0]);
        [found.panel, found.raised, found.text]
    }

    pub fn choose(name: &str, accent: &str) {
        let place = PALETTES.iter().position(|palette| palette.name == name);
        let place = place.unwrap_or(0);
        let own = ACCENTS.iter().find(|(own, _)| *own == accent);
        let own = own.map_or(ACCENTS[0].1, |(_, color)| *color);
        let own = if PALETTES[place].light {
            mix(own, [0, 0, 0, 255], 0.18)
        } else {
            own
        };
        CHOSEN.store(place, Ordering::Relaxed);
        ACCENT.store(u32::from_le_bytes(own), Ordering::Relaxed);
    }

    pub fn ground() -> Color {
        palette().ground
    }

    pub fn panel() -> Color {
        palette().panel
    }

    pub fn raised() -> Color {
        palette().raised
    }

    pub fn hover() -> Color {
        palette().hover
    }

    pub fn field() -> Color {
        palette().field
    }

    pub fn edge() -> Color {
        palette().edge
    }

    pub fn text() -> Color {
        palette().text
    }

    pub fn soft() -> Color {
        palette().soft
    }

    pub fn faint() -> Color {
        palette().faint
    }

    pub fn accent() -> Color {
        ACCENT.load(Ordering::Relaxed).to_le_bytes()
    }

    pub fn live() -> Color {
        Self::tint([74, 201, 142, 255])
    }

    pub fn bad() -> Color {
        Self::tint([240, 86, 86, 255])
    }

    pub fn warn() -> Color {
        Self::tint([238, 184, 70, 255])
    }

    pub fn tint(color: Color) -> Color {
        if palette().light {
            let part = 0.2 + 0.45 * brightness(color);
            with_alpha(mix(color, [0, 0, 0, 255], part), color[3])
        } else {
            color
        }
    }

    pub fn on(ground: Color) -> Color {
        if brightness(ground) > 0.22 {
            [20, 14, 10, 255]
        } else {
            [255; 4]
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(one: Color, two: Color) -> f32 {
        let (one, two) = (brightness(one) + 0.05, brightness(two) + 0.05);
        one.max(two) / one.min(two)
    }

    #[test]
    fn words_can_be_read_in_every_theme() {
        for own in &PALETTES {
            for ground in [own.panel, own.raised, own.field, own.ground] {
                assert!(contrast(own.text, ground) > 7.0, "{} text", own.name);
                assert!(contrast(own.soft, ground) > 4.5, "{} soft", own.name);
            }
            assert!(contrast(own.faint, own.panel) > 2.7, "{} faint", own.name);
        }
        for (name, color) in ACCENTS {
            assert!(contrast(Theme::on(color), color) > 4.5, "{name}");
        }
    }
}

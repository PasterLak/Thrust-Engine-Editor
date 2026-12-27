mod picker;
mod row;

pub use picker::{Picker, show};
pub use row::row;

use thrust_ui::Color;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Form {
    #[default]
    Bytes,
    Parts,
    Hsv,
    Hex,
}

impl Form {
    pub const ALL: [(Self, &'static str, &'static str); 4] = [
        (Self::Bytes, "bytes", "0–255"),
        (Self::Parts, "parts", "0–1"),
        (Self::Hsv, "hsv", "HSV"),
        (Self::Hex, "hex", "Hex"),
    ];

    pub fn of(name: &str) -> Self {
        let found = Self::ALL.iter().find(|(_, known, _)| *known == name);
        found.map_or(Self::Bytes, |(form, ..)| *form)
    }

    pub fn show(self, color: [f32; 3]) -> [f64; 3] {
        match self {
            Self::Bytes | Self::Hex => color.map(|side| f64::from(side * 255.0).round()),
            Self::Parts => color.map(|side| (f64::from(side) * 1000.0).round() / 1000.0),
            Self::Hsv => {
                let [hue, depth, light] = from_rgb(color);
                [hue * 360.0, depth * 100.0, light * 100.0].map(|side| f64::from(side).round())
            }
        }
    }

    pub fn read(self, sides: [f64; 3]) -> [f32; 3] {
        let [a, b, c] = sides.map(|side| side.max(0.0) as f32);
        match self {
            Self::Bytes | Self::Hex => [a, b, c].map(|side| side / 255.0),
            Self::Parts => [a, b, c],
            Self::Hsv => to_rgb((a / 360.0).min(1.0) % 1.0, (b / 100.0).min(1.0), c / 100.0),
        }
    }

    pub fn names(self) -> [&'static str; 3] {
        if self == Self::Hsv {
            ["H", "S", "V"]
        } else {
            ["R", "G", "B"]
        }
    }

    pub fn most(self) -> [f64; 3] {
        match self {
            Self::Bytes | Self::Hex => [255.0; 3],
            Self::Parts => [1.0; 3],
            Self::Hsv => [360.0, 100.0, 100.0],
        }
    }

    pub fn step(self) -> f64 {
        if self == Self::Parts { 0.004 } else { 0.5 }
    }
}

pub fn to_rgb(hue: f32, depth: f32, light: f32) -> [f32; 3] {
    [5.0, 3.0, 1.0].map(|shift: f32| {
        let place = (shift + hue * 6.0) % 6.0;
        light * (1.0 - depth * place.min(4.0 - place).clamp(0.0, 1.0))
    })
}

pub fn from_rgb([red, green, blue]: [f32; 3]) -> [f32; 3] {
    let (high, low) = (red.max(green).max(blue), red.min(green).min(blue));
    let wide = high - low;
    let hue = if wide <= 0.0 {
        0.0
    } else if high == red {
        ((green - blue) / wide).rem_euclid(6.0)
    } else if high == green {
        (blue - red) / wide + 2.0
    } else {
        (red - green) / wide + 4.0
    };
    [hue / 6.0, if high > 0.0 { wide / high } else { 0.0 }, high]
}

pub fn ink(color: [f32; 3]) -> Color {
    let [red, green, blue] = color.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8);
    [red, green, blue, 255]
}

pub fn neat(color: [f32; 3]) -> [f64; 3] {
    color.map(|side| (f64::from(side) * 10_000.0).round() / 10_000.0)
}

pub fn hex(color: [f32; 3], alpha: Option<f32>) -> String {
    let [red, green, blue, _] = ink(color);
    let own = format!("#{red:02x}{green:02x}{blue:02x}");
    match alpha {
        Some(alpha) => format!("{own}{:02x}", (alpha.clamp(0.0, 1.0) * 255.0).round() as u8),
        None => own,
    }
}

pub fn read_hex(text: &str) -> Option<([f32; 3], Option<f32>)> {
    let text = text.trim();
    let digits = text.trim_start_matches('#');
    if digits.chars().all(|letter| letter.is_ascii_hexdigit()) {
        let wide = match digits.len() {
            3 | 4 => 1,
            6 | 8 => 2,
            _ => return None,
        };
        let side = |index: usize| {
            let part = digits.get(index * wide..(index + 1) * wide)?;
            let number = u8::from_str_radix(part, 16).ok()?;
            Some(f32::from(if wide == 1 { number * 17 } else { number }) / 255.0)
        };
        return Some(([side(0)?, side(1)?, side(2)?], side(3)));
    }
    let inner = text.trim_start_matches(|letter: char| !letter.is_ascii_digit());
    let numbers = inner.split(|letter: char| !(letter.is_ascii_digit() || letter == '.'));
    let numbers: Vec<f32> = numbers.filter_map(|word| word.parse().ok()).collect();
    let [red, green, blue, rest @ ..] = &numbers[..] else {
        return None;
    };
    let whole = [*red, *green, *blue].iter().any(|side| *side > 1.0) || text.starts_with("rgb");
    let share = if whole { 255.0 } else { 1.0 };
    let alpha = rest
        .first()
        .map(|side| if *side > 1.0 { side / 255.0 } else { *side });
    Some(([red / share, green / share, blue / share], alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(one: [f32; 3], two: [f32; 3]) -> bool {
        (0..3).all(|side| (one[side] - two[side]).abs() < 1e-3)
    }

    #[test]
    fn colors_survive_the_way_to_hue_and_back() {
        for color in [[0.0; 3], [1.0, 0.0, 0.5], [0.95, 0.42, 0.12], [0.45; 3]] {
            let [hue, depth, light] = from_rgb(color);
            assert!(near(color, to_rgb(hue, depth, light)), "{color:?}");
        }
    }

    #[test]
    fn every_byte_is_kept_exactly() {
        for byte in 0..=255u8 {
            let color = Form::Bytes.read([f64::from(byte); 3]);
            let kept = neat(color).map(|side| side as f32);
            assert_eq!(Form::Bytes.show(kept), [f64::from(byte); 3]);
        }
    }

    #[test]
    fn colors_are_read_as_people_write_them() {
        let orange = [1.0, 128.0 / 255.0, 0.0];
        for text in ["#ff8000", "FF8000", "rgb(255, 128, 0)", "255 128 0"] {
            assert!(near(read_hex(text).unwrap().0, orange), "{text}");
        }
        assert_eq!(read_hex("#ff800080").unwrap().1, Some(128.0 / 255.0));
        assert_eq!(read_hex("#f80").unwrap().0, [1.0, 136.0 / 255.0, 0.0]);
        assert!(near(read_hex("0.5, 0.2, 1").unwrap().0, [0.5, 0.2, 1.0]));
        assert!(read_hex("#ff80").unwrap().1.is_some() && read_hex("no").is_none());
        assert_eq!(hex(orange, Some(1.0)), "#ff8000ff");
    }
}

use crate::tongue::Tongue;
use thrust_ui::{Color, Rect, Ui};

const SMALL: f32 = 40.0;

fn sign(tongue: Tongue) -> ([&'static str; 2], Color) {
    match tongue {
        Tongue::Rust => (["Rust", "Rs"], [214, 112, 62, 255]),
        Tongue::Sharp => (["C#", "C#"], [142, 92, 206, 255]),
        Tongue::Blocks => (["Blocks", "Bl"], [226, 158, 44, 255]),
        Tongue::Lua => (["Lua", "Lu"], [72, 104, 220, 255]),
        Tongue::Thrust => (["Thrust", "Th"], [224, 78, 58, 255]),
        Tongue::Shader => (["GLSL", "Gl"], [52, 156, 148, 255]),
        Tongue::Rules => (["Rules", "Ru"], [86, 156, 74, 255]),
        Tongue::Minds => (["Mind", "Mi"], [196, 82, 150, 255]),
    }
}

pub fn draw(ui: &mut Ui, tongue: Tongue, place: Rect) {
    let ([whole, short], color) = sign(tongue);
    let small = place.w < SMALL;
    let tile = if small {
        place
    } else {
        let [x, y] = place.center();
        let (wide, high) = (place.w * 0.86, place.w * 0.5);
        Rect::new(x - wide * 0.5, y - high * 0.5, wide, high)
    };
    let word = if small { short } else { whole };
    let size = if small { 11.0 } else { place.w * 0.21 };
    ui.draw.fill(tile, if small { 4.0 } else { 7.0 }, color);
    ui.draw.label(tile, word, size, [255, 255, 255, 255], 0.5);
}

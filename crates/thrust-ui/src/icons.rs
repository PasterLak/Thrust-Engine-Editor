use crate::rect::Rect;
use crate::theme::Color;
use crate::ui::Ui;

macro_rules! icons {
    ($($name:ident: $shape:literal),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Icon {
            $($name),+
        }

        impl Icon {
            pub const ALL: &'static [Self] = &[$(Self::$name),+];

            fn shape(self) -> &'static str {
                match self {
                    $(Self::$name => $shape),+
                }
            }
        }
    };
}

icons! {
    Play: "t 6 3 21 12 6 21",
    Pause: "f 5 4 5 16;f 14 4 5 16",
    Step: "t 4 4 15 12 4 20;f 16 4 4 16",
    Stop: "f 5 5 14 14",
    Plus: "p 12 4 12 20;p 4 12 20 12",
    Cross: "p 6 6 18 18;p 18 6 6 18",
    Down: "p 5 9 12 16 19 9",
    Up: "p 5 15 12 8 19 15",
    Right: "p 9 5 16 12 9 19",
    Left: "p 15 5 8 12 15 19",
    Key: "p 1 12 6 12;p 12 5.5 18.5 12 12 18.5 5.5 12 12 5.5;p 18 12 23 12",
    Box: "p 12 2 21 7 12 12 3 7 12 2;p 3 7 3 17 12 22 21 17 21 7;p 12 12 12 22",
    Ball: "o 12 12 10;p 2 12 6 14.5 12 15.5 18 14.5 22 12",
    Cylinder: "p 4 6 7 4 12 3 17 4 20 6 17 8 12 9 7 8 4 6 4 18 7 20 12 21 17 20 20 18 20 6",
    Cone: "p 12 2 21 18 17 20.5 12 21.5 7 20.5 3 18 12 2;p 3 18 7 16 12 15.5 17 16 21 18",
    Plane: "p 1 14 10 6 23 10 14 19 1 14",
    Lamp: "o 12 9 7;p 9 18.5 15 18.5;p 10 22 14 22",
    Camera: "b 1 6 15 12;p 16 11 23 7 23 17 16 13",
    Code: "p 7 6 2 12 7 18;p 17 6 22 12 17 18;p 14 4 10 20",
    Rust: "o 12 12 7.5;p 12 1 12 4.5;p 12 19.5 12 23;p 1 12 4.5 12;p 19.5 12 23 12;p 4.2 4.2 6.7 6.7;p 17.3 17.3 19.8 19.8;p 4.2 19.8 6.7 17.3;p 17.3 6.7 19.8 4.2;p 10 15.5 10 8.5 13.5 8.5 14.5 10.3 13.5 12 10 12;p 12.5 12 14.8 15.5",
    Sharp: "p 10 8 8 6 5 6 2.5 9 2.5 15 5 18 8 18 10 16;p 16 5.5 14.5 18.5;p 20.5 5.5 19 18.5;p 12.5 10 22.5 10;p 12 14.5 22 14.5",
    Lua: "o 10.5 13.5 8.5;o 13.5 10.5 2.5;d 20.8 3.4 2.4",
    Thrust: "p 12 1.5 16.5 7 16.5 14.5 7.5 14.5 7.5 7 12 1.5;p 7.5 10 3.5 14.5 3.5 18 7.5 14.5;p 16.5 10 20.5 14.5 20.5 18 16.5 14.5;p 9.5 17 12 22.5 14.5 17;d 12 8.5 1.6",
    Shade: "o 12 12 10;p 12 2 12 22;p 12 7 20.5 7;p 12 12 22 12;p 12 17 20.5 17",
    Rule: "d 4.5 8 2.3;d 4.5 16 2.3;p 11 12 22 12",
    Blocks: "b 2 3 13 7;b 6 10 16 6;b 2 16 11 6;d 6 6.5 1.2",
    Button: "b 2 6 20 12;p 7 12 17 12",
    Bar: "b 1 8 22 8;f 4 11 9 2",
    Person: "o 12 5.5 3.5;p 12 9 12 15;p 5 11 12 10.5 19 11;p 7 22 12 15 17 22",
    Search: "o 10 10 7;p 15 15 22 22",
    Dot: "d 12 12 4.5",
    Sound: "p 3 9 7 9 13 4 13 20 7 15 3 15 3 9;p 16.5 9 17.5 12 16.5 15;p 20 6 22 12 20 18",
    Picture: "b 2 3 20 18;d 8 9 2;p 2 18 9 12 13 16 16 13 22 18",
    Stack: "p 12 2 22 7.5 12 13 2 7.5 12 2;p 2 12 12 17.5 22 12;p 2 16.5 12 22 22 16.5",
    Wheel: "o 12 12 10;o 12 12 3.5;p 12 2 12 8.5;p 12 15.5 12 22;p 2 12 8.5 12;p 15.5 12 22 12",
    Eye: "p 1 12 6 6.5 12 5 18 6.5 23 12 18 17.5 12 19 6 17.5 1 12;o 12 12 3.5",
    Grid: "b 3 3 18 18;p 3 9 21 9;p 3 15 21 15;p 9 3 9 21;p 15 3 15 21",
    Magnet: "p 4 3 4 13 7 18.5 12 20.5 17 18.5 20 13 20 3 15 3 15 13 12 15.5 9 13 9 3 4 3;p 4 8 9 8;p 15 8 20 8",
    Film: "b 2 3 20 18;p 7 3 7 21;p 17 3 17 21;p 2 9 7 9;p 2 15 7 15;p 17 9 22 9;p 17 15 22 15",
    Folder: "p 2 20 2 4 9 4 12 7.5 22 7.5 22 20 2 20",
    Save: "p 3 3 16 3 21 8 21 21 3 21 3 3;p 7 3 7 9 15 9 15 3;p 6 21 6 13 18 13 18 21",
    Undo: "p 8 4 3 9 8 14;p 3 9 15 9 20 11 21.5 15 20 19 15 21 8 21",
    Redo: "p 16 4 21 9 16 14;p 21 9 9 9 4 11 2.5 15 4 19 9 21 16 21",
    Gear: "o 12 12 3;o 12 12 7.5;p 12 1 12 4.5;p 12 19.5 12 23;p 1 12 4.5 12;p 19.5 12 23 12;p 4.2 4.2 6.7 6.7;p 17.3 17.3 19.8 19.8;p 4.2 19.8 6.7 17.3;p 17.3 6.7 19.8 4.2",
    Sliders: "p 3 6 21 6;p 3 12 21 12;p 3 18 21 18;d 8 6 3;d 16 12 3;d 10 18 3",
    Export: "p 12 2 12 15;p 6.5 7.5 12 2 17.5 7.5;p 3 13 3 21 21 21 21 13",
    Copy: "b 8 8 14 14;p 5 16 2 16 2 2 16 2 16 5",
    Cut: "o 6 18 3;o 18 18 3;p 8 15.5 17 3;p 16 15.5 7 3",
    LineLeft: "p 3 2 3 22;f 6 5 14 5;f 6 14 9 5",
    LineCenter: "p 12 2 12 22;f 4 5 16 5;f 7 14 10 5",
    LineRight: "p 21 2 21 22;f 4 5 14 5;f 9 14 9 5",
    LineTop: "p 2 3 22 3;f 5 6 5 14;f 14 6 5 9",
    LineMiddle: "p 2 12 22 12;f 5 4 5 16;f 14 7 5 10",
    LineBottom: "p 2 21 22 21;f 5 4 5 14;f 14 9 5 9",
    Front: "b 3 3 12 12;f 8 8 13 13",
    Behind: "f 3 3 12 12;b 9 9 12 12",
    Paste: "b 4 4 16 18;f 8 2 8 5;p 8 12 16 12;p 8 16 16 16",
    Twin: "b 8 8 14 14;p 5 16 2 16 2 2 16 2 16 5;p 15 11.5 15 18.5;p 11.5 15 18.5 15",
    Trash: "p 3 6 21 6;p 8 6 8 2 16 2 16 6;p 5 6 6 22 18 22 19 6;p 10 10 10 18;p 14 10 14 18",
    Pen: "p 3 21 4 15.5 16 3.5 20.5 8 8.5 20 3 21;p 13 6.5 17.5 11",
    Goggles: "p 3 7 21 7 22 17 15 17 12 14 9 17 2 17 3 7;d 7.5 11.5 1.8;d 16.5 11.5 1.8",
    List: "d 4 6 1.4;p 8 6 21 6;d 4 12 1.4;p 8 12 21 12;d 4 18 1.4;p 8 18 21 18",
    Windows: "p 3 5 10.5 4 10.5 11.3 3 11.3 3 5;p 13 3.6 21.5 2.4 21.5 11.3 13 11.3 13 3.6;p 3 13.2 10.5 13.2 10.5 20.4 3 19.4 3 13.2;p 13 13.2 21.5 13.2 21.5 22 13 20.8 13 13.2",
    Linux: "p 8.6 8 8.4 5 9.8 2.7 12 2 14.2 2.7 15.6 5 15.4 8 17.4 11 19 14.6 18.8 18 16 20.6 8 20.6 5.2 18 5 14.6 6.6 11 8.6 8;d 10.4 6 1.1;d 13.6 6 1.1;p 10.2 8.4 12 10 13.8 8.4;p 9.4 12.5 8.4 16 9.6 19 12 20 14.4 19 15.6 16 14.6 12.5;p 3.4 21.8 9.6 21.8;p 14.4 21.8 20.6 21.8",
    Apple: "p 12 7.6 9.6 6.6 7 6.8 4.6 8.6 3.6 11.6 4 15.2 5.6 18.8 7.8 21.4 9.6 21.8 12 21 14.4 21.8 16.2 21.4 18.4 18.9 19.6 16.2 17.6 14.6 16.8 12.2 17.4 9.8 19 8.4 17 6.9 14.4 6.6 12 7.6;p 12 5.4 12.4 3.2 14 1.6 15.6 1.2 15.4 3.2 13.9 4.9 12 5.4",
    Android: "p 2 18 2.7 14 4.8 10.8 8 8.8 12 8 16 8.8 19.2 10.8 21.3 14 22 18 2 18;p 7.4 9 5.2 5;p 16.6 9 18.8 5;d 8 14 1.4;d 16 14 1.4",
    Area: "p 3 7 3 3 7 3;p 17 3 21 3 21 7;p 21 17 21 21 17 21;p 7 21 3 21 3 17;f 8 8 16 16",
    Paint: "o 12 12 10;d 7.5 9 1.8;d 12.5 6.5 1.8;d 17 10 1.8;d 7.5 15 1.8",
    Book: "p 12 6 7 3.5 2 4.5 2 19.5 7 18.5 12 21 17 18.5 22 19.5 22 4.5 17 3.5 12 6 12 21",
    Warning: "p 12 2 23 21 1 21 12 2;p 12 9 12 14;d 12 17.5 1.3",
    Check: "p 3 12 9.5 19 21 5",
    Target: "o 12 12 6;d 12 12 1.8;p 12 1 12 6;p 12 18 12 23;p 1 12 6 12;p 18 12 23 12",
    Move: "p 12 2 12 22;p 2 12 22 12;p 9 5 12 2 15 5;p 9 19 12 22 15 19;p 5 9 2 12 5 15;p 19 9 22 12 19 15",
    Link: "b 1 8 11 8;b 12 8 11 8;p 8 12 16 12",
    Weight: "p 7 9 17 9 21 22 3 22 7 9;o 12 5.5 3.5",
    Sun: "o 12 12 5;p 12 1 12 4;p 12 20 12 23;p 1 12 4 12;p 20 12 23 12;p 4.2 4.2 6.3 6.3;p 17.7 17.7 19.8 19.8;p 4.2 19.8 6.3 17.7;p 17.7 6.3 19.8 4.2",
    Globe: "o 12 12 10;p 2 12 22 12;p 12 2 8 7 8 17 12 22 16 17 16 7 12 2",
    Hammer: "p 3 21 12.5 11.5;p 9 6 14 2 22 10 17.5 14.5 9 6",
    Clock: "o 12 12 10;p 12 6 12 12 16.5 14.5",
    Chart: "p 2 2 2 22 22 22;p 5 17 10 10 14 14 21 4",
    Pin: "p 12 23 6 14 5 9 7 4.5 12 2 17 4.5 19 9 18 14 12 23;o 12 9 2.8",
    Floor: "p 12 2 12 16;p 6 10 12 16 18 10;p 3 21 21 21",
    Rows: "b 2 2 8 8;b 14 2 8 8;b 2 14 8 8;b 14 14 8 8",
    Command: "p 3 5 10 12 3 19;p 12 19 21 19",
    Leave: "p 10 3 3 3 3 21 10 21;p 15 7 20 12 15 17;p 20 12 8 12",
    Child: "p 5 2 5 16 19 16;p 14 11 19 16 14 21",
    Tag: "p 2 12 2 2 12 2 22 12.5 12.5 22 2 12;d 7 7 1.8",
    Keep: "p 5 2 19 2 19 22 12 16.5 5 22 5 2",
    Flag: "p 4 22 4 3 20 3 16 8.5 20 14 4 14",
    Wide: "p 9 3 3 3 3 9;p 15 3 21 3 21 9;p 9 21 3 21 3 15;p 15 21 21 21 21 15",
    Spark: "p 12 2 14.5 9.5 22 12 14.5 14.5 12 22 9.5 14.5 2 12 9.5 9.5 12 2",
    Door: "p 5 22 5 2 19 2 19 22;p 2 22 22 22;d 15.5 12 1.4",
}

impl Ui {
    pub fn icon(&mut self, icon: Icon, [x, y]: [f32; 2], size: f32, color: Color) {
        let unit = size * 1.15 / 24.0;
        let width = (size * 0.1).clamp(1.2, 2.6);
        let draw = &mut self.draw;
        for piece in icon.shape().split(';') {
            let mut numbers = [0.0f32; 48];
            let mut count = 0;
            for word in piece.split_ascii_whitespace().skip(1) {
                if let (Ok(number), Some(slot)) = (word.parse(), numbers.get_mut(count)) {
                    *slot = number;
                    count += 1;
                }
            }
            let place = |index: usize| {
                [
                    x + (numbers[index] - 12.0) * unit,
                    y + (numbers[index + 1] - 12.0) * unit,
                ]
            };
            let rect = |[left, top]: [f32; 2]| Rect::new(left, top, numbers[2] * unit, numbers[3] * unit);
            match piece.as_bytes().first() {
                Some(b'p') => {
                    for index in (0..count.saturating_sub(3)).step_by(2) {
                        draw.line(place(index), place(index + 2), width, color);
                    }
                }
                Some(b't') => draw.triangle([place(0), place(2), place(4)], color),
                Some(b'f') => draw.fill(rect(place(0)), 1.0, color),
                Some(b'b') => draw.frame(rect(place(0)), unit * 3.0, width, color),
                Some(b'd') => draw.dot(place(0), numbers[2] * unit, color),
                Some(b'o') => {
                    let radius = numbers[2] * unit + width * 0.5;
                    let [x, y] = place(0);
                    let ring = Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0);
                    draw.frame(ring, radius, width, color);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_well_formed() {
        for icon in Icon::ALL {
            for piece in icon.shape().split(';') {
                let mut words = piece.split_ascii_whitespace();
                let kind = words.next().unwrap();
                let numbers: Vec<f32> = words.map(|word| word.parse().unwrap()).collect();
                let fits = match kind {
                    "p" => numbers.len() >= 4 && numbers.len().is_multiple_of(2) && numbers.len() <= 48,
                    "t" => numbers.len() == 6,
                    "f" | "b" => numbers.len() == 4,
                    "d" | "o" => numbers.len() == 3,
                    _ => false,
                };
                assert!(fits, "{icon:?}: {piece}");
                assert!(numbers.iter().all(|number| (0.0..=24.0).contains(number)));
            }
        }
    }
}

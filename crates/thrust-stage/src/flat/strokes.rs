use super::gpu::Mood;
use super::umbra::ANGLES;
use super::{BRIGHT, CIRCLE, Frame, LETTER, PICTURE, PLAIN, Piece, ROUND};
use thrust_core::math::{Vec2, Vec3, vec2};

const MOST: usize = 65_000;
const UNEVEN: f32 = 0.02;
const SMALLEST: f32 = 1e-3;
const CELL: f32 = 8.0;
const ROWS: f32 = 120.0;
const CROWD: f32 = 16_000.0;
const BRIGHTEST: f32 = 1.6;
const TRIANGLE: f32 = 2.0;
const WHOLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Shape {
        radius: f32,
    },
    Picture {
        page: u32,
        source: [f32; 4],
        crisp: bool,
    },
    Oval,
    Corner {
        source: [f32; 4],
    },
    Letter(char),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub middle: Vec2,
    pub half: Vec2,
    pub turn: f32,
    pub color: [u8; 4],
    pub ink: Ink,
}

struct Writer<'a, Crisp> {
    frame: &'a Frame,
    size: Vec2,
    scale: Vec2,
    mood: &'a Mood,
    crisp: Crisp,
    list: Vec<Stroke>,
}

fn bytes(color: [f32; 4]) -> [u8; 4] {
    color.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn upside_down([left, top, right, bottom]: [f32; 4]) -> [f32; 4] {
    [left, bottom, right, top]
}

fn shade(mood: &Mood, lamp: usize, way: Vec2) -> f32 {
    let far = way.length();
    if mood.places[lamp][3] < 0.5 || far < 1e-4 {
        return 1.0;
    }
    let count = ANGLES as f32;
    let at = way.y.atan2(way.x) * count / std::f32::consts::TAU - 0.5;
    let open = |at: f32| {
        let first = at.floor();
        let [one, two] = [first, first + 1.0].map(|column| {
            let column = column.rem_euclid(count) as usize % ANGLES;
            let reach = mood.shade.get(lamp * ANGLES + column);
            reach.is_none_or(|reach| *reach >= far) as u8 as f32
        });
        one + (two - one) * (at - first)
    };
    (0..4).map(|tap| open(at + (tap as f32 - 1.5) * 1.4)).sum::<f32>() * 0.25
}

fn lit(mood: &Mood, spot: Vec2) -> Vec3 {
    let mut sum = Vec3::splat(mood.light);
    for (lamp, (place, color)) in mood.places.iter().zip(&mood.colors).enumerate() {
        let way = spot - vec2(place[0], place[1]);
        let near = (1.0 - way.length() / place[2]).clamp(0.0, 1.0);
        if near > 0.0 {
            sum += Vec3::new(color[0], color[1], color[2]) * near * near * shade(mood, lamp, way);
        }
    }
    sum.min(Vec3::splat(BRIGHTEST))
}

fn seam(opacity: f32) -> f32 {
    let opacity = opacity.clamp(0.01, 1.0);
    (1.0 - (1.0 - opacity).sqrt()) / opacity - 0.5
}

fn moved(corners: [Vec2; 3], inner: u32, seam: f32) -> [Vec2; 3] {
    let middle = (corners[0] + corners[1] + corners[2]) / 3.0;
    let sides = [(1, 2, 0), (0, 2, 1), (0, 1, 2)].map(|(from, to, bit)| {
        let along = (corners[to] - corners[from]).normalize_or(Vec2::X);
        let away = along.perp();
        let away = if away.dot(middle - corners[from]) > 0.0 {
            -away
        } else {
            away
        };
        let shift = if inner >> bit & 1 == 1 { seam } else { 0.0 };
        (corners[from] + away * shift, along)
    });
    let cross = |(one, along): (Vec2, Vec2), (two, other): (Vec2, Vec2)| {
        let share = along.perp_dot(other);
        (share.abs() > 0.05).then(|| one + along * ((two - one).perp_dot(other) / share))
    };
    let found = [(1, 2), (0, 2), (0, 1)].map(|(one, two)| cross(sides[one], sides[two]));
    std::array::from_fn(|index| found[index].unwrap_or(corners[index]))
}

impl<Crisp: Fn(u32) -> bool> Writer<'_, Crisp> {
    fn on_screen(&self, spot: Vec2) -> Vec2 {
        (spot - self.frame.middle) * self.scale + self.size * 0.5
    }

    fn in_world(&self, point: Vec2) -> Vec2 {
        (point - self.size * 0.5) / self.scale + self.frame.middle
    }

    fn tinted(&self, piece: &Piece, point: Vec2) -> [u8; 4] {
        let mut color = piece.quad.color;
        if self.mood.light < 1.0 && piece.quad.place[2] < BRIGHT - 0.5 {
            let light = lit(self.mood, self.in_world(point)).to_array();
            for (part, light) in color.iter_mut().zip(light) {
                *part *= light;
            }
        }
        bytes(color)
    }

    fn is_lit_by_lamps(&self, piece: &Piece) -> bool {
        self.mood.light < 1.0 && !self.mood.places.is_empty() && piece.quad.place[2] < BRIGHT - 0.5
    }

    fn straight(&mut self, piece: &Piece, low: Vec2, high: Vec2, ink: Ink) {
        let snapped = [low.round(), high.round()];
        let [low, high] = if snapped[0].cmplt(snapped[1]).all() {
            snapped
        } else {
            [low, high]
        };
        let shown = [low.max(Vec2::ZERO), high.min(self.size)];
        if !shown[0].cmplt(shown[1]).all() {
            return;
        }
        let [across, down] = if self.is_lit_by_lamps(piece) {
            let side = CELL.max(self.size.y / ROWS) * (1.0 + self.list.len() as f32 / CROWD);
            let side = side.round();
            let cells = |from: f32, to: f32| {
                let (first, last) = ((from / side).floor() as i32, (to / side).ceil() as i32);
                (first..last)
                    .map(|cell| [from.max(cell as f32 * side), to.min((cell + 1) as f32 * side)])
                    .collect::<Vec<_>>()
            };
            [cells(shown[0].x, shown[1].x), cells(shown[0].y, shown[1].y)]
        } else {
            [vec![[low.x, high.x]], vec![[low.y, high.y]]]
        };
        for [top, bottom] in down {
            for [left, right] in &across {
                let (from, to) = (vec2(*left, top), vec2(*right, bottom));
                let ink = match ink {
                    Ink::Picture { page, source, crisp } => {
                        let start = vec2(source[0], source[1]);
                        let whole = vec2(source[2], source[3]) - start;
                        let [one, two] = [from, to].map(|at| start + (at - low) / (high - low) * whole);
                        let source = [one.x, one.y, two.x, two.y];
                        Ink::Picture { page, source, crisp }
                    }
                    other => other,
                };
                let middle = (from + to) * 0.5;
                self.list.push(Stroke {
                    middle,
                    half: (to - from) * 0.5,
                    turn: 0.0,
                    color: self.tinted(piece, middle),
                    ink,
                });
            }
        }
    }

    fn triangle(&mut self, piece: &Piece, [middle, across, up]: [Vec2; 3]) {
        let corners = [middle + up, middle - across - up, middle + across - up];
        let color = self.tinted(piece, (corners[0] + corners[1] + corners[2]) / 3.0);
        let seam = seam(piece.quad.color[3]);
        let corners = moved(corners, piece.quad.place[3] as u32, seam);
        let length = |index: usize| corners[(index + 1) % 3].distance_squared(corners[(index + 2) % 3]);
        let top = (0..3).fold(
            0,
            |best, index| if length(index) > length(best) { index } else { best },
        );
        let [peak, from, to] = [0, 1, 2].map(|step| corners[(top + step) % 3]);
        let along = (to - from).normalize_or(Vec2::X);
        let foot = from + along * (peak - from).dot(along);
        let high = peak.distance(foot);
        if high < SMALLEST {
            return;
        }
        for end in [from, to] {
            let wide = end.distance(foot);
            if wide < SMALLEST {
                continue;
            }
            let along = (end - foot) / wide;
            let start = foot - along * seam;
            let is_below = along.perp().dot(peak - foot) > 0.0;
            self.list.push(Stroke {
                middle: (start + end) * 0.5 + (peak - foot) * 0.5,
                half: vec2(wide + seam, high) * 0.5,
                turn: along.to_angle(),
                color,
                ink: Ink::Corner {
                    source: if is_below { upside_down(WHOLE) } else { WHOLE },
                },
            });
        }
    }

    fn write(&mut self, piece: &Piece) {
        let quad = &piece.quad;
        let across = vec2(quad.axes[0], quad.axes[1]) * self.scale;
        let up = vec2(quad.axes[2], quad.axes[3]) * self.scale;
        let middle = self.on_screen(vec2(quad.place[0], quad.place[1]));
        let is_real = across.is_finite() && up.is_finite() && middle.is_finite();
        let wide = across.length();
        if !is_real || wide < SMALLEST {
            return;
        }
        let along = across / wide;
        let tall = along.perp().dot(-up);
        let half = vec2(wide, tall.abs());
        if half.y < SMALLEST {
            return;
        }
        let kind = (quad.place[2] as u32 & 15) as f32;
        let ink = match kind {
            TRIANGLE => return self.triangle(piece, [middle, across, up]),
            PLAIN => Ink::Shape { radius: 0.0 },
            CIRCLE if (half.x - half.y).abs() > half.max_element() * UNEVEN => Ink::Oval,
            CIRCLE => Ink::Shape { radius: half.x },
            ROUND => Ink::Shape {
                radius: quad.place[3] * self.scale.x,
            },
            PICTURE => Ink::Picture {
                page: piece.page,
                source: if tall < 0.0 {
                    upside_down(quad.source)
                } else {
                    quad.source
                },
                crisp: (self.crisp)(piece.page),
            },
            LETTER => match char::from_u32(quad.source[0] as u32) {
                Some(letter) => Ink::Letter(letter),
                None => return,
            },
            _ => return,
        };
        let is_box = matches!(ink, Ink::Picture { .. }) || ink == Ink::Shape { radius: 0.0 };
        if is_box && along.y.abs() < 1e-4 && along.x > 0.0 {
            return self.straight(piece, middle - half, middle + half, ink);
        }
        self.list.push(Stroke {
            middle,
            half,
            turn: along.to_angle(),
            color: self.tinted(piece, middle),
            ink,
        });
    }
}

pub fn strokes(
    pieces: &[Piece],
    (frame, size): (&Frame, [u32; 2]),
    mood: &Mood,
    back: Option<Vec3>,
    crisp: impl Fn(u32) -> bool,
) -> Vec<Stroke> {
    let size = vec2(size[0] as f32, size[1] as f32);
    let mut writer = Writer {
        frame,
        size,
        scale: size * 0.5 / frame.half * vec2(1.0, -1.0),
        mood,
        crisp,
        list: Vec::with_capacity(pieces.len() + 1),
    };
    if let Some(back) = back {
        writer.list.push(Stroke {
            middle: size * 0.5,
            half: size * 0.5,
            turn: 0.0,
            color: bytes(back.extend(1.0).to_array()),
            ink: Ink::Shape { radius: 0.0 },
        });
    }
    for piece in pieces {
        if writer.list.len() >= MOST {
            break;
        }
        writer.write(piece);
    }
    writer.list
}

#[cfg(test)]
#[path = "strokes/tests.rs"]
mod tests;

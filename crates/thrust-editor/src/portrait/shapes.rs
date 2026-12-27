use super::Corner;
use std::f32::consts::{PI, TAU};
use thrust_core::math::{Vec2, Vec3};

const ROUND: usize = 28;
const RINGS: usize = 14;

fn quad(out: &mut Vec<[Corner; 3]>, spots: [Vec3; 4], faces: [Vec2; 4]) {
    let corner = |index: usize| (spots[index], faces[index]);
    out.push([corner(0), corner(1), corner(2)]);
    out.push([corner(0), corner(2), corner(3)]);
}

fn whole() -> [Vec2; 4] {
    [Vec2::new(0.0, 1.0), Vec2::ONE, Vec2::new(1.0, 0.0), Vec2::ZERO]
}

fn turned(rings: &[(f32, f32)]) -> Vec<[Corner; 3]> {
    let mut out = Vec::new();
    let spot = |(wide, high): (f32, f32), step: usize| {
        let turn = step as f32 / ROUND as f32 * TAU;
        Vec3::new(turn.sin() * wide, high, turn.cos() * wide)
    };
    for (row, pair) in rings.windows(2).enumerate() {
        for step in 0..ROUND {
            let spots = [
                spot(pair[0], step),
                spot(pair[0], step + 1),
                spot(pair[1], step + 1),
                spot(pair[1], step),
            ];
            let face = |step: usize, row: usize| {
                Vec2::new(
                    step as f32 / ROUND as f32,
                    1.0 - row as f32 / (rings.len() - 1) as f32,
                )
            };
            let faces = [
                face(step, row),
                face(step + 1, row),
                face(step + 1, row + 1),
                face(step, row + 1),
            ];
            quad(&mut out, spots, faces);
        }
    }
    out
}

pub fn solid(shape: &str) -> Vec<[Corner; 3]> {
    match shape {
        "Ball" => {
            let ring = |row: usize| {
                let turn = row as f32 / RINGS as f32 * PI;
                (turn.sin() * 0.5, -turn.cos() * 0.5)
            };
            turned(&(0..=RINGS).map(ring).collect::<Vec<_>>())
        }
        "Cylinder" => turned(&[(0.0, -0.5), (0.5, -0.5), (0.5, 0.5), (0.0, 0.5)]),
        "Cone" => turned(&[(0.0, -0.5), (0.5, -0.5), (0.0, 0.5)]),
        "Plane" => {
            let mut out = Vec::new();
            let spot = |x: f32, z: f32| Vec3::new(x * 0.5, 0.0, z * 0.5);
            let spots = [spot(-1.0, 1.0), spot(1.0, 1.0), spot(1.0, -1.0), spot(-1.0, -1.0)];
            quad(&mut out, spots, whole());
            out
        }
        _ => {
            let mut out = Vec::new();
            for (out_way, right) in [
                (Vec3::X, Vec3::NEG_Z),
                (Vec3::NEG_X, Vec3::Z),
                (Vec3::Y, Vec3::X),
                (Vec3::NEG_Y, Vec3::X),
                (Vec3::Z, Vec3::X),
                (Vec3::NEG_Z, Vec3::NEG_X),
            ] {
                let up = out_way.cross(right);
                let spot = |x: f32, y: f32| (out_way + right * x + up * y) * 0.5;
                let spots = [spot(-1.0, -1.0), spot(1.0, -1.0), spot(1.0, 1.0), spot(-1.0, 1.0)];
                quad(&mut out, spots, whole());
            }
            out
        }
    }
}

pub fn figure(name: &str, mirror: bool) -> Vec<[Corner; 3]> {
    let corner = |x: f32, y: f32| {
        let face = Vec2::new(if mirror { 0.5 - x } else { x + 0.5 }, 0.5 - y);
        (Vec3::new(x, y, 0.0), face)
    };
    let edge: Vec<Corner> = match name {
        "Circle" | "Round" => (0..ROUND)
            .map(|step| step as f32 / ROUND as f32 * TAU)
            .map(|turn| corner(turn.cos() * 0.5, turn.sin() * 0.5))
            .collect(),
        "Triangle" => vec![corner(-0.5, -0.5), corner(0.5, -0.5), corner(0.0, 0.5)],
        _ => vec![
            corner(-0.5, -0.5),
            corner(0.5, -0.5),
            corner(0.5, 0.5),
            corner(-0.5, 0.5),
        ],
    };
    (1..edge.len() - 1)
        .map(|index| [edge[0], edge[index], edge[index + 1]])
        .collect()
}

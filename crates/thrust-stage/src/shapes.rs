use std::f32::consts::{PI, TAU};
use thrust_asset::{Mesh, Vertex, encode_normal};
use thrust_core::math::Vec3;
use thrust_play::Shape;

const SIDES: u32 = 32;
const RINGS: u32 = 16;

fn push(mesh: &mut Mesh, position: Vec3, normal: Vec3, uv: [f32; 2]) -> u32 {
    mesh.vertices.push(Vertex {
        position: position.to_array(),
        normal: encode_normal(normal.normalize_or(Vec3::Y).to_array()),
        uv,
    });
    mesh.vertices.len() as u32 - 1
}

fn cuboid(mesh: &mut Mesh) {
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        for normal in [axis, -axis] {
            let side = if axis == Vec3::Y {
                Vec3::X
            } else {
                Vec3::Y.cross(normal)
            };
            let up = normal.cross(side);
            let corner = |x: f32, y: f32| ((normal + side * x + up * y) * 0.5).to_array();
            mesh.quad(
                [
                    corner(-1.0, -1.0),
                    corner(1.0, -1.0),
                    corner(1.0, 1.0),
                    corner(-1.0, 1.0),
                ],
                [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                normal.to_array(),
            );
        }
    }
}

fn ball(mesh: &mut Mesh) {
    for ring in 0..=RINGS {
        for side in 0..=SIDES {
            let [u, v] = [side as f32 / SIDES as f32, ring as f32 / RINGS as f32];
            let ((sin, cos), (turn_sin, turn_cos)) = ((v * PI).sin_cos(), (u * TAU).sin_cos());
            let normal = Vec3::new(sin * turn_cos, cos, sin * turn_sin);
            push(mesh, normal * 0.5, normal, [u, v]);
        }
    }
    let row = SIDES + 1;
    for ring in 0..RINGS {
        for side in 0..SIDES {
            let first = ring * row + side;
            let below = first + row;
            mesh.indices
                .extend([first, first + 1, below, first + 1, below + 1, below]);
        }
    }
}

fn cap(mesh: &mut Mesh, height: f32, normal: Vec3) {
    let middle = push(mesh, Vec3::Y * height, normal, [0.5, 0.5]);
    for side in 0..=SIDES {
        let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
        let point = Vec3::new(cos * 0.5, height, sin * 0.5);
        push(mesh, point, normal, [cos * 0.5 + 0.5, sin * 0.5 + 0.5]);
    }
    for side in 1..=SIDES {
        let order = if normal.y > 0.0 {
            [side + 1, side]
        } else {
            [side, side + 1]
        };
        mesh.indices
            .extend([middle, middle + order[0], middle + order[1]]);
    }
}

fn mantle(mesh: &mut Mesh, top: f32) {
    let first = mesh.vertices.len() as u32;
    for side in 0..=SIDES {
        let part = side as f32 / SIDES as f32;
        let (sin, cos) = (part * TAU).sin_cos();
        let normal = Vec3::new(cos, 0.5 - top, sin);
        push(mesh, Vec3::new(cos * 0.5, -0.5, sin * 0.5), normal, [part, 1.0]);
        push(mesh, Vec3::new(cos * top, 0.5, sin * top), normal, [part, 0.0]);
    }
    for side in 0..SIDES {
        let base = first + side * 2;
        mesh.indices
            .extend([base, base + 1, base + 2, base + 1, base + 3, base + 2]);
    }
}

pub fn build(shape: Shape) -> Mesh {
    let mut mesh = Mesh::default();
    match shape {
        Shape::Box | Shape::Model => cuboid(&mut mesh),
        Shape::Ball => ball(&mut mesh),
        Shape::Plane => mesh.quad(
            [
                [-0.5, 0.0, 0.5],
                [0.5, 0.0, 0.5],
                [0.5, 0.0, -0.5],
                [-0.5, 0.0, -0.5],
            ],
            [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            [0.0, 1.0, 0.0],
        ),
        Shape::Cylinder => {
            mantle(&mut mesh, 0.5);
            cap(&mut mesh, 0.5, Vec3::Y);
            cap(&mut mesh, -0.5, Vec3::NEG_Y);
        }
        Shape::Cone => {
            mantle(&mut mesh, 0.0);
            cap(&mut mesh, -0.5, Vec3::NEG_Y);
        }
    }
    mesh
}

#[cfg(any(test, feature = "live"))]
pub fn bounds<'a>(meshes: impl Iterator<Item = &'a Mesh>) -> [Vec3; 2] {
    let points = meshes.flat_map(|mesh| &mesh.vertices);
    let wide = [Vec3::INFINITY, Vec3::NEG_INFINITY];
    let [low, high] = points.fold(wide, |[low, high], vertex| {
        let point = Vec3::from(vertex.position);
        [low.min(point), high.max(point)]
    });
    if low.x > high.x {
        [Vec3::ZERO; 2]
    } else {
        [low, high]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_fill_a_unit_cube_and_face_outwards() {
        for shape in [Shape::Box, Shape::Ball, Shape::Cylinder, Shape::Cone] {
            let mesh = build(shape);
            let [low, high] = bounds(std::iter::once(&mesh));
            assert!(
                (low + 0.5).length() < 0.01 && (high - 0.5).length() < 0.01,
                "{shape:?}"
            );
            for triangle in mesh.indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(mesh.vertices[triangle[i] as usize].position));
                let normal = (b - a).cross(c - a);
                assert!(normal.dot(a + b + c) > -1e-4, "{shape:?} {triangle:?}");
            }
        }
    }
}

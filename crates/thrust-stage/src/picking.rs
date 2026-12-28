use thrust_asset::Mesh;
use thrust_core::math::{Affine3A, Vec3, Vec3A};

pub struct Ray {
    pub from: Vec3,
    pub way: Vec3,
}

fn enters_box(ray: &Ray, [low, high]: [Vec3; 2]) -> bool {
    let inverse = ray.way.recip();
    let (a, b) = (
        (low - 1e-3 - ray.from) * inverse,
        (high + 1e-3 - ray.from) * inverse,
    );
    let near = a.min(b).max_element();
    let far = a.max(b).min_element();
    far >= near.max(0.0)
}

fn triangle(ray: &Ray, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (first, second) = (b - a, c - a);
    let side = ray.way.cross(second);
    let area = first.dot(side);
    if area.abs() < 1e-12 {
        return None;
    }
    let from = ray.from - a;
    let u = from.dot(side) / area;
    let turned = from.cross(first);
    let v = ray.way.dot(turned) / area;
    let distance = second.dot(turned) / area;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && distance > 1e-4).then_some(distance)
}

pub fn hit<'a>(
    ray: &Ray,
    matrix: &Affine3A,
    bounds: [Vec3; 2],
    meshes: impl Iterator<Item = &'a Mesh>,
) -> Option<f32> {
    let back = matrix.inverse();
    let local = Ray {
        from: back.transform_point3a(Vec3A::from(ray.from)).into(),
        way: back.transform_vector3a(Vec3A::from(ray.way)).into(),
    };
    if !enters_box(&local, bounds) {
        return None;
    }
    let mut nearest: Option<f32> = None;
    for mesh in meshes {
        for corners in mesh.indices.as_chunks::<3>().0 {
            let points = [0, 1, 2].map(|corner| Vec3::from(mesh.vertices[corners[corner] as usize].position));
            if let Some(distance) = triangle(&local, points) {
                nearest = Some(nearest.map_or(distance, |old| old.min(distance)));
            }
        }
    }
    nearest
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_play::Shape;

    #[test]
    fn distances_are_in_world_units_for_scaled_things() {
        let meshes = [crate::shapes::build(Shape::Box)];
        let bounds = crate::shapes::bounds(meshes.iter());
        let matrix = Affine3A::from_scale(Vec3::splat(4.0));
        let ray = Ray {
            from: Vec3::new(0.1, 0.2, 10.0),
            way: Vec3::NEG_Z,
        };
        assert!((hit(&ray, &matrix, bounds, meshes.iter()).unwrap() - 8.0).abs() < 1e-4);
        let aside = Ray {
            from: Vec3::new(3.0, 0.0, 10.0),
            way: Vec3::NEG_Z,
        };
        assert!(hit(&aside, &matrix, bounds, meshes.iter()).is_none());
    }
}

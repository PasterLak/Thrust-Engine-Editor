use thrust_core::math::{Affine3A, EulerRot, Mat3, Quat, Vec3};
use thrust_ui::Rect;
use thrust_wire::View;

const NEAR: f32 = 0.05;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Flight {
    pub from: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub angle: f32,
}

impl Default for Flight {
    fn default() -> Self {
        Self {
            from: Vec3::new(7.0, 5.5, 10.0),
            yaw: 0.6,
            pitch: -0.36,
            angle: 60f32.to_radians(),
        }
    }
}

impl Flight {
    pub fn forward(&self) -> Vec3 {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0) * Vec3::NEG_Z
    }

    pub fn lie_flat(&mut self) {
        let away = 6.0 / (self.angle * 0.5).tan();
        (self.from, self.yaw, self.pitch) = (Vec3::new(0.0, 0.0, away), 0.0, 0.0);
    }

    pub fn turn(&mut self, [x, y]: [f32; 2]) {
        self.yaw -= x * 0.004;
        self.pitch = (self.pitch - y * 0.004).clamp(-1.55, 1.55);
    }

    pub fn fly(&mut self, way: Vec3, distance: f32) {
        let turn = Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0);
        self.from += turn * way * distance;
    }

    pub fn look_at(&mut self, center: Vec3, radius: f32) {
        let away = radius.max(0.3) / (self.angle * 0.5).sin() * 1.3;
        self.from = center - self.forward() * away;
    }

    pub fn view(&self) -> View {
        let ([x, y, z], [right, up, back]) = (self.from.to_array(), self.forward().to_array());
        [x, y, z, right, up, back, self.angle]
    }
}

#[derive(Clone, Copy)]
pub struct Lens {
    from: Vec3,
    axes: Mat3,
    tan: f32,
    rect: Rect,
}

impl Lens {
    pub fn away(&self, point: Vec3) -> f32 {
        self.from.distance(point)
    }

    pub fn new(view: &View, rect: Rect) -> Self {
        let forward = Vec3::new(view[3], view[4], view[5]).normalize_or(Vec3::NEG_Z);
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        Self {
            from: Vec3::new(view[0], view[1], view[2]),
            axes: Mat3::from_cols(right, right.cross(forward), forward),
            tan: (view[6] * 0.5).tan(),
            rect,
        }
    }

    fn place(&self, local: Vec3) -> [f32; 2] {
        let scale = self.rect.h * 0.5 / (self.tan * local.z);
        let [x, y] = self.rect.center();
        [x + local.x * scale, y - local.y * scale]
    }

    pub fn show(&self, point: Vec3) -> Option<[f32; 2]> {
        let local = self.axes.transpose() * (point - self.from);
        (local.z > NEAR).then(|| self.place(local))
    }

    pub fn segment(&self, from: Vec3, to: Vec3) -> Option<[[f32; 2]; 2]> {
        let [mut a, mut b] = [from, to].map(|point| self.axes.transpose() * (point - self.from));
        if a.z <= NEAR && b.z <= NEAR {
            return None;
        }
        let cut = |inside: Vec3, outside: Vec3| {
            inside + (outside - inside) * ((inside.z - NEAR) / (inside.z - outside.z))
        };
        if a.z <= NEAR {
            a = cut(b, a);
        } else if b.z <= NEAR {
            b = cut(a, b);
        }
        Some([self.place(a), self.place(b)])
    }

    pub fn ray(&self, [x, y]: [f32; 2]) -> (Vec3, Vec3) {
        let [middle_x, middle_y] = self.rect.center();
        let scale = self.tan / (self.rect.h * 0.5);
        let local = Vec3::new((x - middle_x) * scale, (middle_y - y) * scale, 1.0);
        (self.from, (self.axes * local).normalize())
    }

    pub fn size_of_pixel(&self, point: Vec3) -> f32 {
        let depth = (point - self.from).dot(self.axes.z_axis).max(NEAR);
        depth * self.tan / (self.rect.h * 0.5)
    }

    pub fn forward(&self) -> Vec3 {
        self.axes.z_axis
    }

    pub fn sides(&self) -> [Vec3; 3] {
        [self.axes.x_axis, self.axes.y_axis, self.axes.z_axis]
    }

    pub fn eye(&self) -> Vec3 {
        self.from
    }
}

pub fn degrees(turn: Quat) -> Vec3 {
    let (y, x, z) = turn.normalize().to_euler(EulerRot::YXZ);
    Vec3::new(x, y, z).map(f32::to_degrees)
}

pub fn turn_of(rotation: Vec3) -> Quat {
    let [x, y, z] = rotation.to_array().map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

pub fn matrix(position: Vec3, rotation: Vec3, scale: Vec3) -> Affine3A {
    Affine3A::from_scale_rotation_translation(scale, turn_of(rotation), position)
}

pub fn along(axis: Vec3, center: Vec3, (from, way): (Vec3, Vec3)) -> f32 {
    let between = from - center;
    let shared = axis.dot(way);
    let rest = 1.0 - shared * shared;
    if rest < 1e-4 {
        return 0.0;
    }
    (between.dot(axis) - between.dot(way) * shared) / rest
}

pub fn on_plane(normal: Vec3, center: Vec3, (from, way): (Vec3, Vec3)) -> Option<Vec3> {
    let slope = way.dot(normal);
    let distance = (center - from).dot(normal) / slope;
    (slope.abs() > 1e-4 && distance > 0.0).then(|| from + way * distance)
}

pub fn along_ground(from: Vec3, way: Vec3) -> Vec3 {
    let ground = on_plane(Vec3::Y, Vec3::ZERO, (from, way))
        .filter(|point| point.distance(from) < (from.y.abs() * 4.0).max(60.0));
    ground.unwrap_or(from + way * 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_go_back_through_the_points_they_came_from() {
        let rect = Rect::new(100.0, 50.0, 800.0, 450.0);
        let lens = Lens::new(&Flight::default().view(), rect);
        for point in [Vec3::ZERO, Vec3::new(1.0, 2.0, -3.0)] {
            let (from, way) = lens.ray(lens.show(point).unwrap());
            assert!((point - from).normalize().dot(way) > 0.999_99);
        }
        assert!(lens.show(Vec3::new(20.0, 10.0, 30.0)).is_none());
    }

    #[test]
    fn angles_and_axis_distances_are_exact() {
        let rotation = Vec3::new(-20.0, 130.0, 45.0);
        assert!((degrees(turn_of(rotation)) - rotation).length() < 1e-3);
        let ray = (Vec3::new(3.0, 5.0, 0.0), Vec3::NEG_Y);
        assert!((along(Vec3::X, Vec3::ZERO, ray) - 3.0).abs() < 1e-5);
        assert_eq!(on_plane(Vec3::Y, Vec3::Y, ray), Some(Vec3::new(3.0, 1.0, 0.0)));
    }
}

use super::Me;
use crate::Place;
use thrust_core::math::Vec3;

fn shortest(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

impl Me<'_> {
    pub fn axis(&self, name: &str) -> usize {
        match name.trim_end().as_bytes().last() {
            _ if self.flat => 2,
            Some(b'x') => 0,
            Some(b'z') => 2,
            _ => 1,
        }
    }

    pub fn rotate(&mut self, degrees: f32, axis: usize) {
        self.lay(|place| {
            let turn = &mut place.rotation[axis.min(2)];
            *turn = (*turn + degrees).rem_euclid(360.0);
        });
    }

    pub fn swing(&mut self, left: f32, axis: usize, speed: f32) {
        self.rotate(speed * self.delta.min(left), axis);
    }

    pub fn set_rotation(&mut self, degrees: f32, axis: usize) {
        self.lay(|place| place.rotation[axis.min(2)] = degrees);
    }

    pub fn rotate_to(&mut self, x: f32, y: f32, z: f32) {
        self.lay(|place| place.rotation = Vec3::new(x, y, z));
    }

    pub fn rotation(&self, axis: usize) -> f32 {
        let place = self.world.get::<Place>(self.own);
        place.map_or(0.0, |place| place.rotation[axis.min(2)])
    }

    pub fn way_to(&self, name: &str) -> f32 {
        let way = self.spot_of(name).map(|spot| spot - self.position());
        let Some(way) = way.filter(|way| way.length() > 1e-4) else {
            return self.direction();
        };
        let angle = if self.flat {
            way.y.atan2(way.x)
        } else {
            (-way.x).atan2(-way.z)
        };
        angle.to_degrees()
    }

    pub fn face(&mut self, name: &str) {
        self.set_direction(self.way_to(name));
    }

    pub fn turn_towards(&mut self, name: &str, most: f32) {
        let (now, most) = (self.direction(), most.abs());
        let left = shortest(self.way_to(name) - now);
        self.set_direction((now + left.clamp(-most, most)).rem_euclid(360.0));
    }

    pub fn look_at(&mut self, name: &str) {
        let Some(spot) = self.spot_of(name) else {
            return;
        };
        self.face(name);
        let way = spot - self.position();
        if !self.flat && way.length() > 1e-4 {
            self.set_rotation(way.y.atan2(way.x.hypot(way.z)).to_degrees(), 0);
        }
    }

    pub fn spin_body(&mut self, degrees: f32, axis: usize) {
        self.drive(|body| body.spin[axis.min(2)] = degrees.to_radians());
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::{Body, Name};
    use thrust_ecs::{World, WorldLimits};

    #[test]
    fn numbers_that_are_none_do_not_reach_a_thing() {
        let mut world = World::new(WorldLimits::default());
        let own = world.spawn((Place::default(), Body::default())).unwrap();
        let mut me = Me::new(&mut world, own, &[], [false; 2]);
        me.set_velocity(Vec3::new(1.0, 2.0, 3.0));
        me.spin_body(90.0, 1);
        me.rotate_to(1.0, 2.0, 3.0);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            me.set_speed(bad, 1.0);
            me.push(0.0, bad);
            me.set_velocity(Vec3::new(5.0, 5.0, bad));
            me.spin_body(bad, 0);
            me.walk(bad);
            me.run_and_jump(bad, 1.0);
            me.turn(bad);
            me.rotate(bad, 0);
            me.set_rotation(bad, 0);
            me.rotate_to(9.0, bad, 9.0);
            me.set_direction(bad);
            me.set_size(bad);
            me.grow(bad);
        }
        assert_eq!(me.rotation(1), 2.0);
        assert_eq!(me.speed(), Vec3::new(1.0, 2.0, 3.0));
        let size = me.size();
        assert!(size.is_finite() && size > 0.0, "{size}");
        let spin = world.get::<Body>(own).unwrap().spin;
        assert_eq!(spin, Vec3::Y * 90f32.to_radians());
    }

    #[test]
    fn turns_go_around_the_chosen_axis_and_the_short_way() {
        let mut world = World::new(WorldLimits::default());
        let own = world.spawn((Place::default(),)).unwrap();
        let target = Place {
            position: Vec3::new(0.0, 5.0, 5.0),
            ..Place::default()
        };
        let name = Name { text: "Lamp".into() };
        world.spawn((target, name)).unwrap();
        let mut me = Me::new(&mut world, own, &[], [false; 2]);
        me.rotate(-30.0, me.axis("around x"));
        me.rotate(20.0, me.axis("around z"));
        assert_eq!([0, 1, 2].map(|axis| me.rotation(axis)), [330.0, 0.0, 20.0]);
        me.rotate_to(0.0, 170.0, 0.0);
        me.turn_towards("Lamp", 4.0);
        assert!((me.direction() - 174.0).abs() < 1e-3);
        me.set_rotation(-175.0, 1);
        me.turn_towards("Lamp", 90.0);
        assert!((me.direction() - 180.0).abs() < 1e-3);
        me.look_at("Lamp");
        assert!((me.rotation(0) - 45.0).abs() < 1e-3);
    }
}

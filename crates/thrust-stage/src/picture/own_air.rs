use crate::finish::linear;
use thrust_ecs::World;
use thrust_gl::OwnAir;
use thrust_play::Air;

pub fn of(world: &World) -> Option<OwnAir> {
    let own = world.resource::<Air>().filter(|own| own.on)?;
    Some(OwnAir {
        color: linear(own.color),
        density: own.density,
        haze: own.haze,
        ambient: linear(own.around_color) * own.around,
        light_direction: own.light_from,
        light_color: linear(own.light_color) * own.light,
        exposure: own.exposure,
        ..OwnAir::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_core::math::Vec3;

    #[test]
    fn the_sky_stays_until_the_world_has_its_own_air() {
        let mut world = World::default();
        assert!(of(&world).is_none());
        world.insert_resource(Air::default());
        assert!(of(&world).is_none());
        world.insert_resource(Air {
            on: true,
            around: 2.0,
            around_color: Vec3::ONE,
            density: 0.01,
            ..Air::default()
        });
        let air = of(&world).unwrap();
        assert_eq!((air.density, air.ambient), (0.01, Vec3::splat(2.0)));
    }
}

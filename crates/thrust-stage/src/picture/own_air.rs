use crate::finish::linear;
#[cfg(feature = "rays")]
use thrust_core::math::Vec3;
use thrust_ecs::World;
use thrust_gl::OwnAir;
use thrust_play::Air;
#[cfg(feature = "rays")]
use thrust_play::Indoors;
#[cfg(feature = "rays")]
use thrust_scene::Interior;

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

#[cfg(feature = "rays")]
pub fn indoors(world: &World, beam: Option<usize>) -> Interior {
    let (none, still) = (Indoors::default(), Air::default());
    let own = world.resource::<Indoors>().unwrap_or(&none);
    let air = world.resource::<Air>().filter(|air| air.on).unwrap_or(&still);
    let light = |color: Vec3| color.max(Vec3::ZERO);
    Interior {
        sky: light(own.sky),
        moon: own.moon,
        ambient: linear(air.around_color) * air.around.max(0.0),
        exposure: air.exposure.max(0.0),
        haze: air.haze.clamp(0.0, 1.0),
        vignette: own.vignette.max(0.0),
        grain: own.grain.max(0.0),
        saturation: own.saturation.max(0.0),
        bloom_floor: own.bloom_from.max(0.0),
        bloom_strength: own.bloom.max(0.0),
        beam,
        dust: light(own.dust),
        dust_center: own.dust_at.to_array(),
        specks: own.glitter.max(0.0),
        ground_fog: [own.fog_at, own.fog.max(0.0)],
        heat: own.heat_at,
        heat_size: own.heat.max(0.0),
        chroma: own.fringe.max(0.0),
        relief: own.relief.max(0.0),
        adaptation: own.eyes.to_array(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_core::math::Vec3;

    #[cfg(feature = "rays")]
    #[test]
    fn a_house_takes_its_dark_from_the_air_and_its_moon_from_the_rooms() {
        let mut world = World::default();
        world.insert_resource(Air {
            on: true,
            exposure: 2.0,
            haze: 0.003,
            ..Air::default()
        });
        world.insert_resource(Indoors {
            moon: Vec3::X,
            grain: -1.0,
            ..Indoors::default()
        });
        let house = indoors(&world, Some(4));
        assert_eq!((house.exposure, house.haze, house.beam), (2.0, 0.003, Some(4)));
        assert_eq!((house.moon, house.grain), (Vec3::X, 0.0));
    }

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

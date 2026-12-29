use crate::finish::linear;
use thrust_core::math::Vec3;
use thrust_ecs::World;
use thrust_gl::{Beam, Haze, Studio as Room};
use thrust_play::Studio;

const SUN: f32 = 0.006;

pub fn is_on(world: &World) -> bool {
    world.resource::<Studio>().is_some_and(|studio| studio.on)
}

pub fn room(own: &Studio) -> Room {
    Room {
        sky: linear(own.back),
        ambient: Vec3::splat(own.around.max(0.0)),
        light_direction: own.light_from.normalize_or(Vec3::Y),
        light_color: Vec3::splat(own.light.max(0.0)),
        light_angle: SUN,
        lamps: own.lamps.max(0.0),
        exposure: 1.0,
        pit_center: own.middle,
        pit_glow: own.pit_glow.max(0.0),
        shadow_glow: own.shadow_glow.max(0.0),
        haze: Haze {
            color: own.haze_color,
            height: own.haze_from,
            density: own.haze.max(0.0),
        },
        beam: Beam {
            base: own.beam_from,
            height: own.beam_height.max(0.0),
            radius: own.beam.max(0.0),
            color: own.beam_color,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_is_off_until_it_is_wanted_and_takes_no_broken_numbers() {
        let mut world = World::default();
        assert!(!is_on(&world));
        world.insert_resource(Studio::default());
        assert!(!is_on(&world));
        world.insert_resource(Studio {
            on: true,
            ..Studio::default()
        });
        assert!(is_on(&world));
        let broken = room(&Studio {
            light_from: Vec3::ZERO,
            around: -1.0,
            beam: -2.0,
            ..Studio::default()
        });
        assert_eq!(broken.light_direction, Vec3::Y);
        assert_eq!((broken.ambient, broken.beam.radius), (Vec3::ZERO, 0.0));
    }
}

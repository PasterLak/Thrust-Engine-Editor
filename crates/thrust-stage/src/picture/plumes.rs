use super::Show;
use crate::eye::{Known, matrix_of};
use crate::finish::linear;
use thrust_core::Result;
use thrust_core::math::{Affine3A, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::Plume;
use thrust_render::{VolumeEmitter, VolumeMedium};

const APART: f32 = 1.7;
const ROUND: f32 = 97.0;

fn emitter(plume: &Plume, matrix: Affine3A, index: u32) -> Option<VolumeEmitter> {
    let size = matrix.matrix3.determinant().abs().cbrt();
    let shown = plume.playing && plume.density > 0.0 && plume.reach * size > 0.0;
    shown.then(|| VolumeEmitter {
        position: matrix.translation.into(),
        direction: matrix.transform_vector3(Vec3::Y).normalize_or(Vec3::Y).into(),
        reach: plume.reach * size,
        radius: plume.radius.max(0.0) * size,
        spread: plume.widening,
        speed: plume.speed.max(0.0),
        drift: plume.lean.max(0.0),
        seed: (index as f32 * APART).rem_euclid(ROUND),
        medium: VolumeMedium {
            color: linear(plume.color).into(),
            density: plume.density,
            glow: [plume.glow.max(0.0); 3],
            flame: plume.flame.clamp(0.0, 1.0),
            puffs: plume.puffs.clamp(0.0, 1.0),
        },
    })
}

impl Show {
    pub(super) fn raise_plumes(&mut self, world: &mut World, places: &Known) -> Result<()> {
        self.plumes.clear();
        let mut query = world.query::<(Entity, &Plume), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        let raised = entities.into_iter().filter_map(|entity| {
            let plume = world.get::<Plume>(entity)?;
            emitter(plume, matrix_of(world, places, entity), entity.index())
        });
        self.plumes.extend(raised);
        self.renderer.set_volumes(&self.plumes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plume_grows_with_its_thing_and_a_stopped_one_is_gone() {
        let mut plume = Plume::default();
        let twice = Affine3A::from_scale(Vec3::splat(2.0));
        let shown = emitter(&plume, twice, 3).unwrap();
        assert!((shown.reach - 20.0).abs() < 1e-3 && (shown.radius - 0.4).abs() < 1e-4);
        assert_eq!(shown.direction, [0.0, 1.0, 0.0]);
        plume.playing = false;
        assert!(emitter(&plume, twice, 3).is_none());
    }
}

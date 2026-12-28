use super::Show;
use crate::eye::{Known, matrix_of};
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
use thrust_play::{Camera, Gravity, Marks, Stir};
use thrust_render::{Footprint, MOST_STIRRERS, Presser, Splash, Stirrer};

#[derive(Default)]
pub struct Traces {
    pub prints: Vec<Footprint>,
    pub splashes: Vec<Splash>,
    pub feet: Option<Vec3>,
    pub stirrers: Vec<Stirrer>,
    pub pressers: Vec<Presser>,
}

impl Traces {
    fn take(&mut self, marks: &mut Marks) {
        self.feet = marks.stands.then_some(marks.feet);
        self.prints.clear();
        self.prints.extend(marks.prints.drain(..).map(|print| Footprint {
            place: print.place,
            heading: print.heading,
            left: print.left,
            wet: print.wet,
        }));
        self.splashes.clear();
        self.splashes
            .extend(marks.splashes.drain(..).map(|splash| Splash {
                place: splash.place,
                drift: splash.drift,
                strength: splash.strength,
            }));
    }

    fn find(&mut self, world: &mut World, places: &Known) -> Result<()> {
        self.stirrers.clear();
        self.pressers.clear();
        let level = world.resource::<Gravity>().map_or(0.0, |own| own.water_level);
        let mut query = world.query::<(Entity, &Stir), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        for entity in entities {
            let Some((water, ground)) = world.get::<Stir>(entity).map(|stir| (stir.water, stir.ground))
            else {
                continue;
            };
            let matrix = matrix_of(world, places, entity);
            let size = matrix.matrix3.determinant().abs().cbrt();
            let place: Vec3 = matrix.translation.into();
            if water > 0.0 && place.y < level + water * size {
                self.stirrers.push(Stirrer {
                    place,
                    radius: water * size,
                });
            }
            if ground > 0.0 {
                self.pressers.push(Presser {
                    place,
                    radius: ground * size,
                });
            }
        }
        Ok(())
    }

    fn near(&mut self, world: &mut World, places: &Known) -> Result<()> {
        if self.stirrers.len() <= MOST_STIRRERS && self.pressers.len() < 2 {
            return Ok(());
        }
        let mut query = world.query::<(Entity, &Camera), ()>()?;
        let cameras = query.on(world)?;
        let active = cameras.iter().find(|(_, camera)| camera.active);
        let active = active.map(|(entity, _)| entity);
        let eye = active.map(|entity| matrix_of(world, places, entity).translation.into());
        let middle = self.feet.or(eye).unwrap_or_default();
        let far = |place: Vec3| place.distance_squared(middle);
        self.pressers
            .sort_by(|one, two| far(one.place).total_cmp(&far(two.place)));
        if self.stirrers.len() > MOST_STIRRERS {
            let mut gaps: Vec<_> = self.stirrers.iter().map(|own| far(own.place)).collect();
            let (_, edge, _) = gaps.select_nth_unstable_by(MOST_STIRRERS - 1, f32::total_cmp);
            let edge = *edge;
            self.stirrers.retain(|own| far(own.place) <= edge);
        }
        Ok(())
    }
}

impl Show {
    pub(super) fn leave_marks(&mut self, world: &mut World, places: &Known) -> Result<()> {
        if let Some(mut marks) = world.resource_mut::<Marks>() {
            self.traces.take(&mut marks);
        }
        self.traces.find(world, places)?;
        self.traces.near(world, places)?;
        self.renderer.mark(&self.traces);
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use thrust_play::Place;

    #[test]
    fn only_wet_things_stir_and_they_keep_their_order() {
        let mut world = World::default();
        world.insert_resource(Gravity::default());
        let put = |world: &mut World, x: f32, y: f32| {
            let place = Place::at(Vec3::new(x, y, 0.0));
            world.spawn((place, Stir::default())).unwrap();
        };
        put(&mut world, 0.0, 5.0);
        (0..100).for_each(|index| put(&mut world, 100.0 - index as f32, 0.0));
        let mut traces = Traces {
            feet: Some(Vec3::ZERO),
            ..Traces::default()
        };
        let places = Known::default();
        traces.find(&mut world, &places).unwrap();
        assert_eq!((traces.stirrers.len(), traces.pressers.len()), (100, 101));
        traces.near(&mut world, &places).unwrap();
        let along: Vec<_> = traces.stirrers.iter().map(|own| own.place.x).collect();
        assert_eq!((along.len(), along[0], along[63]), (MOST_STIRRERS, 64.0, 1.0));
        assert_eq!(traces.pressers[0].place.x, 1.0);
    }
}

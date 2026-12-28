use super::{Outline, Show};
use crate::picking::{Ray, hit};
use thrust_core::math::Vec3;
use thrust_ecs::Entity;
use thrust_play::Shape;

impl Show {
    pub fn pick(&self, from: Vec3, way: Vec3, fits: impl Fn(Entity) -> bool) -> Option<(Entity, Vec3)> {
        let ray = Ray { from, way };
        let actors = self.actors.iter().filter(|(entity, _)| fits(**entity));
        let hits = actors.filter_map(|(entity, actor)| {
            let shape = &self.drawn.get(&actor.key)?.shape;
            Some((*entity, hit(&ray, &actor.matrix, shape.bounds, shape.meshes())?))
        });
        let cast = self.cast.playing.iter().filter(|playing| fits(playing.entity));
        let cast = cast.filter_map(|playing| {
            let shape = self.solids.get(&(Shape::Model, playing.model.clone()))?;
            Some((
                playing.entity,
                hit(&ray, &playing.matrix, shape.bounds, shape.meshes())?,
            ))
        });
        let drapes = self.drapes.list.iter().filter(|drape| fits(drape.entity));
        let drapes = drapes.filter_map(|drape| {
            let shape = self.solids.get(&drape.solid())?;
            Some((
                drape.entity,
                hit(&ray, &drape.matrix, shape.bounds, shape.meshes())?,
            ))
        });
        let grounds = self.grounds.hits(from, way).filter(|(entity, _)| fits(*entity));
        hits.chain(cast)
            .chain(drapes)
            .chain(grounds)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(entity, distance)| (entity, from + way * distance))
    }

    pub fn outline(&self, entity: Entity) -> Option<Outline> {
        if let Some((matrix, [low, high])) = self.grounds.bounds(entity) {
            return Some(Outline { matrix, low, high });
        }
        let mut cast = self.cast.playing.iter();
        if let Some(playing) = cast.find(|playing| playing.entity == entity) {
            let shape = self.solids.get(&(Shape::Model, playing.model.clone()))?;
            let [low, high] = shape.bounds;
            return Some(Outline {
                matrix: playing.matrix,
                low,
                high,
            });
        }
        let mut drapes = self.drapes.list.iter();
        if let Some(drape) = drapes.find(|drape| drape.entity == entity) {
            let [low, high] = self.solids.get(&drape.solid())?.bounds;
            return Some(Outline {
                matrix: drape.matrix,
                low,
                high,
            });
        }
        let actor = self.actors.get(&entity)?;
        let [low, high] = self.drawn.get(&actor.key)?.shape.bounds;
        Some(Outline {
            matrix: actor.matrix,
            low,
            high,
        })
    }
}

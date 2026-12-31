use super::Show;
use super::key::Key;
use crate::coarse;
use crate::eye::Above;
use crate::loader::Wanted;
use crate::wide::Field;
use std::sync::Arc;
use std::time::{Duration, Instant};
use thrust_core::Result;
use thrust_core::math::{Affine3A, Vec3};
use thrust_ecs::{Entity, World};
use thrust_gl::{Instance, Motion};
use thrust_play::{Look, Shape};
use thrust_scene::InstanceId;

const MOST_AT_ONCE: usize = 2048;
const CALM: Duration = Duration::from_millis(250);
const STEP: f32 = 1.0;
const NEAR: [f32; 2] = [6.0, 1.5];
const FAR: [f32; 2] = [20.0, 4.0];

pub(super) struct Bed {
    field: Arc<Field>,
    looks: Vec<Look>,
    edition: u32,
    radius: f32,
    matrix: Affine3A,
    wished: Affine3A,
    instances: Vec<InstanceId>,
    levels: Vec<u8>,
    seen: u32,
    file: String,
    stamp: [u32; 2],
}

fn is_steady(motion: &Motion) -> bool {
    !matches!(
        motion,
        Motion::Float { .. } | Motion::Circle { .. } | Motion::Drift { .. }
    )
}

fn is_plain(motion: &Motion) -> bool {
    is_steady(motion) && !matches!(motion, Motion::Detail { .. } | Motion::Grove { .. })
}

fn level_at(away: f32, radius: f32) -> u8 {
    let past = |[start, more]: [f32; 2]| u8::from(away > start + radius * more);
    past(NEAR) + past(FAR)
}

impl Bed {
    fn spot(&self, index: usize) -> Affine3A {
        self.matrix * self.field.spots[index].0
    }

    fn shown(&self) -> impl Iterator<Item = (usize, InstanceId)> {
        let count = self.field.spots.len();
        let level = move |index: usize| self.levels.get(index).copied().unwrap_or(0);
        (0..count).map(move |index| (index, self.instances[index + count * usize::from(level(index))]))
    }
}

impl Show {
    pub(super) fn is_calm(&mut self) -> bool {
        let calm = self.restless.is_some_and(|since| since.elapsed() > CALM);
        self.stale |= calm;
        calm
    }

    pub(super) fn stir(&mut self) {
        self.restless = Some(Instant::now());
    }

    pub(super) fn strew(&mut self, world: &World, places: &crate::eye::Known) -> Result<()> {
        let wanted = std::mem::take(&mut self.wide.scatters);
        let mut above = Above::default();
        let outcome = wanted.iter().try_for_each(|(entity, file)| {
            self.strew_one(*entity, file, above.matrix(world, places, *entity))
        });
        self.wide.scatters = wanted;
        outcome?;
        let round = self.round;
        let gone = self.strewn.extract_if(|_, bed| bed.seen != round);
        for (_, bed) in gone.collect::<Vec<_>>() {
            self.clear_bed(&bed)?;
        }
        Ok(())
    }

    fn clear_bed(&mut self, bed: &Bed) -> Result<()> {
        if self.batch.is_some() {
            return Ok(());
        }
        if self.renderer.is_traced() {
            self.stir();
            return Ok(());
        }
        for instance in &bed.instances {
            self.renderer.remove_instance(*instance)?;
        }
        for look in &bed.looks {
            self.leave(&Key::of(look, bed.edition))?;
        }
        Ok(())
    }

    pub(super) fn focus(&mut self, eye: Vec3) {
        if self.sighted.is_some_and(|last| last.distance(eye) < STEP) {
            return;
        }
        self.sighted = Some(eye);
        for bed in self.strewn.values_mut().filter(|bed| bed.looks.len() > 1) {
            let count = bed.field.spots.len();
            let fresh = bed.levels.is_empty();
            bed.levels.resize(count, 0);
            for index in 0..count {
                let spot = bed.spot(index);
                let radius = bed.radius * spot.matrix3.x_axis.length();
                let away = Vec3::from(spot.translation).distance(eye);
                let (old, new) = (bed.levels[index], level_at(away, radius));
                if old == new && !fresh {
                    continue;
                }
                bed.levels[index] = new;
                for level in 0..bed.looks.len() as u8 {
                    if level == new || level == old || fresh {
                        let instance = bed.instances[index + count * usize::from(level)];
                        self.renderer.guide(instance, (level == new).then_some(spot));
                    }
                }
            }
        }
    }

    pub(super) fn names_of(&mut self, field: &Field) -> Option<Vec<String>> {
        let model = self.models.get(&field.model)?.clone();
        let levels = if self.renderer.is_plain()
            && coarse::is_worth(&model)
            && field.spots.iter().all(|(_, motion)| is_plain(motion))
        {
            coarse::LEVELS
        } else {
            1
        };
        let mut names = vec![field.model.clone()];
        names.extend((1..levels).map(|level| coarse::name(&field.model, level)));
        let mut ready = true;
        for name in &names {
            if !self.models.contains_key(name) {
                self.loader.ask(Wanted::Model(name.clone()));
                ready = false;
            }
        }
        ready.then_some(names)
    }

    fn looks_of(&mut self, field: &Field) -> Result<Option<(Vec<Look>, f32)>> {
        self.flesh(&field.model)?;
        let Some(names) = self.names_of(field) else {
            return Ok(None);
        };
        let radius = self
            .models
            .get(&field.model)
            .map_or(0.0, |model| coarse::radius(model));
        let look = |model| Look {
            shape: Shape::Model,
            model,
            ..Look::default()
        };
        Ok(Some((names.into_iter().map(look).collect(), radius)))
    }

    fn strew_one(&mut self, entity: Entity, file: &str, matrix: Affine3A) -> Result<()> {
        let stamp = [self.tally, self.wide.sown];
        if let Some(bed) = self.strewn.get_mut(&entity)
            && bed.stamp == stamp
            && bed.matrix == matrix
            && bed.file == file
        {
            (bed.seen, bed.wished) = (self.round, matrix);
            return Ok(());
        }
        let Some(field) = self.wide.fields.get(file).cloned() else {
            if !file.is_empty() {
                self.loader.ask(Wanted::Field(file.to_owned()));
            }
            return Ok(());
        };
        if !self.models.contains_key(&field.model) {
            self.loader.ask(Wanted::Model(field.model.clone()));
            return Ok(());
        }
        let traced = self.renderer.is_traced();
        let slow = self.batch.is_none() && (traced || field.spots.len() > MOST_AT_ONCE);
        let round = self.round;
        if let Some(bed) = self.strewn.get(&entity) {
            let same = Arc::ptr_eq(&bed.field, &field) && bed.edition == self.edition_of(&bed.looks[0]);
            let still = same && bed.matrix == matrix;
            let turned = bed.wished != matrix;
            let Some(bed) = self.strewn.get_mut(&entity) else {
                return Ok(());
            };
            (bed.seen, bed.wished) = (round, matrix);
            if still {
                bed.stamp = stamp;
                file.clone_into(&mut bed.file);
                return Ok(());
            }
            if same && !traced && field.spots.iter().all(|(_, motion)| is_steady(motion)) {
                bed.matrix = matrix;
                for (index, instance) in bed.shown() {
                    self.renderer.guide(instance, Some(bed.spot(index)));
                }
                self.sighted = None;
                return Ok(());
            }
            if slow {
                if turned || self.restless.is_none() {
                    self.stir();
                }
                return Ok(());
            }
        } else if slow {
            if self.restless.is_none() {
                self.stir();
            }
            return Ok(());
        }
        let Some((looks, radius)) = self.looks_of(&field)? else {
            return Ok(());
        };
        let old = self.strewn.remove(&entity);
        let edition = self.edition_of(&looks[0]);
        let mut meshes = Vec::with_capacity(looks.len());
        for look in &looks {
            meshes.push(self.draw(look, Key::of(look, edition))?.0);
        }
        if let Some(old) = old {
            self.clear_bed(&old)?;
        }
        let mut instances = Vec::with_capacity(field.spots.len() * looks.len());
        for mesh in meshes {
            for (place, motion) in &field.spots {
                instances.push(self.add_instance(&Instance {
                    mesh,
                    transform: matrix * *place,
                    visibility: field.visibility,
                    motion: *motion,
                })?);
            }
        }
        self.sighted = None;
        let bed = Bed {
            field,
            looks,
            edition,
            radius,
            matrix,
            wished: matrix,
            instances,
            levels: Vec::new(),
            seen: round,
            file: file.to_owned(),
            stamp,
        };
        self.strewn.insert(entity, bed);
        Ok(())
    }
}

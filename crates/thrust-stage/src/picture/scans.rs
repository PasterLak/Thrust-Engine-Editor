use super::Show;
use super::painter::Painter;
use crate::eye::matrix_of;
use crate::loader::Wanted;
use std::collections::HashMap;
use thrust_asset::Splats;
use thrust_core::Result;
use thrust_core::math::Affine3A;
use thrust_ecs::{Entity, World};
use thrust_gl::SplatPlace;
use thrust_play::Scan;

#[derive(Default)]
struct Laid {
    file: String,
    cloud: Option<usize>,
    place: Option<SplatPlace>,
    seen: u64,
}

#[derive(Default)]
pub struct Scans {
    laid: HashMap<Entity, Laid>,
    round: u64,
}

fn place(scan: &Scan, transform: Affine3A) -> Option<SplatPlace> {
    (scan.opacity > 0.0).then_some(SplatPlace {
        transform,
        opacity: scan.opacity.min(1.0),
        brightness: scan.brightness.max(0.0),
    })
}

impl Scans {
    #[cfg(feature = "live")]
    pub fn forget(&mut self) {
        self.laid.clear();
    }

    pub fn take(&mut self, painter: &mut Painter, path: &str, splats: Option<&Splats>) -> Result<()> {
        let Some(painter) = painter.simple() else {
            return Ok(());
        };
        for laid in self.laid.values_mut().filter(|laid| laid.file == path) {
            if let Some(old) = laid.cloud.take() {
                painter.remove_splats(old)?;
            }
            laid.place = None;
            laid.cloud = splats.map(|splats| painter.add_splats(splats)).transpose()?;
        }
        Ok(())
    }
}

impl Show {
    pub(super) fn lay_scans(&mut self, world: &mut World, places: &HashMap<u32, Entity>) -> Result<()> {
        let Some(painter) = self.renderer.simple() else {
            return Ok(());
        };
        let scans = &mut self.scans;
        scans.round += 1;
        let mut query = world.query::<(Entity, &Scan), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        for entity in entities {
            let transform = matrix_of(world, places, entity);
            let Some(scan) = world.get::<Scan>(entity) else {
                continue;
            };
            let laid = scans.laid.entry(entity).or_default();
            laid.seen = scans.round;
            if laid.file != scan.file {
                scan.file.clone_into(&mut laid.file);
                if let Some(old) = laid.cloud.take() {
                    painter.remove_splats(old)?;
                }
                if !scan.file.is_empty() {
                    self.loader.ask(Wanted::Scan(scan.file.clone()));
                }
            }
            let place = place(scan, transform);
            if let Some(cloud) = laid.cloud
                && laid.place != place
            {
                painter.place_splats(cloud, place)?;
                laid.place = place;
            }
        }
        let gone = |laid: &mut Laid| laid.seen != scans.round;
        for (_, laid) in scans.laid.extract_if(|_, laid| gone(laid)) {
            if let Some(cloud) = laid.cloud {
                painter.remove_splats(cloud)?;
            }
        }
        Ok(())
    }
}

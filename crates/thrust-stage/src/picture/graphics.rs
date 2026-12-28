use super::Show;
use super::painter::Painter;
use crate::settings;
use thrust_core::Result;
use thrust_ecs::World;
use thrust_play::{Grade, Graphics, GraphicsState};

#[derive(Clone, Copy, PartialEq)]
pub struct Plain {
    grade: Grade,
    scale: f32,
}

impl Default for Plain {
    fn default() -> Self {
        Self {
            grade: Grade::Project,
            scale: 0.0,
        }
    }
}

impl Show {
    pub(super) fn tune(&mut self, world: &mut World) -> Result<()> {
        let usual = Graphics::default();
        let wanted = world.resource::<Graphics>().unwrap_or(&usual);
        let state = match &mut self.renderer {
            Painter::Plain(painter) => {
                let plain = Plain {
                    grade: wanted.quality,
                    scale: wanted.scale.clamp(0.0, 1.0),
                };
                if plain != self.plain {
                    let known = self.plain;
                    self.plain = plain;
                    let quality = settings::quality_as(&self.root, plain.grade.word(), plain.scale);
                    if quality != settings::quality_as(&self.root, known.grade.word(), known.scale) {
                        painter.change_quality(quality)?;
                        #[cfg(feature = "live")]
                        self.wells.clear();
                        self.stale = true;
                    }
                }
                GraphicsState {
                    trouble: self.trouble.clone(),
                    ..GraphicsState::default()
                }
            }
            #[cfg(feature = "rays")]
            Painter::Rays(rays) => rays.tune(wanted).clone(),
            #[cfg(feature = "live")]
            Painter::Draft(_) => return Ok(()),
        };
        if world.resource::<GraphicsState>().is_some_and(|own| *own != state) {
            world.insert_resource(state);
        }
        Ok(())
    }
}

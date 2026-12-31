use super::Show;
use super::painter::Painter;
use super::plain_room;
use crate::settings;
use std::path::Path;
use thrust_core::Result;
use thrust_ecs::World;
use thrust_gl::Quality;
use thrust_play::{Grade, Graphics, GraphicsState, Studio};
use thrust_scene::SceneHost;

#[derive(Clone, Copy, PartialEq)]
pub struct Plain {
    grade: Grade,
    scale: f32,
    studio: bool,
}

impl Default for Plain {
    fn default() -> Self {
        Self {
            grade: Grade::Project,
            scale: 0.0,
            studio: false,
        }
    }
}

impl Plain {
    fn quality(self, root: &Path) -> Quality {
        Quality {
            studio: self.studio,
            ..settings::quality_as(root, self.grade.word(), self.scale)
        }
    }
}

impl Show {
    pub(super) fn furnish(&mut self, world: &World) {
        if let (Painter::Plain(painter), Some(studio)) = (&mut self.renderer, world.resource::<Studio>())
            && studio.on
        {
            painter.set_studio(plain_room::room(studio));
        }
    }

    pub(super) fn tune(&mut self, world: &mut World) -> Result<()> {
        let studio = plain_room::is_on(world);
        let usual = Graphics::default();
        let wanted = world.resource::<Graphics>().unwrap_or(&usual);
        let state = match &mut self.renderer {
            Painter::Plain(painter) => {
                let plain = Plain {
                    grade: wanted.quality,
                    scale: wanted.scale.clamp(0.0, 1.0),
                    studio,
                };
                if plain != self.plain {
                    let known = self.plain;
                    self.plain = plain;
                    let quality = plain.quality(&self.root);
                    if quality != known.quality(&self.root) {
                        painter.change_quality(quality)?;
                        #[cfg(feature = "live")]
                        self.wells.clear();
                        if self.patient {
                            self.rebuild(None)?;
                        }
                        self.stale = true;
                        self.fresh = true;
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

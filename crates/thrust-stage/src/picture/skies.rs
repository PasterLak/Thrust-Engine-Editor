use super::Show;
use crate::eye::Eye;
use crate::loader::Wanted;
use std::sync::Arc;
use thrust_asset::Backdrop;
use thrust_core::Result;
use thrust_ecs::World;
use thrust_gl::Effects;
use thrust_play::{Picture, Reel};

const WIDEST_SUN: f32 = 0.08;
const LONGEST_STEP: f32 = 5.0;
const WIDEST_TURN: f32 = 0.7;

#[derive(Default)]
pub struct Skies {
    path: String,
    known: Option<Arc<Backdrop>>,
    differs: bool,
    acting: bool,
    eye: Option<Eye>,
}

fn is_cut(before: &Eye, eye: &Eye) -> bool {
    before.from.distance(eye.from) > LONGEST_STEP || before.forward.dot(eye.forward) < WIDEST_TURN
}

impl Skies {
    pub fn take(&mut self, path: &str, backdrop: Option<Arc<Backdrop>>) {
        if path == self.path {
            self.known = backdrop;
            self.differs = true;
        }
    }

    #[cfg(feature = "live")]
    pub fn wear_again(&mut self) {
        self.differs = true;
    }
}

fn effects(picture: &Picture, acting: bool) -> Effects {
    Effects {
        exposure: picture.exposure,
        contrast: picture.contrast,
        saturation: picture.saturation,
        warmth: picture.warmth,
        tint: picture.tint,
        vignette: picture.vignette,
        occlusion: picture.occlusion,
        shafts: picture.shafts,
        sun_radius: picture.softness.clamp(0.0, 1.0) * WIDEST_SUN,
        motion_blur: if acting { picture.blur } else { 0.0 },
    }
}

impl Skies {
    #[cfg(feature = "live")]
    pub fn is_acting(&self) -> bool {
        self.acting
    }
}

impl Show {
    pub fn follow(&mut self, eye: &Eye, acting: bool) -> bool {
        self.skies.acting = acting;
        let Some(before) = self.skies.eye.replace(*eye) else {
            return false;
        };
        self.fresh |= is_cut(&before, eye);
        acting && (before.from != eye.from || before.forward != eye.forward)
    }

    pub(super) fn paint_air(&mut self, world: &World, plain: bool) -> Result<()> {
        let fallback = Picture::default();
        let picture = world.resource::<Picture>().unwrap_or(&fallback);
        let skies = &mut self.skies;
        if picture.sky != skies.path {
            picture.sky.clone_into(&mut skies.path);
            skies.known = None;
            skies.differs = true;
            if !skies.path.is_empty() {
                self.loader.ask(Wanted::Sky(skies.path.clone()));
            }
        }
        if std::mem::take(&mut skies.differs) {
            self.renderer.set_backdrop(skies.known.as_ref())?;
            self.fresh = true;
            #[cfg(not(feature = "live"))]
            {
                skies.known = None;
            }
        }
        self.renderer.set_own_air(super::own_air::of(world));
        #[cfg(feature = "rays")]
        self.renderer
            .set_indoors(super::own_air::indoors(world, self.lamps.beam));
        self.renderer
            .turn_backdrop(picture.sky_turn.to_radians(), picture.sky_light);
        let effects = if plain {
            Effects::default()
        } else {
            let own = effects(picture, self.skies.acting);
            let reel = world.resource::<Reel>();
            Effects {
                motion_blur: reel.map_or(own.motion_blur, |reel| reel.blur(own.motion_blur)),
                ..own
            }
        };
        self.renderer.set_effects(effects)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_core::math::Vec3;

    #[test]
    fn a_plain_picture_asks_for_no_effect() {
        assert_eq!(effects(&Picture::default(), true), Effects::default());
    }

    #[test]
    fn movement_is_blurred_only_in_the_game() {
        let picture = Picture {
            blur: 0.5,
            ..Picture::default()
        };
        assert_eq!(effects(&picture, true).motion_blur, 0.5);
        assert_eq!(effects(&picture, false).motion_blur, 0.0);
    }

    #[test]
    fn a_jump_or_a_sharp_turn_is_a_cut_and_a_step_is_not() {
        let eye = |from, forward| Eye {
            from,
            forward,
            angle: 1.0,
            lean: None,
        };
        let begin = eye(Vec3::ZERO, Vec3::NEG_Z);
        assert!(!is_cut(&begin, &eye(Vec3::X, Vec3::NEG_Z)));
        assert!(is_cut(&begin, &eye(Vec3::X * 9.0, Vec3::NEG_Z)));
        assert!(is_cut(&begin, &eye(Vec3::ZERO, Vec3::X)));
    }
}

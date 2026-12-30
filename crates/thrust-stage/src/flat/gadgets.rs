use super::{Flat, Frame, PICTURE, Piece, ROUND, quad};
use crate::eye::{Known, matrix_of};
use thrust_core::math::{Affine3A, Quat, Vec2, Vec3};
use thrust_core::{QuickMap, Result};
use thrust_ecs::{Entity, World};
use thrust_play::{
    Appear, Bar, Choice, Clock, Drag, Entry, Feel, Figure, Gauge, Press, Sprite, Style, Text, Tick, Toggle,
    anchored,
};

const TICK: f32 = 0.56;
const RING: usize = 64;
const ASLEEP: f32 = 0.4;
const RAISED: i32 = 10_000;
const FAINT: f32 = 0.22;
const EDGE: f32 = 0.2;
const WIDEST: f32 = 17.0;

pub(super) struct Manner {
    pub shift: Vec2,
    pub grown: Option<(Vec3, f32)>,
    pub clear: f32,
    pub reveal: f32,
    pub lift: i32,
    pub held: bool,
}

impl Manner {
    pub fn moved(&self, matrix: Affine3A) -> Affine3A {
        let own = Affine3A::from_translation(self.shift.extend(0.0)) * matrix;
        let Some((middle, size)) = self.grown else {
            return own;
        };
        Affine3A::from_translation(middle)
            * Affine3A::from_scale(Vec3::splat(size))
            * Affine3A::from_translation(-middle)
            * own
    }
}

#[derive(Default)]
pub(super) struct Entries {
    since: QuickMap<Entity, f32>,
    next: QuickMap<Entity, f32>,
    any: bool,
    plays: bool,
}

impl Entries {
    pub fn begin(&mut self, world: &mut World) -> Result<()> {
        self.any = !crate::widgets::all::<Appear>(world)?.is_empty()
            || !crate::widgets::all::<Drag>(world)?.is_empty()
            || !crate::widgets::all::<Press>(world)?.is_empty();
        self.plays = world.resource::<Clock>().is_some_and(|clock| clock.step > 0);
        self.since = std::mem::take(&mut self.next);
        Ok(())
    }

    pub fn manner(
        &mut self,
        world: &World,
        places: &Known,
        entity: Entity,
        (now, frame): (f32, &Frame),
        middle: impl Fn(Entity) -> Vec3,
    ) -> Manner {
        let mut manner = Manner {
            shift: Vec2::ZERO,
            grown: None,
            clear: 1.0,
            reveal: 1.0,
            lift: 0,
            held: false,
        };
        if !self.any {
            return manner;
        }
        let path = std::iter::once(entity).chain(crate::widgets::above(world, places, entity));
        for own in path {
            if world.get::<Press>(own).is_some_and(|press| press.off) && world.get::<Feel>(own).is_none() {
                manner.clear *= ASLEEP;
            }
            if let Some(drag) = world.get::<Drag>(own).filter(|drag| drag.held) {
                manner.shift += drag.shift;
                manner.lift = RAISED;
                manner.held = true;
            }
            let Some(appear) = world.get::<Appear>(own).filter(|_| self.plays) else {
                continue;
            };
            let since = self.since.get(&own).copied().unwrap_or(now);
            self.next.insert(own, since);
            let share = appear.share(now - since);
            match appear.entry {
                Entry::Grow => {
                    manner.grown = Some((middle(own), share.max(0.01)));
                    manner.clear *= share;
                }
                Entry::Letters => manner.reveal *= share,
                Entry::Fade => manner.clear *= share,
                _ => manner.shift += appear.way() * frame.half * 2.0 * (1.0 - share),
            }
        }
        manner
    }
}

fn axes(matrix: &Affine3A) -> Option<(Affine3A, Vec2)> {
    let across = matrix.transform_vector3(Vec3::X);
    let up = matrix.transform_vector3(Vec3::Y);
    let size = Vec2::new(across.length(), up.length());
    if size.min_element() <= 0.0 {
        return None;
    }
    let mut own = *matrix;
    own.matrix3.x_axis = (across / size.x).into();
    own.matrix3.y_axis = (up / size.y).into();
    Some((own, size))
}

pub(super) fn felt(world: &World, entity: Entity, color: Vec3, picture: &str) -> (Vec3, String) {
    let toggle = world.get::<Toggle>(entity);
    let on = toggle.is_some_and(|toggle| toggle.on);
    let color = match toggle {
        Some(toggle) if toggle.on && toggle.tick == Tick::Whole => toggle.color,
        _ => color,
    };
    let Some(feel) = world.get::<Feel>(entity) else {
        return (color, picture.to_owned());
    };
    let press = world.get::<Press>(entity);
    let (over, down, off) = press.map_or((feel.was_over, false, false), |press| {
        (press.over, press.down, press.off)
    });
    let (own, file) = match (off, down, over, on) {
        (true, ..) => (feel.off_color, &feel.off_picture),
        (_, true, ..) => (feel.down_color, &feel.down_picture),
        (_, _, true, _) => (feel.over_color, &feel.over_picture),
        (_, _, _, true) => (feel.on_color, &feel.on_picture),
        _ => return (color, picture.to_owned()),
    };
    if picture.is_empty() && file.is_empty() {
        (own, String::new())
    } else if file.is_empty() {
        (color, picture.to_owned())
    } else {
        (color, file.clone())
    }
}

pub(super) fn is_button(world: &World, entity: Entity) -> bool {
    let marked = world
        .get::<Toggle>(entity)
        .is_some_and(|toggle| toggle.tick != Tick::Whole || !toggle.on);
    world.get::<Press>(entity).is_some() && !marked && world.get::<Choice>(entity).is_none()
}

fn is_fixed(world: &World, entity: Entity) -> bool {
    let sprite = world.get::<Sprite>(entity).is_some_and(|own| own.on_screen);
    sprite || world.get::<Text>(entity).is_some_and(|own| own.on_screen)
}

pub(super) fn aside(
    world: &World,
    places: &Known,
    entity: Entity,
    (matrix, is_laid): (&Affine3A, bool),
    frame: &Frame,
) -> f32 {
    if is_laid || !(frame.game && frame.anchors) || !is_fixed(world, entity) {
        return 0.0;
    }
    let holds = |own: &Entity| {
        let wide = matrix_of(world, places, *own).matrix3.x_axis.length();
        is_fixed(world, *own) && (world.get::<Sprite>(*own).is_none() || wide < WIDEST)
    };
    let above = crate::widgets::above(world, places, entity);
    let top = above.into_iter().rfind(holds);
    let at = top.map_or(matrix.translation.x, |top| {
        matrix_of(world, places, top).translation.x
    });
    anchored(at, frame.half.x / frame.glass.1) - at
}

impl Flat {
    fn put(&mut self, layer: i32, (page, own): (u32, &Affine3A), (at, half): (Vec2, Vec2), ink: Ink) {
        self.pieces.push(Piece {
            layer,
            page,
            foot: 0.0,
            quad: quad(own, at, half, ink.kind, ink.source, ink.color),
        });
    }

    fn round(&mut self, layer: i32, own: &Affine3A, (at, half): (Vec2, Vec2), corner: f32, color: [f32; 4]) {
        let corner = corner.min(half.min_element());
        let ink = Ink {
            kind: [ROUND, corner],
            source: [0.0; 4],
            color,
        };
        self.put(layer, (0, own), (at, half), ink);
    }

    pub(super) fn tick(
        &mut self,
        matrix: &Affine3A,
        toggle: &Toggle,
        (layer, opacity): (i32, f32),
        style: Option<Style>,
    ) -> f32 {
        let Some((own, size)) = axes(matrix).filter(|_| toggle.tick != Tick::Whole) else {
            return 0.0;
        };
        let high = size.y * TICK;
        let wide = if toggle.tick == Tick::Switch {
            high * 1.8
        } else {
            high
        };
        let gap = size.y * EDGE;
        let side = if toggle.at_right { 1.0 } else { -1.0 };
        let x = if size.x < wide + gap * 3.0 {
            0.0
        } else {
            side * (size.x * 0.5 - gap - wide * 0.5)
        };
        let color = style.map_or(toggle.color, |style| style.button);
        let [red, green, blue] = if toggle.on { color } else { Vec3::splat(0.34) }.to_array();
        let half = Vec2::new(wide, high) * 0.5;
        let square = style.is_some_and(|style| style.square);
        let corner = match toggle.tick {
            Tick::Check if square => high * 0.05,
            Tick::Check => high * 0.25,
            _ => high * 0.5,
        };
        let at = Vec2::new(x, 0.0);
        self.round(layer, &own, (at, half), corner, [red, green, blue, opacity]);
        let white = [1.0, 1.0, 1.0, opacity];
        match toggle.tick {
            Tick::Switch => {
                let way = if toggle.on { 1.0 } else { -1.0 };
                let knob = Vec2::splat(high * 0.4);
                let at = Vec2::new(x + way * (wide - high) * 0.5, 0.0);
                self.round(layer, &own, (at, knob), knob.x, white);
            }
            Tick::Check if toggle.on => {
                let points = [[-0.24, 0.0], [-0.07, -0.18], [0.25, 0.18]];
                let points = points.map(|[across, up]| at + Vec2::new(across, up) * high);
                for pair in points.windows(2) {
                    self.line(layer, &own, [pair[0], pair[1]], high * 0.075, white);
                }
            }
            Tick::Dot => {
                let knob = Vec2::splat(high * if toggle.on { 0.22 } else { 0.38 });
                let ink = if toggle.on {
                    white
                } else {
                    [0.16, 0.17, 0.2, opacity]
                };
                self.round(layer, &own, (at, knob), knob.x, ink);
            }
            _ => {}
        }
        if toggle.at_right { 0.0 } else { wide + gap }
    }

    fn line(&mut self, layer: i32, own: &Affine3A, [from, to]: [Vec2; 2], thick: f32, color: [f32; 4]) {
        let way = to - from;
        let turn = Affine3A::from_rotation_translation(
            Quat::from_rotation_z(way.y.atan2(way.x)),
            ((from + to) * 0.5).extend(0.0),
        );
        let half = Vec2::new(way.length() * 0.5 + thick, thick);
        self.round(layer, &(*own * turn), (Vec2::ZERO, half), thick, color);
    }

    pub(super) fn arrows(&mut self, matrix: &Affine3A, choice: &Choice, (layer, color): (i32, [f32; 4])) {
        let Some((own, size)) = axes(matrix) else { return };
        let last = choice.list().count() as u32;
        for (side, ends) in [(-1.0, choice.chosen <= 1), (1.0, choice.chosen >= last)] {
            let mut ink = color;
            if ends && !choice.wraps {
                ink[3] *= FAINT;
            }
            let high = size.y * 0.16;
            let x = side * (size.x * 0.5 - size.y * 0.42);
            let tip = Vec2::new(x + side * high * 0.5, 0.0);
            for up in [1.0, -1.0] {
                let end = Vec2::new(x - side * high * 0.5, up * high);
                self.line(layer, &own, [end, tip], size.y * 0.04, ink);
            }
        }
    }

    pub(super) fn gauge(&mut self, matrix: &Affine3A, sprite: &Sprite, bar: &Bar, color: Vec3) {
        let Some((own, size)) = axes(matrix) else { return };
        let [red, green, blue] = color.to_array();
        let opacity = sprite.opacity.clamp(0.0, 1.0);
        let ink = [red, green, blue, opacity];
        match bar.gauge {
            Gauge::Ring => {
                let radius = size.min_element() * 0.5;
                let thick = radius * 0.1;
                let middle = radius - thick * 2.2;
                let long = middle * std::f32::consts::PI / RING as f32 * 1.12;
                for step in 0..RING {
                    let share = (step as f32 + 0.5) / RING as f32;
                    let mut own_ink = ink;
                    own_ink[3] *= if share <= bar.share() { 1.0 } else { FAINT };
                    let turn = -share * std::f32::consts::TAU;
                    let place = Affine3A::from_rotation_z(turn);
                    let at = (Vec2::new(0.0, middle), Vec2::new(long, thick));
                    self.round(sprite.layer, &(own * place), at, 0.0, own_ink);
                }
            }
            Gauge::Pieces => {
                let count = bar.pieces.clamp(1, 100);
                let upright = size.y > size.x;
                let (long, high) = if upright {
                    (size.y, size.x)
                } else {
                    (size.x, size.y)
                };
                let each = long / count as f32;
                let half = Vec2::splat(each.min(high) * 0.42);
                let square = [each, high].iter().fold(0.0_f32, |most, side| most.max(*side));
                let half = if bar.picture.is_empty() && !upright {
                    Vec2::new(each * 0.42, high * 0.36).min(Vec2::splat(square))
                } else {
                    half
                };
                for place in 0..count {
                    let along = (place as f32 + 0.5) * each - long * 0.5;
                    let at = if upright {
                        Vec2::new(0.0, along)
                    } else {
                        Vec2::new(along, 0.0)
                    };
                    let full = (bar.share() * count as f32 - place as f32).clamp(0.0, 1.0);
                    let clear = FAINT + (1.0 - FAINT) * full;
                    let shown = if bar.picture.is_empty() {
                        None
                    } else {
                        self.cell(&bar.picture, [0, 0], [1, 1])
                    };
                    match shown {
                        Some(shown) => {
                            let ink = Ink {
                                kind: [PICTURE, 0.0],
                                source: shown.source,
                                color: [1.0, 1.0, 1.0, opacity * clear],
                            };
                            self.put(sprite.layer, (shown.page, &own), (at, half), ink);
                        }
                        None => {
                            let round = if sprite.figure == Figure::Square {
                                0.0
                            } else {
                                0.35
                            };
                            let mut own_ink = ink;
                            own_ink[3] *= clear;
                            let corner = half.min_element() * round;
                            self.round(sprite.layer, &own, (at, half), corner, own_ink);
                        }
                    }
                }
            }
            Gauge::Line | Gauge::Column => {}
        }
    }
}

struct Ink {
    kind: [f32; 2],
    source: [f32; 4],
    color: [f32; 4],
}

use super::Me;
use crate::{
    Body, Button, Controls, Figure, Name, Place, Press, Radio, SCREEN, Sprite, Stroke, Text, Thing, TileKind,
    Tiles, Touches, anchored, is_meant,
};
use std::cmp::Ordering;
use thrust_core::math::{Affine3A, Mat3, Vec2, Vec3};
use thrust_ecs::Entity;

const NEAR: f32 = 0.04;
const DEEPEST: usize = 16;
pub(super) const EXACT: char = '\u{1}';

fn button(name: &str) -> Option<Button> {
    Some(match name {
        "up" => Button::Forward,
        "down" => Button::Back,
        "left" => Button::Left,
        "right" => Button::Right,
        "space" => Button::Jump,
        "shift" => Button::Run,
        "E" => Button::Use,
        "enter" => Button::Accept,
        "mouse" => Button::Click,
        "right mouse" => Button::Aim,
        _ => return None,
    })
}

pub fn is_called(own: &str, name: &str) -> bool {
    let rest = own.strip_prefix(name);
    rest.is_some_and(|rest| {
        let number = rest.strip_prefix(' ').unwrap_or("x");
        rest.is_empty() || (!number.is_empty() && number.bytes().all(|letter| letter.is_ascii_digit()))
    })
}

impl Me<'_> {
    pub(crate) fn spot(&self) -> Option<Vec3> {
        self.matrix(self.own).map(|matrix| matrix.translation.into())
    }

    pub(crate) fn spot_at(&self, entity: Entity) -> Option<Vec3> {
        self.matrix(entity).map(|matrix| matrix.translation.into())
    }

    fn matrix(&self, entity: Entity) -> Option<Affine3A> {
        let mut matrix = self.world.get::<Place>(entity)?.matrix();
        let mut above = self.world.get::<Thing>(entity).map_or(0, |thing| thing.parent);
        for _ in 0..DEEPEST {
            if above == 0 {
                break;
            }
            let Some(parent) = self.thing_of(above) else {
                break;
            };
            matrix = self
                .world
                .get::<Place>(parent)
                .map_or(Affine3A::IDENTITY, Place::matrix)
                * matrix;
            above = self.world.get::<Thing>(parent).map_or(0, |thing| thing.parent);
        }
        Some(matrix)
    }

    pub(super) fn bounds(&self, entity: Entity) -> Option<[Vec3; 2]> {
        let matrix = self.matrix(entity)?;
        let center = Vec3::from(matrix.translation);
        let mut half = Mat3::from(matrix.matrix3).abs() * Vec3::splat(0.5);
        if self.flat {
            half.z = 1.0;
        }
        Some([center - half, center + half])
    }

    fn is_round(&self, entity: Entity) -> bool {
        let sprite = self.world.get::<Sprite>(entity);
        self.flat && sprite.is_some_and(|sprite| sprite.figure == Figure::Circle)
    }

    pub(crate) fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = Entity> + 'a {
        let exact = name.strip_prefix(EXACT).and_then(|id| id.parse().ok());
        let exact = exact.and_then(Entity::from_bits);
        let own = self.own;
        let all = exact.is_none().then(|| self.all_meant(name));
        let exact = exact.filter(|entity| *entity != own && self.world.contains(*entity));
        exact.into_iter().chain(all.into_iter().flatten())
    }

    pub(crate) fn itself(&self, name: &str) -> Option<Entity> {
        is_meant(self.world, self.own, name).then_some(self.own)
    }

    pub(crate) fn shown(&self) -> String {
        let name = self.world.get::<Name>(self.own);
        name.map_or_else(|| "this thing".into(), |name| format!("`{}`", name.text))
    }

    pub(crate) fn all_heard(&self) -> Vec<String> {
        let radio = self.world.resource::<Radio>();
        let all = radio.map(|radio| {
            let told = radio.told(self.own).map(str::to_owned);
            radio.heard.iter().cloned().chain(told).collect()
        });
        all.unwrap_or_default()
    }

    pub fn letters(&self, message: &str) -> Vec<String> {
        let radio = self.world.resource::<Radio>();
        radio
            .map(|radio| radio.letters(self.own, message))
            .unwrap_or_default()
    }

    pub(crate) fn met(&self, name: &str, near: &mut Vec<Entity>) -> Vec<Entity> {
        let physical = self.world.get::<Body>(self.own).is_some();
        let mut now: Vec<Entity> = if !name.is_empty() {
            self.named(name).filter(|other| self.meets(*other)).collect()
        } else if physical {
            Vec::new()
        } else {
            let others = self.world.entities().filter(|other| *other != self.own);
            let seen = others.filter(|other| self.world.get::<Sprite>(*other).is_some());
            seen.filter(|other| self.meets(*other)).collect()
        };
        if physical && let Some(touches) = self.world.resource::<Touches>() {
            let others = touches.list.iter().filter_map(|touch| touch.other(self.own));
            let others = others.filter(|other| name.is_empty() || is_meant(self.world, *other, name));
            for other in others {
                if !now.contains(&other) {
                    now.push(other);
                }
            }
        }
        let fresh = now
            .iter()
            .copied()
            .filter(|other| !near.contains(other))
            .collect();
        *near = now;
        fresh
    }

    pub(crate) fn find(&self, name: &str) -> Option<Entity> {
        let own = self.position();
        let away = |entity: &Entity| {
            let matrix = self.matrix(*entity);
            matrix.map_or(f32::MAX, |matrix| {
                Vec3::from(matrix.translation).distance_squared(own)
            })
        };
        let (mut nearest, mut same) = (None, false);
        for entity in self.named(name) {
            let far = away(&entity);
            match nearest.map_or(Ordering::Less, |(_, least): (_, f32)| far.total_cmp(&least)) {
                Ordering::Less => (nearest, same) = (Some((entity, far)), false),
                Ordering::Equal => same = true,
                Ordering::Greater => {}
            }
        }
        let (entity, least) = nearest?;
        if !same {
            return Some(entity);
        }
        let mut all = self.world.entities();
        all.find(|other| {
            *other != self.own && is_meant(self.world, *other, name) && away(other).total_cmp(&least).is_eq()
        })
    }

    pub(super) fn away(&self, name: &str) -> Option<f32> {
        let own = self.position();
        let spots = self.named(name).filter_map(|entity| self.spot_at(entity));
        spots
            .map(|spot| spot.distance_squared(own))
            .min_by(f32::total_cmp)
    }

    pub(super) fn spot_of(&self, name: &str) -> Option<Vec3> {
        if name == "mouse" {
            return Some(self.mouse().extend(self.position().z));
        }
        self.matrix(self.find(name)?)
            .map(|matrix| matrix.translation.into())
    }

    fn meets(&self, other: Entity) -> bool {
        let (Some([low, high]), Some(matrix)) = (self.bounds(self.own), self.matrix(other)) else {
            return false;
        };
        if let Some(tiles) = self.world.get::<Tiles>(other) {
            let back = matrix.inverse();
            let corners = [low, high].map(|corner| back.transform_point3(corner).truncate());
            let (low, high) = (corners[0].min(corners[1]), corners[0].max(corners[1]));
            let held = |cell| TileKind::of(&tiles.kinds, cell) != TileKind::Air;
            return Tiles::blocks_of(&tiles.map, held).iter().any(|[from, to]| {
                low.x < to.x + NEAR && high.x > from.x - NEAR && low.y < to.y + NEAR && high.y > from.y - NEAR
            });
        }
        let Some([other_low, other_high]) = self.bounds(other) else {
            return false;
        };
        let apart = (low - other_high).max(other_low - high).max_element();
        if apart > NEAR {
            return false;
        }
        match (self.is_round(self.own), self.is_round(other)) {
            (false, false) => true,
            (true, true) => {
                let reach = (high.x - low.x + other_high.x - other_low.x) * 0.5;
                let between = (low + high - other_low - other_high).truncate() * 0.5;
                between.length() <= reach + NEAR
            }
            (own, _) => {
                let (ball, wall) = if own {
                    ([low, high], [other_low, other_high])
                } else {
                    ([other_low, other_high], [low, high])
                };
                let middle = (ball[0] + ball[1]).truncate() * 0.5;
                let near = middle.clamp(wall[0].truncate(), wall[1].truncate());
                near.distance(middle) <= (ball[1].x - ball[0].x) * 0.5 + NEAR
            }
        }
    }

    pub fn touches(&self, name: &str) -> bool {
        match name {
            "" => false,
            "mouse" => match self.world.get::<Press>(self.own) {
                Some(press) => press.over,
                None => self.under_mouse(),
            },
            "edge" => match (self.view(), self.bounds(self.own)) {
                (Some([low, high]), Some([own_low, own_high])) => {
                    own_low.x <= low.x || own_high.x >= high.x || own_low.y <= low.y || own_high.y >= high.y
                }
                _ => false,
            },
            name => self.named(name).any(|other| self.meets(other)),
        }
    }

    pub fn distance(&self, name: &str) -> f32 {
        self.spot_of(name).map_or(1e6, |spot| {
            let way = spot - self.position();
            if self.flat {
                way.truncate().length()
            } else {
                way.length()
            }
        })
    }

    pub fn count(&self, name: &str) -> f32 {
        let own = is_meant(self.world, self.own, name);
        self.named(name).count() as f32 + f32::from(u8::from(own))
    }

    pub(super) fn view(&self) -> Option<[Vec2; 2]> {
        let controls = self.world.resource::<Controls>()?;
        (self.flat && controls.half != Vec2::ZERO)
            .then(|| [controls.middle - controls.half, controls.middle + controls.half])
    }

    pub fn mouse(&self) -> Vec2 {
        self.world
            .resource::<Controls>()
            .map_or(Vec2::ZERO, |controls| controls.point)
    }

    fn under_mouse(&self) -> bool {
        let mut at = self.mouse();
        let sprite = self.world.get::<Sprite>(self.own).map(|own| own.on_screen);
        let text = self.world.get::<Text>(self.own).map(|own| own.on_screen);
        let on_screen = sprite.or(text).unwrap_or(false);
        if on_screen && let Some(controls) = self.world.resource::<Controls>() {
            let scale = (controls.half.y / (SCREEN * 0.5)).max(1e-6);
            let own = self.matrix(self.own).map_or(0.0, |own| own.translation.x);
            at = (at - controls.middle) / scale;
            at.x -= anchored(own, controls.half.x / scale) - own;
        }
        (self.flat || on_screen)
            && self
                .bounds(self.own)
                .is_some_and(|[low, high]| at.x >= low.x && at.x <= high.x && at.y >= low.y && at.y <= high.y)
    }

    pub fn clicked(&self) -> bool {
        match self.world.get::<Press>(self.own) {
            Some(press) => press.clicked,
            None if self.flat => self.pressed("mouse") && self.under_mouse(),
            None => {
                let aimed = self
                    .world
                    .resource::<Controls>()
                    .and_then(|controls| controls.aimed);
                self.pressed("mouse") && (aimed == Some(self.own) || self.under_mouse())
            }
        }
    }

    fn stroke(&self, key: &str, stroke: Stroke) -> bool {
        let controls = self.world.resource::<Controls>();
        controls.is_some_and(|controls| match button(key) {
            Some(button) => controls.button(button, stroke),
            None => controls.key(key, stroke),
        })
    }

    pub fn holds(&self, key: &str) -> bool {
        self.stroke(key, Stroke::Held)
    }

    pub fn pressed(&self, key: &str) -> bool {
        self.stroke(key, Stroke::Pressed)
    }

    pub fn released(&self, key: &str) -> bool {
        self.stroke(key, Stroke::Released)
    }

    pub fn key(&self, key: &str, state: &str) -> bool {
        match state {
            "pressed" => self.pressed(key),
            "released" => self.released(key),
            "not held" => !self.holds(key),
            _ => self.holds(key),
        }
    }

    pub fn mouse_on(&self, what: &str) -> bool {
        if what == "clicked" {
            return self.clicked();
        }
        let over = match self.world.get::<Press>(self.own) {
            Some(press) => press.over,
            None => self.under_mouse() || (!self.flat && self.is_aimed()),
        };
        over && match what {
            "held down" => self.holds("mouse"),
            "released" => self.released("mouse"),
            "clicked with the right button" => self.pressed("right mouse"),
            _ => true,
        }
    }

    fn is_aimed(&self) -> bool {
        let controls = self.world.resource::<Controls>();
        controls.is_some_and(|controls| controls.aimed == Some(self.own))
    }

    pub fn keys_way(&self, side: &str) -> f32 {
        let way = self.world.resource::<Controls>().map(|controls| controls.walk());
        way.map_or(0.0, |way| if side == "sideways" { way.x } else { -way.z })
    }

    pub fn heard(&self, message: &str) -> bool {
        self.world.resource::<Radio>().is_some_and(|radio| {
            radio.heard(message)
                || radio
                    .told(self.own)
                    .any(|own| crate::is_same_message(own, message))
        })
    }

    pub fn grounded(&self) -> bool {
        self.world.get::<Body>(self.own).is_some_and(|body| body.grounded)
    }

    pub fn speed(&self) -> Vec3 {
        self.world
            .get::<Body>(self.own)
            .map_or(Vec3::ZERO, |body| body.velocity)
    }
}

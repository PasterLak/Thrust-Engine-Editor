use super::{CopyPart, copy_part};
use crate::{
    Actor, Bar, Body, Button, Camera, CameraArm, Car, CharacterController, Chase, Clock, Controls, Effect,
    Field, Figure, Joint, Lamp, Land, Level, Look, Menu, Motion, Name, Place, Press, Radio, Signals, Sound,
    Space, Sparks, Speech, Sprite, Text, Tiles, Track, Tracked, Walker, Wheel,
};
use thrust_core::EventLog;
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::{Component, Entity, World};

const FOREVER: f32 = 1e9;
const ENGINE: [CopyPart; 63] = [
    copy_part::<crate::Collider>,
    copy_part::<crate::Outline>,
    copy_part::<crate::MoveRules>,
    copy_part::<crate::Shatters>,
    copy_part::<crate::Synced>,
    copy_part::<crate::WorldPanel>,
    copy_part::<crate::Toggle>,
    copy_part::<crate::Choice>,
    copy_part::<crate::Feel>,
    copy_part::<crate::Tip>,
    copy_part::<crate::Drag>,
    copy_part::<crate::Holder>,
    copy_part::<crate::Thumb>,
    copy_part::<crate::Appear>,
    copy_part::<crate::Each>,
    copy_part::<crate::Profile>,
    copy_part::<crate::Lens>,
    copy_part::<crate::Scatter>,
    copy_part::<crate::Decals>,
    copy_part::<Signals>,
    copy_part::<Land>,
    copy_part::<Walker>,
    copy_part::<Effect>,
    copy_part::<crate::Plume>,
    copy_part::<crate::Stir>,
    copy_part::<crate::Cloth>,
    copy_part::<crate::Pinch>,
    copy_part::<crate::Bones>,
    copy_part::<crate::Fingers>,
    copy_part::<crate::Grasp>,
    copy_part::<crate::Handheld>,
    copy_part::<Actor>,
    copy_part::<crate::Backdrop>,
    copy_part::<crate::Polygon>,
    copy_part::<crate::Dock>,
    copy_part::<crate::Rows>,
    copy_part::<crate::Style>,
    copy_part::<Name>,
    copy_part::<Place>,
    copy_part::<Look>,
    copy_part::<Sprite>,
    copy_part::<Text>,
    copy_part::<Tiles>,
    copy_part::<Body>,
    copy_part::<Joint>,
    copy_part::<Car>,
    copy_part::<Wheel>,
    copy_part::<Chase>,
    copy_part::<Sound>,
    copy_part::<Press>,
    copy_part::<CharacterController>,
    copy_part::<CameraArm>,
    copy_part::<Sparks>,
    copy_part::<Lamp>,
    copy_part::<Camera>,
    copy_part::<Speech>,
    copy_part::<Track>,
    copy_part::<Tracked>,
    copy_part::<Bar>,
    copy_part::<Field>,
    copy_part::<Menu>,
    copy_part::<crate::Mind>,
    copy_part::<crate::Formulas>,
];

pub struct Me<'w> {
    pub(crate) world: &'w mut World,
    pub(crate) own: Entity,
    copies: &'static [CopyPart],
    pub(super) alone: bool,
    pub made: bool,
    pub copied: bool,
    pub gone: bool,
    pub flat: bool,
    pub delta: f32,
    pub time: f32,
    pub(crate) twins: Vec<Entity>,
}

fn towards(from: Vec3, to: Vec3, step: f32) -> Vec3 {
    let way = to - from;
    if way.length() <= step {
        to
    } else {
        from + way.normalize_or_zero() * step
    }
}

impl<'w> Me<'w> {
    pub fn outside(world: &'w mut World, own: Entity) -> Self {
        super::names::look(world);
        let copied = Self::is_copy(world, own);
        Self {
            alone: true,
            ..Self::new(world, own, &[], [false, copied])
        }
    }

    pub fn whole(&mut self) -> (&mut World, Entity) {
        self.distrust();
        (self.world, self.own)
    }

    pub(crate) fn fresh(world: &'w mut World, own: Entity) -> Self {
        super::names::look_once(world);
        Self::new(world, own, &[], [false; 2])
    }

    pub(crate) fn new(
        world: &'w mut World,
        own: Entity,
        copies: &'static [CopyPart],
        [made, copied]: [bool; 2],
    ) -> Self {
        let flat = world.resource::<Space>().is_some_and(|space| space.flat);
        let clock = world.resource::<Clock>();
        let (delta, time) = clock.map_or((0.0, 0.0), |clock| (clock.delta, clock.time));
        Self {
            world,
            own,
            copies,
            alone: false,
            made,
            copied,
            gone: false,
            flat,
            delta,
            time,
            twins: Vec::new(),
        }
    }

    pub(crate) fn turn_to(&mut self, own: Entity, [made, copied]: [bool; 2]) {
        (self.own, self.made, self.copied, self.gone) = (own, made, copied, false);
    }

    pub(crate) fn change<T: Component>(&mut self, work: impl FnOnce(&mut T)) -> bool {
        match self.world.get_mut::<T>(self.own) {
            Some(mut part) => {
                work(&mut part);
                true
            }
            None => false,
        }
    }

    pub(crate) fn drive(&mut self, work: impl FnOnce(&mut Body)) -> bool {
        self.change::<Body>(|body| {
            let was = (body.velocity, body.spin);
            work(body);
            if !(body.velocity.is_finite() && body.spin.is_finite()) {
                (body.velocity, body.spin) = was;
            }
        })
    }

    pub(super) fn lay(&mut self, work: impl FnOnce(&mut Place)) {
        self.change::<Place>(|place| {
            let was = (place.rotation, place.scale);
            work(place);
            if !(place.rotation.is_finite() && place.scale.is_finite()) {
                (place.rotation, place.scale) = was;
            }
        });
    }

    pub(super) fn needs<T: Component + Default>(&mut self) {
        if self.world.get::<T>(self.own).is_none() {
            let _ = self.world.insert(self.own, (T::default(),));
        }
    }

    pub fn position(&self) -> Vec3 {
        self.world
            .get::<Place>(self.own)
            .map_or(Vec3::ZERO, |place| place.position)
    }

    pub fn put(&mut self, position: Vec3) {
        if position.is_finite() {
            self.change::<Place>(|place| place.position = position);
        }
    }

    pub fn shift(&mut self, x: f32, y: f32, z: f32) {
        self.put(self.position() + Vec3::new(x, y, z));
    }

    pub fn set_x(&mut self, x: f32) {
        self.put(self.position().with_x(x));
    }

    pub fn set_y(&mut self, y: f32) {
        self.put(self.position().with_y(y));
    }

    pub fn set_z(&mut self, z: f32) {
        self.put(self.position().with_z(z));
    }

    pub(super) fn ahead(&self) -> Vec3 {
        let Some(place) = self.world.get::<Place>(self.own) else {
            return Vec3::X;
        };
        if self.flat {
            place.turn() * Vec3::X
        } else {
            place.forward()
        }
    }

    pub fn forward(&mut self, steps: f32) {
        self.put(self.position() + self.ahead() * steps);
    }

    pub fn turn(&mut self, degrees: f32) {
        let flat = self.flat;
        self.lay(|place| {
            if flat {
                place.rotation.z = (place.rotation.z - degrees).rem_euclid(360.0);
            } else {
                place.rotation.y = (place.rotation.y - degrees).rem_euclid(360.0);
            }
        });
    }

    pub fn direction(&self) -> f32 {
        let turn = self
            .world
            .get::<Place>(self.own)
            .map_or(Vec3::ZERO, |place| place.rotation);
        if self.flat { turn.z } else { turn.y }
    }

    pub fn set_direction(&mut self, degrees: f32) {
        let flat = self.flat;
        self.lay(|place| {
            if flat {
                place.rotation.z = degrees;
            } else {
                place.rotation.y = degrees;
            }
        });
    }

    pub fn go_to(&mut self, name: &str) {
        if let Some(spot) = self.spot_of(name) {
            self.put(spot);
        }
    }

    pub fn glide(&mut self, left: f32, to: [f32; 3]) {
        let from = self.position();
        let part = if left <= self.delta + 1e-5 {
            1.0
        } else {
            self.delta / left
        };
        self.put(from + (Vec3::from(to) - from) * part);
    }

    pub fn follow(&mut self, name: &str, speed: f32) {
        if let Some(mut spot) = self.spot_of(name) {
            let from = self.position();
            if self.flat {
                spot.z = from.z;
            } else {
                spot.y = from.y;
            }
            self.put(towards(from, spot, speed.max(0.0) * self.delta));
        }
    }

    pub fn walk_to(&mut self, name: &str) {
        self.needs::<Walker>();
        self.change::<Walker>(|walker| walker.walk_to(name));
    }

    pub fn stop_walking(&mut self) {
        self.change::<Walker>(Walker::stop);
    }

    pub fn has_arrived(&self) -> bool {
        self.world
            .get::<Walker>(self.own)
            .is_some_and(|walker| walker.arrived)
    }

    pub fn trail(&mut self, name: &str, softness: f32) {
        if let Some(mut spot) = self.spot_of(name) {
            let from = self.position();
            if self.flat {
                spot.z = from.z;
            }
            let part = 1.0 - (-self.delta / softness.max(0.001)).exp();
            self.put(from + (spot - from) * part);
        }
    }

    fn keys(&self) -> Vec3 {
        let way = self
            .world
            .resource::<Controls>()
            .map_or(Vec3::ZERO, Controls::walk);
        if self.flat {
            Vec3::new(way.x, -way.z, 0.0)
        } else {
            way
        }
    }

    pub fn walk(&mut self, speed: f32) {
        let (way, flat) = (self.keys() * speed, self.flat);
        let pushed = self.drive(|body| {
            body.velocity.x = way.x;
            if flat {
                body.velocity.y = way.y;
            } else {
                body.velocity.z = way.z;
            }
        });
        if !pushed {
            self.put(self.position() + way * self.delta);
        }
    }

    pub fn run_and_jump(&mut self, speed: f32, jump: f32) {
        if self.world.get::<Body>(self.own).is_none() {
            let body = Body {
                upright: true,
                friction: 0.0,
                ..Body::default()
            };
            let _ = self.world.insert(self.own, (body,));
        }
        let controls = self.world.resource::<Controls>().copied().unwrap_or_default();
        let up = controls.pressed(Button::Jump) || (self.flat && controls.pressed(Button::Forward));
        let (way, flat) = (self.keys() * speed, self.flat);
        self.drive(|body| {
            body.velocity.x = way.x;
            if !flat {
                body.velocity.z = way.z;
            }
            if up && body.grounded {
                body.velocity.y = jump;
            }
        });
        if flat && way.x != 0.0 {
            self.mirror(way.x < 0.0);
        }
    }

    pub fn push(&mut self, x: f32, y: f32) {
        self.needs::<Body>();
        self.drive(|body| body.velocity += Vec3::new(x, y, 0.0));
    }

    pub fn set_speed(&mut self, x: f32, y: f32) {
        self.needs::<Body>();
        self.drive(|body| (body.velocity.x, body.velocity.y) = (x, y));
    }

    pub fn jump(&mut self, speed: f32) {
        self.needs::<Body>();
        self.drive(|body| {
            if body.grounded {
                body.velocity.y = speed;
            }
        });
    }

    pub fn hold_still(&mut self, still: bool) {
        self.change::<Body>(|body| body.motion = if still { Motion::Fixed } else { Motion::Free });
    }

    pub fn bounce(&mut self) {
        let Some([low, high]) = self.view() else {
            return;
        };
        let Some([own_low, own_high]) = self.bounds(self.own) else {
            return;
        };
        let out = [
            own_low.x < low.x,
            own_high.x > high.x,
            own_low.y < low.y,
            own_high.y > high.y,
        ];
        if out == [false; 4] {
            return;
        }
        let mut position = self.position();
        position.x += (low.x - own_low.x).max(0.0) - (own_high.x - high.x).max(0.0);
        position.y += (low.y - own_low.y).max(0.0) - (own_high.y - high.y).max(0.0);
        self.put(position);
        let turned = |mut way: Vec3| {
            if (out[0] && way.x < 0.0) || (out[1] && way.x > 0.0) {
                way.x = -way.x;
            }
            if (out[2] && way.y < 0.0) || (out[3] && way.y > 0.0) {
                way.y = -way.y;
            }
            way
        };
        if !self.change::<Body>(|body| body.velocity = turned(body.velocity)) {
            let way = turned(self.ahead());
            self.set_direction(way.y.atan2(way.x).to_degrees());
        }
    }

    pub fn stay_on_screen(&mut self) {
        if let (Some([low, high]), Some([own_low, own_high])) = (self.view(), self.bounds(self.own)) {
            let half = (own_high - own_low) * 0.5;
            let mut position = self.position();
            let inside = |value: f32, low: f32, high: f32| value.max(low).min(high.max(low));
            position.x = inside(position.x, low.x + half.x, high.x - half.x);
            position.y = inside(position.y, low.y + half.y, high.y - half.y);
            self.put(position);
        }
    }

    pub fn color(&mut self, red: f32, green: f32, blue: f32) {
        let color = Vec3::new(red, green, blue);
        self.change::<Look>(|look| look.color = color);
        self.change::<Sprite>(|sprite| sprite.color = color);
        self.change::<Text>(|text| text.color = color);
        self.change::<Lamp>(|lamp| lamp.color = color);
    }

    pub fn see_through(&mut self, percent: f32) {
        let opacity = (1.0 - percent / 100.0).clamp(0.0, 1.0);
        self.change::<Sprite>(|sprite| sprite.opacity = opacity);
    }

    pub fn grow(&mut self, percent: f32) {
        let factor = (1.0 + percent / 100.0).max(0.01);
        self.lay(|place| place.scale = (place.scale * factor).clamp_length(0.001, 1e4));
    }

    pub fn set_size(&mut self, size: f32) {
        self.lay(|place| {
            let most = place.scale.abs().max_element().max(1e-4);
            place.scale *= size.max(0.001) / most;
        });
    }

    pub fn size(&self) -> f32 {
        let place = self.world.get::<Place>(self.own);
        place.map_or(1.0, |place| place.scale.abs().max_element())
    }

    pub fn hide(&mut self, hidden: bool) {
        self.change::<Look>(|look| look.hidden = hidden);
        self.change::<Sprite>(|sprite| sprite.hidden = hidden);
        self.change::<Text>(|text| text.hidden = hidden);
    }

    pub fn picture(&mut self, file: &str) {
        self.change::<Look>(|look| file.clone_into(&mut look.texture));
        self.change::<Sprite>(|sprite| file.clone_into(&mut sprite.picture));
    }

    pub fn figure(&mut self, name: &str) {
        let figure = match name {
            "circle" => Figure::Circle,
            "rounded square" => Figure::Rounded,
            "triangle" => Figure::Triangle,
            _ => Figure::Square,
        };
        self.change::<Sprite>(|sprite| (sprite.figure, sprite.picture) = (figure, String::new()));
    }

    pub fn frame(&mut self, frame: f32) {
        self.change::<Sprite>(|sprite| (sprite.frame, sprite.frames) = (frame.max(0.0) as u32, 1));
    }

    pub fn sparks(&mut self, rate: f32) {
        if !self.flat {
            self.needs::<Effect>();
            self.change::<Effect>(|effect| effect.rate = rate.clamp(0.0, 1e4));
            return;
        }
        self.needs::<Sparks>();
        if let Some(mut sparks) = self.world.get_mut::<Sparks>(self.own) {
            sparks.rate = rate.clamp(0.0, 1e4);
        }
    }

    pub fn burst(&mut self, count: f32) {
        let missing = if self.flat {
            self.world.get::<Sparks>(self.own).is_none()
        } else {
            self.world.get::<Effect>(self.own).is_none()
        };
        if missing {
            self.sparks(0.0);
        }
        let time = self.world.resource::<Clock>().map_or(0.0, |clock| clock.time);
        if !self.flat {
            self.change::<Effect>(|effect| effect.flash(count.max(0.0) as u32, time));
            return;
        }
        if let Some(mut sparks) = self.world.get_mut::<Sparks>(self.own) {
            sparks.burst = count.clamp(0.0, Sparks::MOST as f32) as u32;
            sparks.burst_at = time;
        }
    }

    pub fn next_frame(&mut self) {
        self.change::<Sprite>(|sprite| {
            sprite.frame = (sprite.frame + 1) % (sprite.columns.max(1) * sprite.rows.max(1));
            sprite.frames = 1;
        });
    }

    pub fn animate(&mut self, first: f32, last: f32, pace: f32) {
        let (first, last) = (first.max(0.0) as u32, last.max(0.0) as u32);
        self.change::<Sprite>(|sprite| {
            (sprite.frame, sprite.frames) = (first, last.max(first) - first + 1);
            sprite.pace = pace;
        });
    }

    pub fn mirror(&mut self, mirror: bool) {
        self.change::<Sprite>(|sprite| sprite.mirror = mirror);
    }

    pub fn layer(&mut self, layer: f32) {
        let layer = layer.round() as i32;
        self.change::<Sprite>(|sprite| sprite.layer = layer);
        self.change::<Text>(|text| text.layer = layer);
    }

    pub fn write(&mut self, words: &str) {
        self.needs::<Text>();
        self.change::<Text>(|text| words.clone_into(&mut text.words));
    }

    pub fn say(&mut self, words: &str, seconds: Option<f32>) {
        self.needs::<Speech>();
        let until = seconds.map_or(FOREVER, |seconds| self.time + seconds.max(0.0));
        self.change::<Speech>(|speech| {
            words.clone_into(&mut speech.text);
            speech.until = until;
        });
    }

    pub fn log(&mut self, words: &str) {
        if let Some(mut log) = self.world.resource_mut::<EventLog>() {
            log.push("script.log", words);
        }
    }

    pub fn sound(&mut self, file: &str) {
        self.needs::<Sound>();
        self.change::<Sound>(|sound| {
            file.clone_into(&mut sound.file);
            sound.start();
        });
    }

    pub fn act(&mut self, clip: &str) {
        self.change::<Actor>(|actor| actor.play(clip));
    }

    pub fn act_once(&mut self, clip: &str) {
        self.change::<Actor>(|actor| actor.play_once(clip));
    }

    pub fn act_over(&mut self, clip: &str) {
        self.change::<Actor>(|actor| actor.play_over(clip));
    }

    pub fn act_over_once(&mut self, clip: &str) {
        self.change::<Actor>(|actor| actor.play_over_once(clip));
    }

    pub fn has_acted(&self) -> bool {
        self.world.get::<Actor>(self.own).is_some_and(|actor| actor.ended)
    }

    pub fn start_track(&mut self) {
        self.change::<Track>(Track::start);
    }

    pub fn stop_track(&mut self) {
        self.change::<Track>(|track| track.playing = false);
    }

    pub fn quiet(&mut self) {
        self.change::<Sound>(|sound| sound.playing = false);
    }

    pub fn volume(&mut self, percent: f32) {
        self.needs::<Sound>();
        self.change::<Sound>(|sound| sound.volume = (percent / 100.0).clamp(0.0, 4.0));
    }

    pub fn send(&mut self, message: &str) {
        if let Some(mut radio) = self.world.resource_mut::<Radio>() {
            radio.send(message);
        }
    }

    pub fn send_with(&mut self, message: &str, data: &str) {
        if let Some(mut radio) = self.world.resource_mut::<Radio>() {
            radio.post(message, data, None);
        }
    }

    pub fn send_to(&mut self, name: &str, message: &str, data: &str) {
        let own = format!("{}{}", super::sense::EXACT, self.own.to_bits());
        let own = if name == own {
            Some(self.own)
        } else {
            self.itself(name)
        };
        let to: Vec<_> = own.into_iter().chain(self.named(name)).collect();
        if let Some(mut radio) = self.world.resource_mut::<Radio>() {
            to.into_iter().for_each(|to| radio.post(message, data, Some(to)));
        }
    }

    pub fn random(&mut self, low: f32, high: f32) -> f32 {
        let luck = self
            .world
            .resource_mut::<Radio>()
            .map_or(0.5, |mut radio| radio.luck());
        let (low, high) = (low.min(high), low.max(high));
        if low.fract() == 0.0 && high.fract() == 0.0 {
            (low + (luck * (high - low + 1.0)).floor()).min(high)
        } else {
            low + luck * (high - low)
        }
    }

    pub fn scene(&mut self, name: &str) {
        if let Some(mut level) = self.world.resource_mut::<Level>() {
            level.go(name);
        }
    }

    pub fn load_scene(&mut self, name: &str) {
        self.scene(name);
    }

    pub fn load_scene_with(&mut self, name: &str, data: &str) {
        if let Some(mut level) = self.world.resource_mut::<Level>() {
            level.go_with(name, data);
        }
    }

    pub fn load_scene_one(&mut self, name: &str, key: &str, value: &str) {
        let mut data = serde_json::Map::new();
        data.insert(key.to_owned(), value.into());
        self.load_scene_with(name, &serde_json::Value::Object(data).to_string());
    }

    pub fn scene_data(&self) -> String {
        let level = self.world.resource::<Level>();
        let given = level.map(|level| level.given.clone()).unwrap_or_default();
        if given.is_empty() { "{}".into() } else { given }
    }

    pub fn scene_value(&self, key: &str) -> String {
        let data: serde_json::Value = serde_json::from_str(&self.scene_data()).unwrap_or_default();
        match data.get(key) {
            None | Some(serde_json::Value::Null) => String::new(),
            Some(serde_json::Value::String(text)) => text.clone(),
            Some(other) => match other.as_f64() {
                Some(number) => super::text(number as f32),
                None => other.to_string(),
            },
        }
    }

    pub fn restart(&mut self) {
        if let Some(mut level) = self.world.resource_mut::<Level>() {
            let name = if level.name.is_empty() {
                "main".into()
            } else {
                level.name.clone()
            };
            let given = level.given.clone();
            level.go_with(&name, &given);
        }
    }

    pub fn copy(&mut self, name: &str) {
        let Some((from, twin)) = self.shadow(name) else {
            return;
        };
        for part in ENGINE.iter().chain(self.copies) {
            let _ = part(self.world, from, twin);
        }
        if self.alone {
            super::own::copy_rest(self.world, from, twin);
        }
        self.tell_of(twin);
        if let Some(mut signals) = self.world.get_mut::<Signals>(twin) {
            signals.due.clear();
        }
        if from == self.own {
            self.twins.push(twin);
        }
    }

    pub fn grow_map(&mut self, sample: &str, columns: f32, rows: f32, number: f32) {
        let from = if sample.is_empty() {
            Some(self.own)
        } else {
            self.find(sample)
        };
        let tiles = from.and_then(|from| self.world.get::<Tiles>(from));
        let map = tiles.map(|tiles| tiles.map.clone()).unwrap_or_default();
        let side = |side: f32| side.max(1.0) as usize;
        match crate::maps::grown(&map, side(columns), side(rows), number as i64 as u64) {
            Ok(map) => {
                self.change::<Tiles>(|tiles| tiles.map = map);
            }
            Err(error) => {
                if let Some(mut log) = self.world.resource_mut::<EventLog>() {
                    log.push("maps.error", error.message.to_string());
                }
            }
        }
    }

    pub fn camera_height(&mut self, height: f32) {
        self.change::<Camera>(|camera| camera.height = height.max(0.1));
    }

    pub fn at(&self) -> Vec2 {
        self.position().truncate()
    }
}

mod lines;

use crate::dock::Pane;
use crate::drawer::Tab;
use crate::work::{Work, triple};
use serde_json::{Value, json};
use std::collections::HashMap;
use thrust_core::math::{Quat, Vec3};
use thrust_play::reflect::Reflect;
use thrust_play::{Curve, Frame, Place, Track};

use lines::Lit;
pub use lines::{Row, values_of};

pub const NEAR: f32 = 0.012;

pub struct Reel {
    pub time: f32,
    pub going: bool,
    pub seen: bool,
    open: bool,
    pub posing: bool,
    pub span: f32,
    pub posed: HashMap<u32, Value>,
    pub row: Row,
    pub host: Option<u32>,
    lit: Lit,
    loose: (Vec<u32>, f32),
    told: (u64, f32),
}

impl Default for Reel {
    fn default() -> Self {
        Self {
            time: 0.0,
            going: false,
            seen: false,
            open: false,
            posing: true,
            span: 4.0,
            posed: HashMap::new(),
            row: Row::Pose,
            host: None,
            lit: Lit::default(),
            loose: (Vec::new(), 0.0),
            told: (0, 0.0),
        }
    }
}

pub fn track_of(value: &Value) -> Track {
    Track::adapt(Some(value)).unwrap_or_default()
}

fn place_of(value: &Value) -> Place {
    Place::adapt(Some(value)).unwrap_or_default()
}

fn show_place(place: &Place) -> Value {
    json!({
        "position": triple(place.position), "rotation": triple(place.rotation), "scale": triple(place.scale),
    })
}

fn put_hand(shown: &mut Value, curve: Curve, hand: [f32; 4]) {
    if curve == Curve::Hand {
        shown["hand"] = json!(hand.map(|side| (f64::from(side) * 100.0).round() / 100.0));
    }
}

fn show_frame(frame: &Frame) -> Value {
    let at = (f64::from(frame.at) * 1000.0).round() / 1000.0;
    let mut shown = json!({
        "at": at, "position": triple(frame.position), "rotation": triple(frame.rotation),
        "scale": triple(frame.scale), "curve": format!("{:?}", frame.curve),
    });
    put_hand(&mut shown, frame.curve, frame.hand);
    shown
}

pub fn show_frames(frames: &[Frame]) -> Value {
    frames.iter().map(show_frame).collect()
}

fn nearest(rotation: Vec3, goal: Vec3) -> Vec3 {
    let around = |rotation: Vec3| {
        let turns = ((goal - rotation) / 360.0).map(f32::round);
        rotation + turns * 360.0
    };
    let other = Vec3::new(180.0 - rotation.x, rotation.y + 180.0, rotation.z + 180.0);
    let (first, second) = (around(rotation), around(other));
    if second.distance(goal) + 0.01 < first.distance(goal) {
        second
    } else {
        first
    }
}

pub fn offset(home: &Place, place: &Place, near: Vec3, at: f32) -> Frame {
    let back: Quat = home.turn().inverse();
    let mut turned = Place::default();
    turned.set_turn(back * place.turn());
    let scale = Vec3::from_array([0, 1, 2].map(|axis| {
        let own = home.scale[axis];
        if own.abs() < 1e-4 {
            1.0
        } else {
            place.scale[axis] / own
        }
    }));
    Frame {
        at,
        position: back * (place.position - home.position),
        rotation: nearest(turned.rotation, near),
        scale,
        ..Frame::default()
    }
}

pub fn put(frames: &mut Vec<Frame>, frame: Frame) {
    match frames.iter_mut().find(|own| (own.at - frame.at).abs() < NEAR) {
        Some(own) => {
            *own = Frame { at: own.at, ..frame };
        }
        None => frames.push(frame),
    }
    frames.sort_by(|a, b| a.at.total_cmp(&b.at));
}

impl Work {
    pub fn track(&self, id: u32) -> Option<Track> {
        let thing = self.document.state.find(id)?;
        thing.parts.get("Track").map(track_of)
    }

    fn home(&self, id: u32) -> Option<Place> {
        let thing = self.document.state.find(id)?;
        thing.parts.get("Place").map(place_of)
    }

    pub fn is_posed(&self, id: u32) -> bool {
        self.reel.posed.contains_key(&id)
    }

    pub fn tracked(&self) -> Vec<u32> {
        let things = self.document.state.things.iter();
        let own = things.filter(|thing| thing.parts.contains_key("Track"));
        own.map(|thing| thing.id).collect()
    }

    pub fn put_frames(&mut self, id: u32, frames: &[Frame], merge: &str) {
        self.set_field(id, "Track", "frames", show_frames(frames), merge);
    }

    pub fn record(&mut self, id: u32, place: &Value, merge: &str) {
        let (Some(mut track), Some(home)) = (self.track(id), self.home(id)) else {
            return;
        };
        let time = self.reel.time;
        let near = track.frame(time).map_or(Vec3::ZERO, |frame| frame.rotation);
        let own: Frame = track.frame(time).unwrap_or_default();
        let frame = offset(&home, &place_of(place), near, time);
        put(
            &mut track.frames,
            Frame {
                curve: own.curve,
                hand: own.hand,
                ..frame
            },
        );
        if self.is_posed(id) {
            self.reel.posed.insert(id, place.clone());
            self.say(json!({ "do": "set", "id": id, "parts": { "Place": place } }));
        }
        self.put_frames(id, &track.frames, merge);
    }

    pub fn add_key(&mut self) {
        if self.running {
            let text = self.t("motion.running");
            return self.tell(text, crate::work::Mood::Bad);
        }
        let merge = format!("key {}", self.document.changes);
        let ids: Vec<_> = self
            .chosen()
            .into_iter()
            .filter(|id| self.has_part(*id, "Place"))
            .collect();
        for id in ids {
            if let Some(track) = self.track(id) {
                let row = self.active_row(&track);
                if self.add_mark(id, row) {
                    continue;
                }
                if let Some(place) = self.part(id, "Place") {
                    self.record(id, &place, &merge);
                }
                continue;
            }
            let mut track = self.blank("Track");
            track["frames"] = show_frames(&[Frame::default()]);
            let carried = self.has_part(id, "Body");
            self.edit(&merge, |state| {
                state.change(id, |thing| {
                    thing.parts.insert("Track".into(), track);
                    if carried && let Some(body) = thing.parts.get_mut("Body") {
                        body["motion"] = "Carried".into();
                    }
                });
            });
        }
        self.reveals.push((Pane::Drawer(Tab::Motion), false));
    }

    pub fn drop_key(&mut self) {
        let time = self.reel.time;
        let merge = format!("key {}", self.document.changes);
        for id in self.chosen() {
            let Some(mut track) = self.track(id) else { continue };
            let row = self.active_row(&track);
            if self.drop_marks(id, row) {
                continue;
            }
            let count = track.frames.len();
            track.frames.retain(|frame| (frame.at - time).abs() >= NEAR);
            if track.frames.len() != count {
                self.put_frames(id, &track.frames, &merge);
            }
        }
    }

    pub fn next_key(&mut self, forward: bool) {
        let time = self.reel.time;
        let tracks = self.chosen().into_iter().filter_map(|id| self.track(id));
        let times = tracks.flat_map(|track| track.times().collect::<Vec<_>>());
        let next = if forward {
            times.filter(|at| *at > time + NEAR).reduce(f32::min)
        } else {
            times.filter(|at| *at < time - NEAR).reduce(f32::max)
        };
        if let Some(next) = next {
            (self.reel.time, self.reel.going) = (next, false);
        }
    }

    pub fn loosen(&mut self, ids: &[u32]) {
        self.reel.loose = (ids.to_vec(), self.reel.time);
    }

    pub fn rest_reel(&mut self) {
        for (id, _) in std::mem::take(&mut self.reel.posed) {
            let place = self.document.state.find(id);
            if let Some(place) = place.and_then(|thing| thing.parts.get("Place")).cloned() {
                self.say(json!({ "do": "set", "id": id, "parts": { "Place": place } }));
            }
        }
        self.dim();
        self.reel.told = (0, 0.0);
    }

    fn reel_time(&self, track: &Track) -> f32 {
        if self.reel.going {
            self.reel.time * track.pace.max(0.0)
        } else {
            self.reel.time
        }
    }

    pub fn is_animating(&self) -> bool {
        self.reel.open && !self.running && self.material.is_none()
    }

    pub fn put_out(&mut self) {
        self.reel.posed.clear();
        self.reel.lit = Lit::default();
    }

    pub fn settle_reel(&mut self, delta: f32) {
        let seen = std::mem::take(&mut self.reel.seen);
        self.reel.open = seen;
        if !seen || self.running || self.away || self.through_game {
            self.reel.going = false;
        }
        if !seen || self.running || self.away || !(self.reel.posing || self.reel.going) {
            if !self.reel.posed.is_empty() || !self.reel.lit.is_empty() {
                self.rest_reel();
            }
            return;
        }
        if self.reel.going {
            self.reel.time += delta;
        }
        if self.track(self.selection).is_some() {
            self.reel.host = Some(self.selection);
        }
        if self.reel.told == (self.document.edition, self.reel.time) {
            return;
        }
        if self.reel.loose.1 != self.reel.time {
            self.reel.loose.0.clear();
        }
        let mut ids = self.tracked();
        self.light(&ids);
        ids.retain(|id| !self.reel.loose.0.contains(id));
        ids.retain(|id| self.track(*id).is_some_and(|track| !track.frames.is_empty()));
        if self.reel.going {
            let lengths = ids.iter().filter_map(|id| self.track(*id));
            let longest = lengths
                .map(|track| track.length() / track.pace.max(0.01))
                .fold(0.0, f32::max);
            if self.reel.time > longest {
                self.reel.time = 0.0;
            }
        }
        let gone: Vec<_> = self.reel.posed.keys().copied().collect();
        for id in gone.into_iter().filter(|id| !ids.contains(id)) {
            self.reel.posed.remove(&id);
            if let Some(place) = self.home(id) {
                self.say(json!({ "do": "set", "id": id, "parts": { "Place": show_place(&place) } }));
            }
        }
        for id in ids {
            let (Some(track), Some(home)) = (self.track(id), self.home(id)) else {
                continue;
            };
            let time = track.folded(self.reel_time(&track));
            let Some(frame) = track.frame(time) else { continue };
            let place = show_place(&frame.on(&home));
            if self.reel.posed.get(&id) != Some(&place) {
                self.say(json!({ "do": "set", "id": id, "parts": { "Place": place } }));
                self.reel.posed.insert(id, place);
            }
        }
        self.reel.told = (self.document.edition, self.reel.time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recorded_place_comes_back_from_its_key() {
        let home = Place {
            position: Vec3::new(1.0, 2.0, 3.0),
            rotation: Vec3::new(0.0, 90.0, 0.0),
            scale: Vec3::splat(2.0),
        };
        let place = Place {
            position: Vec3::new(4.0, 2.0, 0.0),
            rotation: Vec3::new(20.0, -130.0, 5.0),
            scale: Vec3::new(1.0, 2.0, 4.0),
        };
        let again = offset(&home, &place, Vec3::ZERO, 0.0).on(&home);
        assert!((again.position - place.position).length() < 1e-4);
        assert!(again.turn().angle_between(place.turn()) < 1e-3);
        assert!((again.scale - place.scale).length() < 1e-4);
    }

    #[test]
    fn a_turn_goes_on_from_the_last_key() {
        let near = nearest(Vec3::new(0.0, -170.0, 0.0), Vec3::new(0.0, 170.0, 0.0));
        assert!((near - Vec3::new(0.0, 190.0, 0.0)).length() < 0.01);
        let flipped = nearest(Vec3::new(80.0, 180.0, 180.0), Vec3::new(95.0, 0.0, 0.0));
        assert!((flipped - Vec3::new(100.0, 0.0, 0.0)).length() < 0.01);
    }

    #[test]
    fn a_key_replaces_the_one_at_the_same_time() {
        let at = |at: f32, x: f32| Frame {
            at,
            position: Vec3::X * x,
            ..Frame::default()
        };
        let mut frames = vec![at(0.0, 0.0), at(1.0, 1.0)];
        put(&mut frames, at(1.005, 5.0));
        put(&mut frames, at(0.5, 2.0));
        let found: Vec<_> = frames.iter().map(|frame| (frame.at, frame.position.x)).collect();
        assert_eq!(found, [(0.0, 0.0), (0.5, 2.0), (1.0, 5.0)]);
    }
}

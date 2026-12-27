use super::{NEAR, put, put_hand, show_frames};
use crate::dock::Pane;
use crate::drawer::Tab;
use crate::work::{Mood, Work};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use thrust_play::{Cue, Curve, HAND, Line, Mark, Track, shaped};
use thrust_wire::text;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Row {
    Pose,
    Line(usize),
    Cues,
}

#[derive(Default)]
pub struct Lit {
    parts: HashMap<(u32, String), (u32, Map<String, Value>)>,
}

impl Lit {
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }
}

fn rounded(value: f32) -> f64 {
    (f64::from(value) * 1000.0).round() / 1000.0
}

pub fn show_lines(lines: &[Line]) -> Value {
    let mark = |mark: &Mark| {
        let value: Vec<_> = mark.value.iter().copied().map(rounded).collect();
        let mut shown =
            json!({ "at": rounded(mark.at), "value": value, "curve": format!("{:?}", mark.curve) });
        put_hand(&mut shown, mark.curve, mark.hand);
        shown
    };
    let lines = lines.iter().map(|line| {
        let marks: Vec<_> = line.marks.iter().map(mark).collect();
        json!({ "part": line.part, "field": line.field, "marks": marks })
    });
    lines.collect()
}

pub fn show_cues(cues: &[Cue]) -> Value {
    let cues = cues.iter();
    cues.map(|cue| json!({ "at": rounded(cue.at), "say": cue.say }))
        .collect()
}

pub fn values_of(value: &Value) -> Option<Vec<f32>> {
    match value {
        Value::Bool(on) => Some(vec![f32::from(u8::from(*on))]),
        Value::Number(number) => Some(vec![number.as_f64()? as f32]),
        Value::Array(list) if (1..=4).contains(&list.len()) => {
            list.iter().map(|side| Some(side.as_f64()? as f32)).collect()
        }
        _ => None,
    }
}

fn put_mark(line: &mut Line, at: f32, value: Vec<f32>) {
    match line.marks.iter_mut().find(|mark| (mark.at - at).abs() < NEAR) {
        Some(mark) => mark.value = value,
        None => {
            let before = line.marks.iter().filter(|mark| mark.at < at);
            let curve = before
                .max_by(|a, b| a.at.total_cmp(&b.at))
                .map(|mark| (mark.curve, mark.hand));
            let (curve, hand) = curve.unwrap_or((Curve::Usual, HAND));
            line.marks.push(Mark {
                at,
                value,
                curve,
                hand,
            });
        }
    }
    line.marks.sort_by(|a, b| a.at.total_cmp(&b.at));
}

impl Work {
    fn is_world(&self, part: &str) -> bool {
        let kinds = self.catalogue.get("world").and_then(Value::as_array);
        kinds.into_iter().flatten().any(|kind| text(kind, "name") == part)
    }

    fn resting(&self, target: u32, part: &str) -> Option<Value> {
        let state = &self.document.state;
        if target == 0 {
            let own = state.world.get(part).cloned();
            return own.or_else(|| Some(self.blank(part)));
        }
        state.find(target)?.parts.get(part).cloned()
    }

    fn resting_field(&self, target: u32, part: &str, field: &str) -> Option<Value> {
        let own = self.resting(target, part)?.get(field).cloned();
        own.or_else(|| self.blank(part).get(field).cloned())
    }

    pub fn lit(&self, target: u32, part: &str, mut value: Value) -> Value {
        if let Some((_, fields)) = self.reel.lit.parts.get(&(target, part.to_owned()))
            && let Some(own) = value.as_object_mut()
        {
            own.extend(fields.clone());
        }
        value
    }

    pub fn is_lit(&self, target: u32, part: &str, field: &str) -> bool {
        let known = self.reel.lit.parts.get(&(target, part.to_owned()));
        known.is_some_and(|(_, fields)| fields.contains_key(field))
    }

    fn show_fields(&mut self, target: u32, part: &str, fields: Map<String, Value>) {
        if fields.is_empty() {
            return;
        }
        self.say(if target == 0 {
            json!({ "do": "world", "name": part, "value": fields })
        } else {
            json!({ "do": "set", "id": target, "parts": { part: fields } })
        });
    }

    pub fn dim(&mut self) {
        let known = std::mem::take(&mut self.reel.lit.parts);
        for ((target, part), (_, fields)) in known {
            let names = fields.into_iter().map(|(name, _)| name);
            let back = names.filter_map(|name| {
                let value = self.resting_field(target, &part, &name)?;
                Some((name, value))
            });
            let back = back.collect();
            self.show_fields(target, &part, back);
        }
    }

    pub fn outdated(&mut self, target: u32, part: &str) {
        self.reel.lit.parts.remove(&(target, part.to_owned()));
    }

    pub fn light(&mut self, ids: &[u32]) {
        let mut wanted: HashMap<(u32, String), (u32, Map<String, Value>)> = HashMap::new();
        for id in ids {
            let Some(track) = self.track(*id) else { continue };
            let time = track.folded(self.reel_time(&track));
            for line in &track.lines {
                let target = if self.is_world(&line.part) { 0 } else { *id };
                let old = self.resting_field(target, &line.part, &line.field);
                let new = line.value(time, track.ease).zip(old);
                if let Some(new) = new.and_then(|(values, old)| shaped(&values, &old)) {
                    let slot = wanted.entry((target, line.part.clone()));
                    let (_, fields) = slot.or_insert_with(|| (*id, Map::new()));
                    fields.insert(line.field.clone(), new);
                }
            }
        }
        let mut known = std::mem::take(&mut self.reel.lit.parts);
        for ((target, part), (_, fields)) in &wanted {
            let old = known.remove(&(*target, part.clone()));
            let old = old.map(|(_, old)| old).unwrap_or_default();
            let new = fields
                .iter()
                .filter(|(name, value)| old.get(*name) != Some(value));
            let mut change: Map<_, _> = new.map(|(name, value)| (name.clone(), value.clone())).collect();
            for name in old.keys().filter(|name| !fields.contains_key(*name)) {
                if let Some(value) = self.resting_field(*target, part, name) {
                    change.insert(name.clone(), value);
                }
            }
            self.show_fields(*target, part, change);
        }
        self.reel.lit.parts = known;
        self.dim();
        self.reel.lit.parts = wanted;
    }

    pub fn put_lines(&mut self, id: u32, lines: &[Line], merge: &str) {
        self.set_field(id, "Track", "lines", show_lines(lines), merge);
    }

    pub fn put_cues(&mut self, id: u32, cues: &[Cue], merge: &str) {
        self.set_field(id, "Track", "cues", show_cues(cues), merge);
    }

    pub fn retouch(&mut self, target: u32, part: &str, field: &str, value: &Value, merge: &str) -> bool {
        if self.running || !self.is_lit(target, part, field) {
            return false;
        }
        let known = self.reel.lit.parts.get_mut(&(target, part.to_owned()));
        let (Some((owner, fields)), Some(values)) = (known, values_of(value)) else {
            return false;
        };
        let owner = *owner;
        fields.insert(field.to_owned(), value.clone());
        let Some(mut track) = self.track(owner) else {
            return false;
        };
        let time = self.reel.time;
        let mut lines = track.lines.iter_mut();
        if let Some(line) = lines.find(|line| line.part == part && line.field == field) {
            put_mark(line, time, values);
        }
        let shown = [(field.to_owned(), value.clone())].into_iter().collect();
        self.show_fields(target, part, shown);
        self.put_lines(owner, &track.lines, merge);
        true
    }

    fn host(&self, target: u32, part: &str) -> Option<u32> {
        if target != 0 {
            return Some(target);
        }
        let ids = self.tracked();
        let has = |id: &&u32| {
            let track = self.track(**id);
            track.is_some_and(|track| track.lines.iter().any(|line| line.part == part))
        };
        let last = self.reel.host.filter(|id| ids.contains(id));
        ids.iter().find(has).copied().or(last)
    }

    pub fn mark_at(&self, part: &str, field: &str) -> Option<bool> {
        let track = self.track(self.host(self.selection, part)?)?;
        let mut lines = track.lines.iter();
        let line = lines.find(|line| line.part == part && line.field == field)?;
        let near = |mark: &Mark| (mark.at - self.reel.time).abs() < NEAR;
        Some(line.marks.iter().any(near))
    }

    pub fn can_move(&self, part: &str, value: &Value) -> bool {
        !matches!(part, "Place" | "Track" | "Material" | "Thing") && values_of(value).is_some()
    }

    pub fn key_field(&mut self, part: &str, field: &str) {
        if self.running {
            let text = self.t("motion.running");
            return self.tell(text, Mood::Bad);
        }
        let target = self.selection;
        let Some(owner) = self.host(target, part) else {
            let text = self.t("motion.host");
            return self.tell(text, Mood::Bad);
        };
        let resting = self.resting_field(target, part, field).unwrap_or_default();
        let lit = self.reel.lit.parts.get(&(target, part.to_owned()));
        let shown = lit.and_then(|(_, fields)| fields.get(field)).cloned();
        let Some(values) = values_of(&shown.unwrap_or(resting)) else {
            return;
        };
        let time = self.reel.time;
        let blank = || Line {
            part: part.to_owned(),
            field: field.to_owned(),
            marks: Vec::new(),
        };
        let Some(mut track) = self.track(owner) else {
            let mut line = blank();
            put_mark(&mut line, time, values);
            let mut track = self.blank("Track");
            track["lines"] = show_lines(&[line]);
            self.edit("", |state| {
                state.change(owner, |thing| {
                    thing.parts.insert("Track".into(), track);
                });
            });
            self.reel.row = Row::Line(0);
            self.reveals.push((Pane::Drawer(Tab::Motion), false));
            return;
        };
        let lines = &mut track.lines;
        let known = lines
            .iter()
            .position(|line| line.part == part && line.field == field);
        let index = known.unwrap_or_else(|| {
            lines.push(blank());
            lines.len() - 1
        });
        let count = lines[index].marks.len();
        lines[index].marks.retain(|mark| (mark.at - time).abs() >= NEAR);
        self.reel.row = Row::Line(index);
        if lines[index].marks.is_empty() && count > 0 {
            lines.remove(index);
            self.reel.row = Row::Pose;
        } else if lines[index].marks.len() == count {
            put_mark(&mut lines[index], time, values);
        }
        self.put_lines(owner, &track.lines, "");
        self.reveals.push((Pane::Drawer(Tab::Motion), false));
    }

    pub fn active_row(&self, track: &Track) -> Row {
        match self.reel.row {
            Row::Line(index) if index < track.lines.len() => Row::Line(index),
            Row::Cues if !track.cues.is_empty() => Row::Cues,
            _ => Row::Pose,
        }
    }

    pub fn add_mark(&mut self, id: u32, row: Row) -> bool {
        let Some(mut track) = self.track(id) else {
            return false;
        };
        let time = self.reel.time;
        match row {
            Row::Pose => return false,
            Row::Line(index) => {
                if let Some(value) = track.lines[index].value(track.folded(time), track.ease) {
                    put_mark(&mut track.lines[index], time, value);
                    self.put_lines(id, &track.lines, "");
                }
            }
            Row::Cues => self.add_cue(),
        }
        true
    }

    pub fn add_cue(&mut self) {
        let id = self.selection;
        let time = self.reel.time;
        let word = self.t("motion.word").to_owned();
        if self.running || self.selected().is_none() {
            let text = self.t(if self.running {
                "motion.running"
            } else {
                "motion.start"
            });
            return self.tell(text, Mood::Bad);
        }
        let cue = Cue { at: time, say: word };
        match self.track(id) {
            Some(mut track) => {
                if !track.cues.iter().any(|cue| (cue.at - time).abs() < NEAR) {
                    track.cues.push(cue);
                    track.cues.sort_by(|a, b| a.at.total_cmp(&b.at));
                    self.put_cues(id, &track.cues, "");
                }
            }
            None => {
                let mut track = self.blank("Track");
                track["cues"] = show_cues(&[cue]);
                self.edit("", |state| {
                    state.change(id, |thing| {
                        thing.parts.insert("Track".into(), track);
                    });
                });
            }
        }
        self.reel.row = Row::Cues;
    }

    pub fn drop_marks(&mut self, id: u32, row: Row) -> bool {
        let Some(mut track) = self.track(id) else {
            return false;
        };
        let time = self.reel.time;
        match row {
            Row::Pose => return false,
            Row::Line(index) => {
                let marks = &mut track.lines[index].marks;
                marks.retain(|mark| (mark.at - time).abs() >= NEAR);
                if marks.is_empty() {
                    track.lines.remove(index);
                }
                self.put_lines(id, &track.lines, "");
            }
            Row::Cues => {
                track.cues.retain(|cue| (cue.at - time).abs() >= NEAR);
                self.put_cues(id, &track.cues, "");
            }
        }
        true
    }

    pub fn drop_line(&mut self, id: u32, index: usize) {
        if let Some(mut track) = self.track(id).filter(|track| index < track.lines.len()) {
            track.lines.remove(index);
            self.reel.row = Row::Pose;
            self.put_lines(id, &track.lines, "");
        }
    }

    pub fn slide(&mut self, id: u32, row: Row, [from, to]: [f32; 2]) -> bool {
        let Some(mut track) = self.track(id) else {
            return false;
        };
        let merge = format!("slide {id} {row:?}");
        let mut times: Vec<_> = match row {
            Row::Pose => track.frames.iter_mut().map(|frame| &mut frame.at).collect(),
            Row::Line(index) => {
                let line = track.lines.get_mut(index).into_iter();
                line.flat_map(|line| &mut line.marks)
                    .map(|mark| &mut mark.at)
                    .collect()
            }
            Row::Cues => track.cues.iter_mut().map(|cue| &mut cue.at).collect(),
        };
        let Some(index) = times.iter().position(|at| (**at - from).abs() < 1e-3) else {
            return false;
        };
        let mut others = times.iter().enumerate().filter(|(other, _)| *other != index);
        if others.any(|(_, at)| (**at - to).abs() < NEAR) || (to - from).abs() < 1e-4 {
            return false;
        }
        *times[index] = to;
        match row {
            Row::Pose => self.put_frames(id, &track.frames, &merge),
            Row::Line(_) => self.put_lines(id, &track.lines, &merge),
            Row::Cues => self.put_cues(id, &track.cues, &merge),
        }
        true
    }

    pub fn bend(&mut self, curve: Curve, hand: Option<[f32; 4]>, merge: &str) {
        let (id, time) = (self.selection, self.reel.time);
        let Some(mut track) = self.track(id) else { return };
        let row = self.active_row(&track);
        match row {
            Row::Pose => {
                let mut frames = track.frames.iter_mut();
                if let Some(mut frame) = frames.find(|frame| (frame.at - time).abs() < NEAR).copied() {
                    frame.curve = curve;
                    frame.hand = hand.unwrap_or(frame.hand);
                    put(&mut track.frames, frame);
                    self.set_field(id, "Track", "frames", show_frames(&track.frames), merge);
                }
            }
            Row::Line(index) => {
                let mut marks = track.lines[index].marks.iter_mut();
                if let Some(mark) = marks.find(|mark| (mark.at - time).abs() < NEAR) {
                    mark.curve = curve;
                    mark.hand = hand.unwrap_or(mark.hand);
                    self.put_lines(id, &track.lines, merge);
                }
            }
            Row::Cues => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reel::track_of;

    #[test]
    fn lines_come_back_as_they_were_written() {
        let mut line = Line {
            part: "Lamp".into(),
            field: "color".into(),
            marks: Vec::new(),
        };
        put_mark(&mut line, 1.0, vec![0.1, 0.2, 0.3]);
        line.marks[0].curve = Curve::Bounce;
        put_mark(&mut line, 2.0, vec![1.0, 1.0, 1.0]);
        put_mark(&mut line, 1.005, vec![0.5, 0.2, 0.3]);
        let cues = [Cue {
            at: 0.25,
            say: "ring".into(),
        }];
        let lines = [line];
        let track = track_of(&json!({ "lines": show_lines(&lines), "cues": show_cues(&cues) }));
        assert_eq!(
            (track.lines.as_slice(), track.cues.as_slice()),
            (&lines[..], &cues[..])
        );
        assert_eq!(track.lines[0].marks[1].curve, Curve::Bounce);
        assert_eq!(track.length(), 2.0);
    }

    #[test]
    fn numbers_colors_and_switches_can_move() {
        assert_eq!(values_of(&json!(true)), Some(vec![1.0]));
        assert_eq!(values_of(&json!([1, 0.5])), Some(vec![1.0, 0.5]));
        assert!(values_of(&json!("a")).is_none() && values_of(&json!(["a"])).is_none());
        assert!(values_of(&json!([])).is_none());
    }
}

use crate::view::{Lens, along_ground};
use crate::work::{Act, Work};
use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, PI};
use thrust_core::math::{EulerRot, Quat, Vec3};
use thrust_ui::{Rect, Theme, Ui, id, with_alpha};

const BALL: f32 = 34.0;
const STEEPEST: f32 = 1.55;

impl Work {
    pub fn pivot(&self) -> Vec3 {
        if self.selection != 0 && self.has_part(self.selection, "Place") {
            return self.global(self.selection).translation.into();
        }
        along_ground(self.flight.from, self.flight.forward())
    }

    pub fn orbit(&mut self, pivot: Vec3, yaw: f32, pitch: f32) {
        let turn = |yaw: f32, pitch: f32| Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
        let flight = &mut self.flight;
        let away = turn(flight.yaw, flight.pitch).inverse() * (flight.from - pivot);
        flight.yaw += yaw;
        flight.pitch = (flight.pitch + pitch).clamp(-STEEPEST, STEEPEST);
        flight.from = pivot + turn(flight.yaw, flight.pitch) * away;
    }
}

pub fn drag(ui: &Ui, work: &mut Work, over: bool) {
    if ui.middle_pressed() && over {
        work.circling = Some(work.pivot());
    }
    if !ui.pointer.middle {
        work.circling = None;
    }
    let Some(pivot) = work.circling else { return };
    let [x, y] = ui.movement();
    if [x, y] == [0.0; 2] {
        return;
    }
    let away = work.flight.from.distance(pivot).max(0.5);
    if ui.pointer.modifiers.shift {
        let part = away * 0.0016;
        work.flight.fly(Vec3::new(-x * part, y * part, 0.0), 1.0);
    } else if ui.pointer.modifiers.control {
        work.flight.fly(Vec3::NEG_Z, -y * away * 0.006);
    } else {
        work.orbit(pivot, -x * 0.007, -y * 0.007);
    }
}

pub fn ball(ui: &mut Ui, work: &mut Work, lens: &Lens, rect: Rect) -> bool {
    let middle = [rect.right() - BALL - 16.0, rect.y + BALL + 16.0];
    let place = Rect::new(
        middle[0] - BALL - 8.0,
        middle[1] - BALL - 8.0,
        BALL * 2.0 + 16.0,
        BALL * 2.0 + 16.0,
    );
    let over = ui.over(place);
    if over {
        ui.draw.dot(middle, BALL + 8.0, with_alpha(Theme::panel(), 150));
    }
    let [right, up, forward] = lens.sides();
    let views = [
        (FRAC_PI_2, 0.0),
        (work.flight.yaw, -STEEPEST),
        (0.0, 0.0),
        (-FRAC_PI_2, 0.0),
        (work.flight.yaw, STEEPEST),
        (PI, 0.0),
    ];
    let mut ends: Vec<_> = (0..6)
        .map(|index| {
            let mut way = Vec3::ZERO;
            way[index % 3] = if index < 3 { 1.0 } else { -1.0 };
            let at = [middle[0] + way.dot(right) * BALL, middle[1] - way.dot(up) * BALL];
            (way.dot(forward), index, at)
        })
        .collect();
    ends.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, index, at) in ends {
        let (ink, near) = (Theme::AXES[index % 3], index < 3);
        let own = Rect::new(at[0] - 8.0, at[1] - 8.0, 16.0, 16.0);
        let held = ui.touch(id(("axis-ball", index)), own);
        if near {
            ui.draw.line(middle, at, 2.0, with_alpha(ink, 200));
        }
        let strength = if held.over || near { 255 } else { 110 };
        ui.draw.dot(at, 8.0, with_alpha(ink, strength));
        if near {
            let name = ["X", "Y", "Z"][index];
            ui.draw.label(own, name, 10.0, Theme::ground(), 0.5);
        }
        if held.clicked {
            let (yaw, pitch) = views[index];
            work.act(Act::LookFrom(yaw, pitch));
        }
    }
    over
}

pub fn frame(ui: &mut Ui, work: &mut Work, lens: &Lens, held: bool, rect: Rect) -> bool {
    let Some(from) = work.boxing else {
        return false;
    };
    if held && !ui.travelled() {
        return true;
    }
    let at = [
        ui.pointer.at[0].clamp(rect.x, rect.right()),
        ui.pointer.at[1].clamp(rect.y, rect.bottom()),
    ];
    let (low, high) = (
        [from[0].min(at[0]), from[1].min(at[1])],
        [from[0].max(at[0]), from[1].max(at[1])],
    );
    let area = Rect::new(low[0], low[1], high[0] - low[0], high[1] - low[1]);
    if held {
        ui.draw.fill(area, 0.0, with_alpha(Theme::accent(), 30));
        ui.draw.frame(area, 0.0, 1.0, Theme::accent());
        return true;
    }
    work.boxing = None;
    work.framing = false;
    if !ui.travelled() {
        return true;
    }
    let things = work.document.state.things.iter();
    let parents: HashSet<_> = things.clone().map(|thing| thing.parent).collect();
    let inside = things.filter(|thing| {
        let bare = thing.parts.keys().all(|name| name == "Name" || name == "Place");
        let placed = thing.parts.contains_key("Place") && !(bare && parents.contains(&thing.id));
        let inside = || {
            let global = work.global(thing.id);
            let [x, y, z] = [0, 1, 2].map(|axis| global.matrix3.col(axis).length());
            let center = global.translation.into();
            let wide = x.max(y).max(z) / lens.size_of_pixel(center);
            wide <= area.w.max(area.h) && lens.show(center).is_some_and(|center| area.contains(center))
        };
        placed && inside()
    });
    let mut found: Vec<_> = inside.map(|thing| work.outer(thing.id)).collect();
    let mut known = HashSet::new();
    found.retain(|id| known.insert(*id));
    let modifiers = ui.pointer.modifiers;
    if modifiers.shift || modifiers.control {
        let known = work.chosen();
        found.retain(|id| !known.contains(id));
        found.splice(0..0, known);
    }
    work.choose(found);
    true
}

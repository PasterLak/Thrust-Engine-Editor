use crate::bow::{Bent, Bow};
use crate::reel::{NEAR, Row, show_frames, values_of};
use crate::work::Work;
use serde_json::json;
use thrust_play::Track;
use thrust_ui::{Color, Icon, Rect, Theme, Tone, Ui, id};

const BUTTON: f32 = 138.0;
const FINE: u32 = 28;

pub fn draw_curve(ui: &mut Ui, place: Rect, bent: &Bent, ink: Color) {
    let point = |index: u32| {
        let part = index as f32 / FINE as f32;
        let high = if index == FINE {
            1.0
        } else {
            bent.curve.along(part, bent.smooth, bent.hand)
        };
        [place.x + part * place.w, place.bottom() - high * place.h]
    };
    let points: Vec<_> = (0..=FINE).map(point).collect();
    ui.draw.path(&points, 1.5, ink);
}

fn curve_button(ui: &mut Ui, work: &mut Work, place: Rect, bent: &Bent) {
    let curve = bent.curve;
    let held = ui.touch(id("motion-curve"), place);
    let ground = if held.over {
        Theme::hover()
    } else {
        Theme::raised()
    };
    ui.draw.fill(place, Theme::RADIUS, ground);
    let mut inner = place.inset(8.0, 0.0);
    let graph = inner.take_left(24.0);
    draw_curve(ui, graph.inset(0.0, 7.0), bent, Theme::accent());
    inner.take_left(8.0);
    let name = work.word("curve", &format!("{curve:?}"));
    ui.draw.label(inner, &name, 12.0, Theme::text(), 0.0);
    ui.tooltip(held, place, work.t("motion.curve"));
    if held.clicked {
        work.bow = Some(Bow::near(place));
    }
}

fn numbers(
    ui: &mut Ui,
    name: (u32, usize, usize),
    group: Rect,
    values: &mut [f32],
    step: f64,
    color: bool,
) -> bool {
    let count = values.len() as f32;
    let side = (group.w - 3.0 * (count - 1.0)) / count;
    let mut changed = false;
    for (axis, slot) in values.iter_mut().enumerate() {
        let place = Rect::new(group.x + axis as f32 * (side + 3.0), group.y, side, group.h);
        let mark = Theme::AXES.get(axis).copied().filter(|_| count > 1.0);
        let value = (f64::from(*slot) * 1000.0).round() / 1000.0;
        if let Some(next) = ui.number(("frame", name, axis), place, value, step, mark) {
            *slot = if color { next.clamp(0.0, 1.0) } else { next } as f32;
            changed = true;
        }
    }
    changed
}

fn pose(ui: &mut Ui, work: &mut Work, mut row: Rect, track: &Track, index: usize) {
    let own = work.selection;
    let mut frames = track.frames.clone();
    let bent = Bent {
        curve: frames[index].curve,
        hand: frames[index].hand,
        smooth: track.ease,
    };
    curve_button(ui, work, row.take_right(BUTTON), &bent);
    row.take_right(8.0);
    let wide = ((row.w - 30.0) / 3.0).min(280.0);
    let mut changed = false;
    let frame = &mut frames[index];
    let fields = [
        ("field.position", &mut frame.position, 0.02),
        ("field.rotation", &mut frame.rotation, 0.5),
        ("field.scale", &mut frame.scale, 0.01),
    ];
    for (field, (key, slot, step)) in fields.into_iter().enumerate() {
        let mut group = row.take_left(wide);
        row.take_left(10.0);
        let label = group.take_left(66f32.min(group.w * 0.3));
        ui.draw.label(label, work.t(key), 12.0, Theme::faint(), 0.0);
        let mut values = slot.to_array();
        if numbers(ui, (own, index, field), group, &mut values, step, false) {
            *slot = values.into();
            changed = true;
        }
    }
    if changed {
        work.set_field(
            own,
            "Track",
            "frames",
            show_frames(&frames),
            &format!("frame {own} {index}"),
        );
    }
}

fn line(ui: &mut Ui, work: &mut Work, mut row: Rect, track: &Track, [line, index]: [usize; 2]) {
    let own = work.selection;
    let mut lines = track.lines.clone();
    let bent = Bent {
        curve: lines[line].marks[index].curve,
        hand: lines[line].marks[index].hand,
        smooth: track.ease,
    };
    curve_button(ui, work, row.take_right(BUTTON), &bent);
    row.take_right(8.0);
    let field = lines[line].field.clone();
    let name = work.field(&lines[line].part, &field);
    let label = row.take_left(110f32.min(row.w * 0.3));
    ui.draw.label(label, &name, 12.0, Theme::faint(), 0.0);
    let usual = work.blank(&lines[line].part).get(&field).cloned();
    let values = &mut lines[line].marks[index].value;
    let place = row.take_left((values.len() as f32 * 90.0).min(row.w));
    let changed = if usual.is_some_and(|usual| usual.is_boolean()) {
        let on = values.first().is_some_and(|value| *value >= 0.5);
        let clicked = ui.toggle(("motion-switch", own, line), place, on);
        if clicked {
            *values = values_of(&json!(!on)).unwrap_or_default();
        }
        clicked
    } else {
        let color = crate::inspector::is_color(&field);
        let step = if color { 0.004 } else { 0.02 };
        numbers(ui, (own, index, 3 + line), place, values, step, color)
    };
    if changed {
        work.put_lines(own, &lines, &format!("mark {own} {line} {index}"));
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, mut rect: Rect, track: &Track) {
    let time = work.reel.time;
    let near = |at: f32| (at - time).abs() < NEAR;
    let own = work.selection;
    let active = work.active_row(track);
    if let Row::Line(index) = active {
        let place = rect.take_right(28.0);
        rect.take_right(4.0);
        let tip = work.t("motion.drop");
        if ui.icon_button("motion-drop-line", place, Icon::Trash, Tone::Quiet, tip) {
            return work.drop_line(own, index);
        }
    }
    let hint = match active {
        Row::Pose => match track.frames.iter().position(|frame| near(frame.at)) {
            Some(index) => return pose(ui, work, rect, track, index),
            None if track.frames.is_empty() => "motion.still",
            None => "motion.between",
        },
        Row::Line(index) => {
            let mut marks = track.lines[index].marks.iter();
            if let Some(mark) = marks.position(|mark| near(mark.at)) {
                return line(ui, work, rect, track, [index, mark]);
            }
            "motion.between"
        }
        Row::Cues => {
            if let Some(index) = track.cues.iter().position(|cue| near(cue.at)) {
                let label = rect.take_left(110f32.min(rect.w * 0.3));
                ui.draw
                    .label(label, work.t("motion.say"), 12.0, Theme::faint(), 0.0);
                let field = rect.take_left(260f32.min(rect.w));
                let name = ("motion-cue", own, index);
                if let Some(say) = ui.text_field(name, field, &track.cues[index].say, "") {
                    let mut cues = track.cues.clone();
                    cues[index].say = say;
                    work.put_cues(own, &cues, "");
                }
                rect.take_left(12.0);
                let hint = work.t("motion.heard");
                ui.draw.label(rect, hint, Theme::SMALL, Theme::faint(), 0.0);
                return;
            }
            "motion.between"
        }
    };
    ui.draw
        .label(rect, work.t(hint), Theme::SMALL, Theme::faint(), 0.0);
}

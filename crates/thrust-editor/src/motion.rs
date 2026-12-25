use crate::menu::Menu;
use crate::reel::{NEAR, track_of};
use crate::work::{Act, Work};
use serde_json::json;
use thrust_core::math::Vec3;
use thrust_play::Track;
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id, with_alpha};
use thrust_wire::text;

const NAMES: f32 = 150.0;
const ROW: f32 = 24.0;
const RULER: f32 = 22.0;
const STEP: f32 = 0.05;
const REPEATS: [&str; 3] = ["Once", "Loop", "Mirror"];

fn snapped(time: f32, exact: bool) -> f32 {
    let step = if exact { 0.01 } else { STEP };
    ((time / step).round() * step).max(0.0)
}

fn buttons(ui: &mut Ui, work: &mut Work, head: &mut Rect, tracked: bool) {
    let going = work.reel.going;
    let (icon, tip) = if going {
        (Icon::Pause, "act.pause")
    } else {
        (Icon::Play, "motion.play")
    };
    let mut button = |ui: &mut Ui, work: &Work, name: &str, icon: Icon, tone: Tone, tip: &'static str| {
        let place = head.take_left(28.0);
        head.take_left(4.0);
        ui.icon_button(("motion", name), place, icon, tone, work.t(tip))
    };
    let tone = if going { Tone::Live } else { Tone::Main };
    if button(ui, work, "play", icon, tone, tip) && !work.running {
        work.reel.going = !going;
        work.through_game = false;
    }
    if button(ui, work, "back", Icon::Left, Tone::Quiet, "motion.back") {
        work.next_key(false);
    }
    if button(ui, work, "next", Icon::Right, Tone::Quiet, "motion.next") {
        work.next_key(true);
    }
    if button(ui, work, "add", Icon::Plus, Tone::Plain, "act.key") {
        work.act(Act::Key);
    }
    if tracked && button(ui, work, "drop", Icon::Trash, Tone::Quiet, "act.unkey") {
        work.act(Act::Unkey);
    }
    let tone = if work.reel.posing { Tone::Main } else { Tone::Quiet };
    if button(ui, work, "pose", Icon::Pen, tone, "motion.pose") {
        work.reel.posing = !work.reel.posing;
    }
}

fn options(ui: &mut Ui, work: &mut Work, head: &mut Rect) {
    let Some(value) = work.part(work.selection, "Track") else {
        return;
    };
    let own = text(&value, "repeat").to_owned();
    let place = head.take_left(150f32.min(head.w));
    head.take_left(6.0);
    let shown = work.word("add", &own);
    if ui.button("motion-repeat", place, &shown, Tone::Plain) {
        let rows = REPEATS.map(|name| {
            let act = Act::SetField("Track".into(), "repeat".into(), name.into());
            (work.word("add", name), act, name == own)
        });
        work.menu = Some(Menu::choices(place, rows.into()));
    }
    let ease = track_of(&value).ease;
    let place = head.take_left(100f32.min(head.w));
    let tone = if ease { Tone::Main } else { Tone::Plain };
    if ui.button("motion-ease", place, work.t("field.ease"), tone) {
        work.change("Track", "ease", (!ease).into(), false);
    }
}

fn exact(ui: &mut Ui, work: &mut Work, mut row: Rect, track: &Track) {
    let time = work.reel.time;
    let Some(index) = track
        .frames
        .iter()
        .position(|frame| (frame.at - time).abs() < NEAR)
    else {
        let hint = work.t("motion.between");
        ui.draw.label(row, hint, Theme::SMALL, Theme::FAINT, 0.0);
        return;
    };
    let own = work.selection;
    let mut frames = track.frames.clone();
    let mut changed = false;
    let wide = ((row.w - 30.0) / 3.0).min(300.0);
    let steps = [0.02, 0.5, 0.01];
    for (field, key) in ["field.position", "field.rotation", "field.scale"]
        .into_iter()
        .enumerate()
    {
        let mut group = row.take_left(wide);
        row.take_left(10.0);
        let label = group.take_left(66f32.min(group.w * 0.3));
        ui.draw.label(label, work.t(key), 12.0, Theme::FAINT, 0.0);
        let side = (group.w - 6.0) / 3.0;
        let frame = &mut frames[index];
        let slot: &mut Vec3 = match field {
            0 => &mut frame.position,
            1 => &mut frame.rotation,
            _ => &mut frame.scale,
        };
        for axis in 0..3 {
            let place = Rect::new(group.x + axis as f32 * (side + 3.0), group.y, side, group.h);
            let name = ("frame", own, index, field, axis);
            let mark = Some(Theme::AXES[axis]);
            let value = (f64::from(slot[axis]) * 1000.0).round() / 1000.0;
            if let Some(next) = ui.number(name, place, value, steps[field], mark) {
                slot[axis] = next as f32;
                changed = true;
            }
        }
    }
    if changed {
        work.put_frames(own, &frames, &format!("frame {own} {index}"));
    }
}

fn ruler(ui: &mut Ui, work: &mut Work, bar: Rect, full: Rect) {
    let span = work.reel.span;
    let step = [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0]
        .into_iter()
        .find(|step| bar.w * step / span > 52.0)
        .unwrap_or(120.0);
    for index in 0..=(span / step) as u32 {
        let time = index as f32 * step;
        let x = bar.x + time / span * bar.w;
        ui.draw.line(
            [x, bar.bottom() - 5.0],
            [x, full.bottom()],
            1.0,
            with_alpha(Theme::TEXT, 26),
        );
        let text = format!("{time:.2}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        let place = Rect::new(x + 4.0, bar.y, 50.0, bar.h);
        ui.draw.label(place, text, 11.0, Theme::FAINT, 0.0);
    }
    let held = ui.touch(id("motion-ruler"), bar);
    if held.down {
        let time = (ui.pointer.at[0] - bar.x) / bar.w * span;
        work.reel.time = snapped(time, ui.pointer.modifiers.control);
        work.reel.going = false;
    }
}

fn row(ui: &mut Ui, work: &mut Work, own: u32, rect: Rect, bar: Rect) {
    let Some(track) = work.track(own) else { return };
    let chosen = work.is_chosen(own);
    if chosen {
        ui.draw.fill(rect, 4.0, with_alpha(Theme::ACCENT, 34));
    }
    let name = work.document.state.find(own).map(|thing| thing.name().to_owned());
    let label = Rect::new(rect.x + 8.0, rect.y, NAMES - 14.0, rect.h);
    let ink = if chosen { Theme::TEXT } else { Theme::SOFT };
    ui.draw.label(label, &name.unwrap_or_default(), 13.0, ink, 0.0);
    if ui.touch(id(("motion-name", own)), label).clicked {
        work.select(own);
    }
    let span = work.reel.span;
    let middle = rect.center()[1];
    let place = |at: f32| bar.x + at / span * bar.w;
    let ends = track.frames.iter().map(|frame| frame.at).reduce(f32::min);
    if let Some(first) = ends {
        let line = [[place(first), middle], [place(track.length()), middle]];
        ui.draw.line(line[0], line[1], 3.0, with_alpha(Theme::ACCENT, 70));
    }
    for (index, frame) in track.frames.iter().enumerate() {
        let at = [place(frame.at), middle];
        let held = ui.touch(
            id(("motion-key", own, index)),
            Rect::new(at[0] - 7.0, rect.y, 14.0, rect.h),
        );
        let near = (frame.at - work.reel.time).abs() < NEAR;
        let ink = if near || held.over || held.down {
            Theme::ACCENT
        } else {
            Theme::TEXT
        };
        let size = if held.over || held.down { 6.5 } else { 5.0 };
        let [x, y] = at;
        ui.draw
            .triangle([[x - size, y], [x, y - size], [x + size, y]], ink);
        ui.draw
            .triangle([[x - size, y], [x, y + size], [x + size, y]], ink);
        if held.started {
            work.select(own);
            work.reel.time = frame.at;
            work.reel.going = false;
        }
        if held.down && ui.travelled() && held.moved[0] != 0.0 {
            let wanted = (ui.pointer.at[0] - bar.x) / bar.w * span;
            let next = snapped(wanted, ui.pointer.modifiers.control);
            let mut others = track.frames.iter().enumerate();
            let taken = others.any(|(other, frame)| other != index && (frame.at - next).abs() < NEAR);
            if !taken && (next - frame.at).abs() > 1e-4 {
                let mut frames = track.frames.clone();
                frames[index].at = next;
                work.put_frames(own, &frames, &format!("slide {own} {index}"));
                work.reel.time = next;
            }
        }
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, mut inner: Rect) {
    work.reel.seen = true;
    let ids = work.tracked();
    if !ui.pointer.down {
        let tracks = ids.iter().filter_map(|id| work.track(*id));
        let longest = tracks.map(|track| track.length()).fold(0.0, f32::max);
        work.reel.span = (longest.max(work.reel.time) * 1.25).max(2.0);
    }
    let own = work.track(work.selection);
    let mut head = inner.take_top(28.0);
    buttons(ui, work, &mut head, own.is_some());
    head.take_left(6.0);
    let shown = if work.running {
        let live = work.live_part(work.selection, "Track").map(track_of);
        live.map_or(work.reel.time, |track| track.at)
    } else {
        work.reel.time
    };
    let clock = format!("{shown:.2}");
    ui.draw
        .label(head.take_left(48.0), &clock, Theme::SIZE, Theme::ACCENT, 0.0);
    options(ui, work, &mut head);
    head.take_left(12.0);
    let hint = work.t(if work.running {
        "motion.running"
    } else if own.is_none() {
        "motion.start"
    } else if work.reel.posing {
        "motion.hint"
    } else {
        "motion.off"
    });
    ui.draw.label(head, hint, Theme::SMALL, Theme::FAINT, 0.0);
    inner.take_top(6.0);
    if let Some(track) = &own {
        exact(ui, work, inner.take_top(26.0), track);
        inner.take_top(4.0);
    }
    if ids.is_empty() {
        let line = inner.take_top(30.0);
        ui.draw
            .label(line, work.t("motion.empty"), Theme::SIZE, Theme::FAINT, 0.0);
        return;
    }
    let bar = Rect::new(
        inner.x + NAMES,
        inner.y,
        (inner.w - NAMES - 24.0).max(40.0),
        RULER,
    );
    ruler(ui, work, bar, inner);
    let mut list = inner;
    list.take_top(RULER);
    let offset = ui.scroll("motion", list, ids.len() as f32 * ROW);
    ui.draw.push_clip(list);
    for (index, own) in ids.into_iter().enumerate() {
        let y = list.y + index as f32 * ROW - offset;
        if y + ROW > list.y && y < list.bottom() {
            row(ui, work, own, Rect::new(list.x, y, list.w - 8.0, ROW), bar);
        }
    }
    ui.draw.pop_clip();
    let x = bar.x + shown / work.reel.span * bar.w;
    if x <= inner.right() {
        ui.draw
            .line([x, bar.y + 4.0], [x, inner.bottom()], 1.5, Theme::ACCENT);
        ui.draw.dot([x, bar.y + 5.0], 4.0, Theme::ACCENT);
    }
}

pub fn describe(work: &Work) -> serde_json::Value {
    json!({ "time": work.reel.time, "going": work.reel.going, "posed": work.reel.posed.len() })
}

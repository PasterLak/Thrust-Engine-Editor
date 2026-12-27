mod exact;
mod strip;

use crate::menu::Menu;
use crate::reel::track_of;
use crate::work::{Act, Work};
pub use exact::draw_curve;
use serde_json::json;
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id, with_alpha};

const NAMES: f32 = 190.0;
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
    if button(ui, work, "cue", Icon::Flag, Tone::Quiet, "motion.cue") {
        work.add_cue();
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
    let own = format!("{:?}", track_of(&value).repeat);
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
            with_alpha(Theme::text(), 26),
        );
        let text = format!("{time:.2}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        let place = Rect::new(x + 4.0, bar.y, 50.0, bar.h);
        ui.draw.label(place, text, 11.0, Theme::faint(), 0.0);
    }
    let held = ui.touch(id("motion-ruler"), bar);
    if held.down {
        let time = (ui.pointer.at[0] - bar.x) / bar.w * span;
        work.reel.time = snapped(time, ui.pointer.modifiers.control);
        work.reel.going = false;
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
        .label(head.take_left(48.0), &clock, Theme::SIZE, Theme::accent(), 0.0);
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
    ui.draw.label(head, hint, Theme::SMALL, Theme::faint(), 0.0);
    inner.take_top(6.0);
    if let Some(track) = &own {
        exact::show(ui, work, inner.take_top(26.0), track);
        inner.take_top(4.0);
    }
    if ids.is_empty() {
        let line = inner.take_top(30.0);
        ui.draw
            .label(line, work.t("motion.empty"), Theme::SIZE, Theme::faint(), 0.0);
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
    let strips = strip::strips(work, &ids);
    let offset = ui.scroll("motion", list, strips.len() as f32 * ROW);
    ui.draw.push_clip(list);
    for (index, strip) in strips.iter().enumerate() {
        let y = list.y + index as f32 * ROW - offset;
        if y + ROW > list.y && y < list.bottom() {
            strip::show(ui, work, strip, Rect::new(list.x, y, list.w - 8.0, ROW), bar);
        }
    }
    ui.draw.pop_clip();
    let x = bar.x + shown / work.reel.span * bar.w;
    if x <= inner.right() {
        ui.draw
            .line([x, bar.y + 4.0], [x, inner.bottom()], 1.5, Theme::accent());
        ui.draw.dot([x, bar.y + 5.0], 4.0, Theme::accent());
    }
}

pub fn describe(work: &Work) -> serde_json::Value {
    json!({ "time": work.reel.time, "going": work.reel.going, "posed": work.reel.posed.len() })
}

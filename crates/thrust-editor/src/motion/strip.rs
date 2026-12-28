use super::{NAMES, snapped};
use crate::reel::{NEAR, Row};
use crate::work::Work;
use thrust_play::Track;
use thrust_ui::{Color, Icon, Rect, Theme, Ui, id, with_alpha};

pub struct Strip {
    pub own: u32,
    pub row: Row,
    name: String,
    marks: Vec<(f32, Option<Color>)>,
}

fn paint(values: &[f32]) -> Option<Color> {
    let [red, green, blue] = values else { return None };
    let side = |value: &f32| (value.clamp(0.0, 1.0) * 255.0) as u8;
    Some([side(red), side(green), side(blue), 255])
}

pub fn strips(work: &Work, ids: &[u32]) -> Vec<Strip> {
    let mut strips = Vec::new();
    for own in ids {
        let Some(track) = work.track(*own) else { continue };
        let thing = work.document.state.find(*own);
        let name = thing.map(|thing| thing.name().to_owned()).unwrap_or_default();
        let open = *own == work.selection || (work.selection == 0 && work.reel.host == Some(*own));
        let times: Vec<_> = if open {
            track.frames.iter().map(|frame| frame.at).collect()
        } else {
            track.times().collect()
        };
        strips.push(Strip {
            own: *own,
            row: Row::Pose,
            name,
            marks: times.into_iter().map(|at| (at, None)).collect(),
        });
        if open {
            strips.extend(inner(work, *own, &track));
        }
    }
    strips
}

fn inner(work: &Work, own: u32, track: &Track) -> Vec<Strip> {
    let lines = track.lines.iter().enumerate();
    let mut strips: Vec<_> = lines
        .map(|(index, line)| {
            let color = crate::inspector::is_color(&line.field);
            let part = work.word("part", &line.part);
            let marks = line.marks.iter();
            Strip {
                own,
                row: Row::Line(index),
                name: format!("{part}: {}", work.field(&line.part, &line.field)),
                marks: marks
                    .map(|mark| (mark.at, paint(&mark.value).filter(|_| color)))
                    .collect(),
            }
        })
        .collect();
    if !track.cues.is_empty() {
        strips.push(Strip {
            own,
            row: Row::Cues,
            name: work.t("motion.cues").to_owned(),
            marks: track.cues.iter().map(|cue| (cue.at, None)).collect(),
        });
    }
    strips
}

pub fn show(ui: &mut Ui, work: &mut Work, strip: &Strip, rect: Rect, bar: Rect) {
    let (own, row) = (strip.own, strip.row);
    let track = work.track(own);
    let active = track.is_some_and(|track| work.active_row(&track) == row);
    let chosen = if work.selection == own {
        active
    } else {
        work.is_chosen(own)
    };
    if chosen {
        ui.draw.fill(rect, 4.0, with_alpha(Theme::accent(), 34));
    }
    let depth = if row == Row::Pose { 8.0 } else { 22.0 };
    let label = Rect::new(rect.x + depth, rect.y, NAMES - depth - 6.0, rect.h);
    let ink = if chosen { Theme::text() } else { Theme::soft() };
    let size = if row == Row::Pose { 13.0 } else { 12.0 };
    ui.draw.label(label, &strip.name, size, ink, 0.0);
    if ui.touch(id(("motion-name", own, row)), label).clicked {
        work.select(own);
        work.reel.row = row;
    }
    let span = work.reel.span;
    let middle = rect.center()[1];
    let place = |at: f32| bar.x + at / span * bar.w;
    let mut ordered: Vec<_> = strip.marks.iter().collect();
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
    if row != Row::Cues {
        for pair in ordered.windows(2) {
            let ink = pair[0].1.unwrap_or(Theme::accent());
            let line = [[place(pair[0].0), middle], [place(pair[1].0), middle]];
            ui.draw.line(line[0], line[1], 3.0, with_alpha(ink, 90));
        }
    }
    for (index, (at, color)) in strip.marks.iter().enumerate() {
        let [x, y] = [place(*at), middle];
        let spot = Rect::new(x - 7.0, rect.y, 14.0, rect.h);
        let held = ui.touch(id(("motion-key", own, row, index)), spot);
        let near = (at - work.reel.time).abs() < NEAR;
        let bright = near || held.over || held.down;
        let ink = if bright { Theme::accent() } else { Theme::text() };
        let size = if held.over || held.down { 6.5 } else { 5.0 };
        if row == Row::Cues {
            ui.icon(Icon::Flag, [x + 4.0, y], size * 2.4, ink);
        } else {
            let mut diamond = |size: f32, ink: Color| {
                let (left, right) = ([x - size, y], [x + size, y]);
                ui.draw.triangle([left, [x, y - size], right], ink);
                ui.draw.triangle([left, [x, y + size], right], ink);
            };
            diamond(size, ink);
            if let Some(color) = color {
                diamond(size - 1.5, *color);
            }
        }
        if held.started {
            work.select(own);
            (work.reel.row, work.reel.time, work.reel.going) = (row, *at, false);
        }
        if held.down && ui.travelled() && held.moved[0] != 0.0 {
            let wanted = (ui.pointer.at[0] - bar.x) / bar.w * span;
            let next = snapped(wanted, ui.pointer.modifiers.control);
            if work.slide(own, row, [*at, next]) {
                work.reel.time = next;
            }
        }
    }
}

use crate::motion::draw_curve;
use crate::reel::{NEAR, Row};
use crate::work::{Act, Work};
use thrust_play::Curve;
use thrust_ui::{Rect, Theme, Typed, Ui, id, with_alpha};

const WIDE: f32 = 392.0;
const HIGH: f32 = 330.0;
const REACH: f32 = 0.5;
const COLUMNS: usize = 3;

pub struct Bow {
    at: [f32; 2],
}

pub struct Bent {
    pub curve: Curve,
    pub hand: [f32; 4],
    pub smooth: bool,
}

impl Bow {
    pub fn near(button: Rect) -> Self {
        Self {
            at: [button.right() - WIDE, button.y - HIGH - 6.0],
        }
    }
}

impl Work {
    pub fn bent(&self) -> Option<Bent> {
        let track = self.track(self.selection)?;
        let near = |at: f32| (at - self.reel.time).abs() < NEAR;
        let (curve, hand) = match self.active_row(&track) {
            Row::Pose => {
                let frame = track.frames.iter().find(|frame| near(frame.at))?;
                (frame.curve, frame.hand)
            }
            Row::Line(index) => {
                let mark = track.lines.get(index)?.marks.iter().find(|mark| near(mark.at))?;
                (mark.curve, mark.hand)
            }
            Row::Cues => return None,
        };
        let smooth = track.ease;
        Some(Bent { curve, hand, smooth })
    }
}

fn handles(ui: &mut Ui, work: &mut Work, graph: Rect, bent: &Bent) {
    let own = bent.curve == Curve::Hand;
    let mut hand = if own {
        bent.hand
    } else {
        bent.curve.handles(bent.smooth)
    };
    let spot = |x: f32, y: f32| [graph.x + x * graph.w, graph.bottom() - y * graph.h];
    let mut moved = false;
    for (index, end) in [(0, spot(0.0, 0.0)), (2, spot(1.0, 1.0))] {
        let [x, y] = spot(hand[index], hand[index + 1]);
        let place = Rect::new(x - 9.0, y - 9.0, 18.0, 18.0);
        let held = ui.touch(id(("bow", index)), place);
        if held.down {
            let [px, py] = ui.pointer.at;
            let round = |value: f32| (value * 100.0).round() / 100.0;
            hand[index] = round((px - graph.x) / graph.w).clamp(0.0, 1.0);
            hand[index + 1] = round((graph.bottom() - py) / graph.h).clamp(-REACH, 1.0 + REACH);
            moved = true;
        }
        let ink = if own || held.over {
            Theme::accent()
        } else {
            Theme::faint()
        };
        let at = spot(hand[index], hand[index + 1]);
        ui.draw.line(end, at, 1.0, with_alpha(ink, 150));
        ui.draw.dot(at, if held.over { 6.5 } else { 5.0 }, ink);
    }
    if moved && !(own && hand == bent.hand) {
        let key = format!("bow {} {}", work.selection, work.reel.time);
        work.bend(Curve::Hand, Some(hand), &key);
    }
}

pub fn show(ui: &mut Ui, work: &mut Work) {
    let Some(mut bow) = work.bow.take() else { return };
    let Some(bent) = work.bent() else { return };
    let [right, low] = [ui.screen.w - WIDE - 6.0, ui.screen.h - HIGH - 6.0];
    let place = Rect::new(
        bow.at[0].min(right).max(6.0),
        bow.at[1].min(low).max(6.0),
        WIDE,
        HIGH,
    );
    let away = (ui.pressed() || ui.right_pressed()) && !place.contains(ui.pointer.at);
    ui.open_modal(place);
    if ui.take(Typed::Escape) || ui.take(Typed::Enter) || away {
        ui.close_modal();
        return;
    }
    ui.draw.shadow(place, 10.0, 18.0);
    ui.draw.fill(place, 10.0, Theme::panel());
    ui.draw.frame(place, 10.0, 1.0, Theme::edge());
    let mut moved = place;
    let edge = Rect::new(place.x, place.y, place.w, 10.0);
    ui.carry("bow-move", edge, &mut moved);
    bow.at = [moved.x, moved.y];
    let mut rest = place.inset(10.0, 10.0);
    let field = rest.take_top(206.0);
    ui.draw.fill(field, Theme::RADIUS, Theme::raised());
    let high = field.h / (1.0 + 2.0 * REACH);
    let graph = Rect::new(field.x + 14.0, field.y + high * REACH, field.w - 28.0, high);
    let faint = with_alpha(Theme::text(), 34);
    for y in [graph.y, graph.bottom()] {
        ui.draw.line([field.x, y], [field.right(), y], 1.0, faint);
    }
    ui.draw.push_clip(field);
    draw_curve(ui, graph, &bent, Theme::text());
    ui.draw.pop_clip();
    handles(ui, work, graph, &bent);
    rest.take_top(8.0);
    let presets = Curve::ALL;
    let wide = rest.w / COLUMNS as f32;
    for (index, curve) in presets.into_iter().enumerate() {
        let [row, column] = [index / COLUMNS, index % COLUMNS].map(|at| at as f32);
        let cell = Rect::new(rest.x + column * wide, rest.y + row * 32.0, wide - 4.0, 28.0);
        let held = ui.touch(id(("bow-ready", index)), cell);
        let chosen = curve == bent.curve;
        if chosen || held.over {
            let ground = if chosen { Theme::raised() } else { Theme::hover() };
            ui.draw.fill(cell, Theme::RADIUS, ground);
        }
        let mut inner = cell.inset(6.0, 0.0);
        let picture = inner.take_left(20.0).inset(0.0, 8.0);
        let ink = if chosen { Theme::accent() } else { Theme::faint() };
        draw_curve(ui, picture, &Bent { curve, ..bent }, ink);
        inner.take_left(7.0);
        let name = work.word("curve", &format!("{curve:?}"));
        ui.draw.label(inner, &name, 12.0, Theme::text(), 0.0);
        if held.clicked {
            work.act(Act::Curve(curve));
        }
    }
    ui.close_modal();
    work.bow = Some(bow);
}

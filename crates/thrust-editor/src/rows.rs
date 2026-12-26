use crate::view::Lens;
use crate::work::Work;
use thrust_core::math::Vec3;
use thrust_ui::{Icon, Rect, Theme, Tone, Typed, Ui, with_alpha};

const MOST: f64 = 1000.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rows {
    pub count: [f64; 3],
    pub step: [f64; 3],
}

impl Rows {
    pub fn new(size: Vec3) -> Self {
        let step = size.to_array().map(|side| {
            let side = if side < 0.05 { 1.0 } else { side };
            (f64::from(side) * 100.0).round() / 100.0
        });
        Self {
            count: [3.0, 1.0, 1.0],
            step,
        }
    }

    pub fn shifts(&self) -> Vec<Vec3> {
        let [x, y, z] = self.count.map(|count| count.max(1.0) as u32);
        let step = Vec3::from_array(self.step.map(|step| step as f32));
        let cells = (0..y).flat_map(|y| (0..z).flat_map(move |z| (0..x).map(move |x| [x, y, z])));
        let shifts = cells.skip(1).take(MOST as usize);
        shifts
            .map(|cell| Vec3::from_array(cell.map(|side| side as f32)) * step)
            .collect()
    }
}

pub fn preview(ui: &mut Ui, work: &Work, lens: &Lens) {
    let Some(rows) = &work.rows else { return };
    let center = Vec3::from(work.global(work.selection).translation);
    for shift in rows.shifts() {
        if let Some(place) = lens.show(center + shift) {
            ui.draw.dot(place, 5.0, with_alpha(Theme::accent(), 200));
        }
    }
}

pub fn show(ui: &mut Ui, work: &mut Work, view: Rect) -> bool {
    let Some(mut rows) = work.rows else { return false };
    let usual = Rect::new(view.x + 10.0, view.y + 54.0, 290f32.min(view.w - 20.0), 200.0);
    let card = ui.sheet("rows", usual, [220.0, 200.0]);
    ui.draw.shadow(card, 10.0, 16.0);
    ui.draw.fill(card, 10.0, Theme::panel());
    ui.draw.frame(card, 10.0, 1.0, Theme::edge());
    let mut rest = card.inset(14.0, 10.0);
    let mut head = rest.take_top(28.0);
    let shut = ui.icon_button("rows-close", head.take_right(26.0), Icon::Cross, Tone::Quiet, "");
    ui.icon(
        Icon::Rows,
        [head.x + 8.0, head.center()[1]],
        14.0,
        Theme::accent(),
    );
    head.take_left(24.0);
    ui.draw
        .label(head, work.t("act.rows"), Theme::SIZE, Theme::text(), 0.0);
    for (key, values, speed) in [
        ("rows.count", &mut rows.count, 0.05),
        ("rows.step", &mut rows.step, 0.02),
    ] {
        ui.draw
            .label(rest.take_top(22.0), work.t(key), Theme::SMALL, Theme::soft(), 0.0);
        let mut line = rest.take_top(28.0);
        let wide = (line.w - 8.0) / 3.0;
        for (axis, value) in values.iter_mut().enumerate() {
            let place = line.take_left(wide);
            line.take_left(4.0);
            let mark = Theme::AXES.get(axis).copied();
            if let Some(next) = ui.number((key, axis), place, *value, speed, mark) {
                *value = if key == "rows.count" {
                    next.round().clamp(1.0, 100.0)
                } else {
                    next
                };
            }
        }
    }
    rest.take_top(12.0);
    let text = format!("{}: {}", work.t("rows.make"), rows.shifts().len());
    let made = ui.sign_button("rows-make", rest.take_top(32.0), Icon::Check, &text, Tone::Main);
    let enter = !ui.is_typing() && ui.take(Typed::Enter);
    work.rows = Some(rows);
    if made || enter {
        work.repeat(&rows.shifts());
        work.rows = None;
    } else if shut || work.selected().is_none() || (!ui.is_typing() && ui.take(Typed::Escape)) {
        work.rows = None;
    }
    ui.grip("rows", Rect::new(card.x, card.y, card.w, 40.0), card);
    ui.over(card)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_leave_the_first_one_alone() {
        let mut rows = Rows::new(Vec3::new(2.0, 0.0, 1.5));
        assert_eq!(
            rows.shifts(),
            [Vec3::new(2.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0)]
        );
        rows.count = [2.0, 2.0, 2.0];
        let shifts = rows.shifts();
        assert_eq!((shifts.len(), shifts[6]), (7, Vec3::new(2.0, 1.0, 1.5)));
    }
}

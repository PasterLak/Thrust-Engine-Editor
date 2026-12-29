use crate::work::{Act, Work};
use serde_json::{Value, json};
use std::collections::VecDeque;
use thrust_ui::{Color, Rect, Theme, Ui, with_alpha};

const KEPT: usize = 600;
const BUDGET: f32 = 1000.0 / 60.0;
const SIDE: f32 = 310.0;
const ROW: f32 = 20.0;
const COLORS: [Color; 10] = [
    [96, 100, 112, 255],
    [184, 146, 244, 255],
    [255, 138, 61, 255],
    [92, 194, 200, 255],
    [244, 196, 92, 255],
    [104, 156, 246, 255],
    [112, 206, 132, 255],
    [232, 110, 146, 255],
    [186, 214, 92, 255],
    [214, 176, 150, 255],
];

#[derive(Default)]
pub struct Speed {
    names: Vec<String>,
    steps: VecDeque<(u32, Vec<f32>)>,
    frames: VecDeque<[f32; 3]>,
}

fn list(value: &Value) -> impl Iterator<Item = f32> {
    let list = value.as_array().into_iter().flatten();
    list.map(|value| value.as_f64().unwrap_or(0.0) as f32)
}

fn sum(row: &(u32, Vec<f32>)) -> f32 {
    row.1.iter().sum()
}

pub fn ceiling(worst: f32) -> f32 {
    let steps = [0.5, 1.0, 2.0, 5.0, 10.0, BUDGET, 33.4, 66.7, 200.0];
    let fits = steps.into_iter().find(|step| *step >= worst);
    fits.unwrap_or(worst)
}

impl Speed {
    pub fn learn(&mut self, message: &Value) {
        let rows = |name: &str| message.get(name).and_then(Value::as_array).into_iter().flatten();
        self.names = rows("names")
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        for row in rows("steps") {
            let step = row.get(0).and_then(Value::as_u64).unwrap_or(0) as u32;
            while self.steps.back().is_some_and(|(last, _)| *last >= step) {
                self.steps.pop_back();
            }
            let laps = row.get(1).map(|laps| list(laps).collect()).unwrap_or_default();
            self.steps.push_back((step, laps));
        }
        for row in rows("frames") {
            let mut row = list(row);
            let mut next = || row.next().unwrap_or(0.0);
            self.frames.push_back([next(), next(), next()]);
        }
        self.steps.drain(..self.steps.len().saturating_sub(KEPT));
        self.frames.drain(..self.frames.len().saturating_sub(KEPT));
    }

    pub fn describe(&self) -> Value {
        let laps = self.names.iter().enumerate();
        let laps: serde_json::Map<_, _> = laps
            .map(|(lap, name)| (name.clone(), self.row(lap).into()))
            .collect();
        let frames = |at: usize| average(self.frames.iter().map(|frame| frame[at]));
        json!({
            "laps": laps, "step": average(self.steps.iter().map(sum)),
            "draw": frames(0), "read": frames(1), "gpu": frames(2),
        })
    }

    fn row(&self, lap: usize) -> [f32; 2] {
        let laps = self
            .steps
            .iter()
            .map(|(_, laps)| laps.get(lap).copied().unwrap_or(0.0));
        average(laps)
    }
}

fn average(values: impl Iterator<Item = f32>) -> [f32; 2] {
    let (mut sum, mut most, mut count) = (0.0, 0.0f32, 0.0f32);
    for value in values {
        sum += value;
        most = most.max(value);
        count += 1.0;
    }
    [sum / count.max(1.0), most]
}

fn line(ui: &mut Ui, area: &mut Rect, color: Option<Color>, name: &str, values: [&str; 2]) {
    let mut row = area.take_top(ROW);
    let mark = row.take_left(16.0);
    if let Some(color) = color {
        ui.draw
            .fill(Rect::new(mark.x, mark.y + 5.0, 10.0, 10.0), 3.0, color);
    }
    for value in [values[1], values[0]] {
        ui.draw
            .label(row.take_right(58.0), value, Theme::SIZE, Theme::text(), 1.0);
    }
    ui.draw.label(row, name, Theme::SIZE, Theme::soft(), 0.0);
}

pub fn show(ui: &mut Ui, work: &mut Work, mut rect: Rect) {
    if work.speeds.steps.is_empty() {
        return crate::hollow::show(ui, rect, thrust_ui::Icon::Chart, work.t("speed.none"));
    }
    let mut last = if rect.w > SIDE * 3.0 {
        let last = rect.take_right(SIDE);
        rect.take_right(20.0);
        last
    } else {
        Rect::default()
    };
    let mut side = rect.take_right(SIDE.min(rect.w * 0.5));
    rect.take_right(14.0);
    let foot = rect.take_bottom(22.0);
    let columns = (rect.w / 3.0).max(1.0) as usize;
    let rows: Vec<_> = work.speeds.steps.iter().rev().take(columns).cloned().collect();
    let mut sums: Vec<_> = rows.iter().map(sum).collect();
    sums.sort_by(f32::total_cmp);
    let top = ceiling(sums[sums.len().saturating_sub(1) * 49 / 50]);
    ui.draw.fill(rect, 6.0, Theme::field());
    ui.draw.push_clip(rect);
    let high = (rect.h - 6.0).max(1.0);
    let place = |number: usize| rect.right() - (number as f32 + 1.0) * 3.0;
    let mut pointed = None;
    for (number, row) in rows.iter().enumerate() {
        let column = Rect::new(place(number), rect.y, 3.0, rect.h);
        if ui.over(column) {
            ui.draw.fill(column, 0.0, with_alpha(Theme::text(), 40));
            pointed = Some(number);
        }
        let mut y = rect.bottom();
        for (lap, time) in row.1.iter().enumerate() {
            let size = time / top * high;
            y -= size;
            let color = COLORS[lap % COLORS.len()];
            ui.draw.fill(Rect::new(column.x, y, 2.0, size), 0.0, color);
        }
    }
    ui.draw.pop_clip();
    let whole = format!("{top:.1} ms");
    let corner = Rect::new(rect.x + 8.0, rect.y + 4.0, 120.0, 18.0);
    ui.draw.label(corner, &whole, Theme::SIZE, Theme::soft(), 0.0);
    let row = pointed.and_then(|number| rows.get(number));
    let words = match row {
        Some(row) => format!("{} {}: {:.2} ms", work.t("speed.step"), row.0, sum(row)),
        None => work.t("speed.hint").to_owned(),
    };
    ui.draw.label(foot, &words, Theme::SIZE, Theme::soft(), 0.0);
    if let Some(row) = row
        && ui.pressed()
        && work.running
    {
        work.act(Act::Rewind(row.0));
    }
    let titles = [work.t("speed.average"), work.t("speed.worst")];
    let titles = if row.is_some() {
        [work.t("speed.here"), titles[1]]
    } else {
        titles
    };
    line(ui, &mut side, None, work.t("speed.game"), titles);
    let short = |value: f32| format!("{value:.2}");
    let tall = work.speeds.names.len() as f32 * ROW;
    let offset = ui.scroll("speed-laps", side, tall);
    ui.draw.push_clip(side);
    let mut rows = Rect::new(side.x, side.y - offset, side.w - 10.0, tall);
    for (lap, name) in work.speeds.names.clone().iter().enumerate() {
        let [middle, most] = work.speeds.row(lap);
        let shown = row.map_or(middle, |row| row.1.get(lap).copied().unwrap_or(0.0));
        let color = Some(COLORS[lap % COLORS.len()]);
        line(
            ui,
            &mut rows,
            color,
            &work.word("speed", name),
            [&short(shown), &short(most)],
        );
    }
    ui.draw.pop_clip();
    let frames = &work.speeds.frames;
    let picture: Vec<_> = (0..3)
        .map(|part| average(frames.iter().map(|frame| frame[part])))
        .collect();
    if last.w <= 0.0 {
        return;
    }
    let titles = [work.t("speed.average"), work.t("speed.worst")];
    line(ui, &mut last, None, work.t("speed.picture"), titles);
    for (key, [middle, most]) in ["speed.draw", "speed.read", "speed.gpu"].into_iter().zip(picture) {
        let words = work.word("speed", key.trim_start_matches("speed."));
        line(ui, &mut last, None, &words, [&short(middle), &short(most)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn going_back_in_time_replaces_the_steps_after_it() {
        let mut speed = Speed::default();
        let steps: Vec<_> = (1..=900).map(|step| json!([step, [1.0, 2.0]])).collect();
        speed.learn(&json!({ "names": ["a", "b"], "steps": steps, "frames": [[1.0, 2.0, 3.0]] }));
        assert_eq!((speed.steps.len(), speed.steps[0].0), (KEPT, 301));
        speed.learn(&json!({ "names": ["a", "b"], "steps": [[500, [4.0, 0.0]]] }));
        assert_eq!((speed.steps.len(), speed.steps[199].0), (200, 500));
        assert_eq!(speed.row(0)[1], 4.0);
        assert_eq!(speed.frames.len(), 1);
    }

    #[test]
    fn the_scale_grows_in_steps() {
        assert_eq!([0.2, 0.7, 12.0, 900.0].map(ceiling), [0.5, 1.0, BUDGET, 900.0]);
    }
}
